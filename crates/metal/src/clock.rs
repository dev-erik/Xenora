// SPDX-License-Identifier: GPL-3.0-or-later
//! Completion-gated GPU counter resolution for bounded guest scalar continuations.
use super::{MetalError, NativeCompute, complete_command, validate_source};
use objc2::rc::autoreleasepool;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSRange;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCommonCounterSetTimestamp, MTLCommonCounterTimestamp, MTLComputeCommandEncoder,
    MTLComputePassDescriptor, MTLCounter, MTLCounterSampleBufferDescriptor,
    MTLCounterSamplingPoint, MTLCounterSet, MTLDevice, MTLGPUFamily, MTLResourceOptions, MTLSize,
    MTLStorageMode,
};
use std::ptr::NonNull;
use std::time::{Duration, Instant};
use xenora_shader::CompiledClock;

/// Results and captured GPU ticks for independent replay. Tick units and epoch
/// are unspecified; these are neither AMD core cycles nor Xbox clock values.
#[derive(Debug)]
pub struct ClockRun {
    pub output: Vec<[u32; 4]>,
    pub timestamps: Vec<u64>,
    /// Same-device paired-timestamp brackets, checked on GPU before consumption.
    pub bounds: Vec<[u64; 2]>,
}

fn sample(device: &ProtocolObject<dyn MTLDevice>) -> [u64; 2] {
    let mut cpu = 0;
    let mut gpu = 0;
    // SAFETY: Both pointers name distinct initialized u64 locals for this call.
    unsafe {
        device.sampleTimestamps_gpuTimestamp(NonNull::from(&mut cpu), NonNull::from(&mut gpu));
    }
    [cpu, gpu]
}
// A project admission guard, not an AMD clock-accuracy tolerance. Retain the
// observed raw tick domain instead of assuming nanoseconds or a specific rate.
fn follows_ratio(origin: [u64; 2], ratio: [u64; 2], point: [u64; 2]) -> bool {
    let (Some(cpu), Some(gpu)) = (
        point[0].checked_sub(origin[0]),
        point[1].checked_sub(origin[1]),
    ) else {
        return false;
    };
    if !(1_000_000..=30_000_000_000).contains(&cpu) || gpu == 0 {
        return false;
    }
    let observed = u128::from(gpu) * u128::from(ratio[0]);
    let expected = u128::from(cpu) * u128::from(ratio[1]);
    // Divide first to avoid overflow even for malicious or discontinuous u64
    // input. The one-unit truncation only tightens this admission threshold.
    observed.abs_diff(expected) <= expected / 10
}
fn observe_progress(
    origin: [u64; 2],
    ratio: [u64; 2],
    window: &mut [u64; 2],
    point: [u64; 2],
) -> bool {
    if !follows_ratio(origin, ratio, point) || point[0] < window[0] || point[1] < window[1] {
        return false;
    }
    if point[0] - window[0] >= 1_000_000 {
        if !follows_ratio(*window, ratio, point) {
            return false;
        }
        *window = point;
    }
    true
}
fn calibrate(device: &ProtocolObject<dyn MTLDevice>) -> Result<([u64; 2], [u64; 2]), MetalError> {
    let origin = sample(device);
    std::thread::sleep(Duration::from_millis(1));
    let second = sample(device);
    let cpu = second[0]
        .checked_sub(origin[0])
        .filter(|v| (1_000_000..=10_000_000_000).contains(v));
    let gpu = second[1].checked_sub(origin[1]).filter(|v| *v > 0);
    let (Some(cpu), Some(gpu)) = (cpu, gpu) else {
        return Err(MetalError::new(
            "clock domain",
            "invalid initial clock calibration",
        ));
    };
    let ratio = [cpu, gpu];
    let mut previous = second;
    for _ in 0..2 {
        std::thread::sleep(Duration::from_millis(1));
        let point = sample(device);
        if !follows_ratio(origin, ratio, point)
            || !follows_ratio(previous, ratio, point)
            || point[0] - origin[0] > 10_000_000_000
        {
            return Err(MetalError::new(
                "clock domain",
                "unstable or overlong paired timestamp calibration",
            ));
        }
        previous = point;
    }
    Ok((origin, ratio))
}
fn read_words(buffer: &ProtocolObject<dyn MTLBuffer>, len: usize) -> Vec<u32> {
    let mut words = vec![0; len];
    // SAFETY: Called only after completion, on shared buffers allocated for len
    // initialized words. Byte copying imposes no extra alignment requirement.
    unsafe {
        std::ptr::copy_nonoverlapping(
            buffer.contents().as_ptr().cast::<u8>(),
            words.as_mut_ptr().cast::<u8>(),
            len * 4,
        );
    }
    words
}

impl NativeCompute {
    /// Execute actual S_MEMREALTIME bytes through separate Metal continuations.
    ///
    /// Every returned timestamp originates in a GPU counter sample and is resolved
    /// directly into private GPU storage. CPU-sampled bounds are validation
    /// metadata only. Invalid counters stop guest execution before register writes.
    /// Completions after 30 seconds reject; this is not a GPU execution timeout.
    /// Clock progression checks cover bounded uninterrupted runs, not lifecycle continuity.
    pub fn run_compiled_clock(&self, program: &CompiledClock) -> Result<ClockRun, MetalError> {
        autoreleasepool(|_| {
            if !self.device.supportsFamily(MTLGPUFamily::Apple7)
                || !self
                    .device
                    .supportsCounterSampling(MTLCounterSamplingPoint::AtStageBoundary)
            {
                return Err(MetalError::new(
                    "clock capability",
                    "requires an Apple GPU with stage-boundary counters",
                ));
            }
            // SAFETY: These framework constants are available with the admitted
            // counter APIs; they are used only to identify the timestamp set/member.
            let set_name = unsafe { MTLCommonCounterSetTimestamp };
            let counter_name = unsafe { MTLCommonCounterTimestamp };
            let set = self
                .device
                .counterSets()
                .and_then(|sets| sets.iter().find(|set| &*set.name() == set_name))
                .ok_or_else(|| {
                    MetalError::new("clock capability", "timestamp counter set unavailable")
                })?;
            if !set
                .counters()
                .iter()
                .any(|counter| &*counter.name() == counter_name)
            {
                return Err(MetalError::new(
                    "clock capability",
                    "timestamp counter unavailable",
                ));
            }
            let entries: Vec<&str> = program.entry_points().iter().map(String::as_str).collect();
            validate_source(program.msl(), &entries)?;
            let mut pipelines = Vec::with_capacity(entries.len());
            for entry in &entries {
                pipelines.push(self.prepare_compute_pipeline(program.msl(), entry)?.0);
            }
            let count = program.clock_count();
            let desc = MTLCounterSampleBufferDescriptor::new();
            desc.setCounterSet(Some(&set));
            desc.setStorageMode(MTLStorageMode::Private);
            // SAFETY: Private immutable compiler metadata bounds samples to 1..16.
            unsafe {
                desc.setSampleCount(count);
            }
            let samples = self
                .device
                .newCounterSampleBufferWithDescriptor_error(&desc)
                .map_err(|e| MetalError::new("clock counter allocation", e.to_string()))?;
            let clocks = self
                .device
                .newBufferWithLength_options(count * 8, MTLResourceOptions::StorageModePrivate)
                .ok_or_else(|| {
                    MetalError::new("clock allocation", "private counter buffer unavailable")
                })?;
            let mirror = self.new_buffer(&vec![u32::MAX; count * 2])?;
            let state = self.new_buffer(&vec![0; program.state_words()])?;
            let output = self.new_buffer(&vec![u32::MAX; program.output_words()])?;
            let bounds_buffer = self.new_buffer(&vec![0; count * 4])?;
            let mut bounds = Vec::with_capacity(count);
            let started = Instant::now();
            let (origin, ratio) = calibrate(&self.device)?;
            let mut last_pair = origin;
            let mut window = origin;
            for (index, pipeline) in pipelines.iter().enumerate() {
                if started.elapsed() > Duration::from_secs(30) {
                    return Err(MetalError::new(
                        "clock domain",
                        "run exceeded its uninterrupted time bound",
                    ));
                }
                let command = self
                    .queue
                    .commandBuffer()
                    .ok_or_else(|| MetalError::new("clock command", "creation failed"))?;
                if index == 0 {
                    let initialize = command.blitCommandEncoder().ok_or_else(|| {
                        MetalError::new("clock initialize", "encoder unavailable")
                    })?;
                    initialize.fillBuffer_range_value(&clocks, NSRange::new(0, count * 8), 0xff);
                    initialize.endEncoding();
                } else {
                    // The preceding sampling command is already complete. On
                    // affected Apple drivers, encoding resolve before that gate
                    // can return zero despite ordinary GPU resource ordering.
                    let resolve = command
                        .blitCommandEncoder()
                        .ok_or_else(|| MetalError::new("clock resolve", "encoder unavailable"))?;
                    // SAFETY: One bounded timestamp is resolved to its own 8-byte
                    // slot in a retained, tracked private buffer on this device.
                    unsafe {
                        resolve.resolveCounters_inRange_destinationBuffer_destinationOffset(
                            &samples,
                            NSRange::new(index - 1, 1),
                            &clocks,
                            (index - 1) * 8,
                        );
                    }
                    resolve.endEncoding();
                }
                let pass = MTLComputePassDescriptor::new();
                if index < count {
                    // SAFETY: Attachment zero exists; only a valid end-of-encoder
                    // index is configured. The unused start index stays disabled.
                    let attachment =
                        unsafe { pass.sampleBufferAttachments().objectAtIndexedSubscript(0) };
                    attachment.setSampleBuffer(Some(&samples));
                    unsafe {
                        attachment.setEndOfEncoderSampleIndex(index);
                    }
                }
                let encoder = command
                    .computeCommandEncoderWithDescriptor(&pass)
                    .ok_or_else(|| MetalError::new("clock compute", "encoder unavailable"))?;
                encoder.setComputePipelineState(pipeline);
                // SAFETY: Compiler-owned source and immutable metadata bound all
                // accesses. Disjoint resources are retained through completion.
                unsafe {
                    encoder.setBuffer_offset_atIndex(Some(&state), 0, 0);
                    encoder.setBuffer_offset_atIndex(Some(&clocks), 0, 1);
                    encoder.setBuffer_offset_atIndex(Some(&output), 0, 2);
                    encoder.setBuffer_offset_atIndex(Some(&bounds_buffer), 0, 3);
                }
                let waves = program.wave_count() as usize;
                let width = waves.min(self.pipeline_group_width_limit(pipeline));
                encoder.dispatchThreads_threadsPerThreadgroup(
                    MTLSize {
                        width: waves,
                        height: 1,
                        depth: 1,
                    },
                    MTLSize {
                        width,
                        height: 1,
                        depth: 1,
                    },
                );
                encoder.endEncoding();
                if index == count {
                    let copy = command
                        .blitCommandEncoder()
                        .ok_or_else(|| MetalError::new("clock readback", "encoder unavailable"))?;
                    // SAFETY: Full bounded copy between disjoint retained buffers;
                    // the private source's writes precede this blit on the queue.
                    unsafe {
                        copy.copyFromBuffer_sourceOffset_toBuffer_destinationOffset_size(
                            &clocks,
                            0,
                            &mirror,
                            0,
                            count * 8,
                        );
                    }
                    copy.endEncoding();
                }
                let before = sample(&self.device);
                let host_before = Instant::now();
                complete_command(&command)?;
                let after = sample(&self.device);
                if !observe_progress(origin, ratio, &mut window, before)
                    || !observe_progress(origin, ratio, &mut window, after)
                    || before[0] <= last_pair[0]
                    || before[1] <= last_pair[1]
                    || after[0] <= before[0]
                    || after[1] <= before[1]
                    || after[0] - before[0] > 10_000_000_000
                    || host_before.elapsed() > Duration::from_secs(10)
                    || started.elapsed() > Duration::from_secs(30)
                {
                    return Err(MetalError::new(
                        "clock domain",
                        "invalid, discontinuous or overlong paired timestamp bracket",
                    ));
                }
                last_pair = after;
                for wave in 0..program.wave_count() as usize {
                    let mut status = 0u32;
                    // SAFETY: Completed shared state, bounded status word only.
                    // Guest SGPRs and previous timestamp are not read by CPU here.
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            state
                                .contents()
                                .as_ptr()
                                .cast::<u8>()
                                .add((wave * 36 + 32) * 4),
                            std::ptr::from_mut(&mut status).cast::<u8>(),
                            4,
                        );
                    }
                    if status != 0 {
                        return Err(MetalError::new(
                            "clock sample",
                            "GPU rejected an invalid, out-of-domain or reversed timestamp",
                        ));
                    }
                }
                if index < count {
                    let bracket = [before[1], after[1]];
                    bounds.push(bracket);
                    // SAFETY: The previous GPU command is complete; only this
                    // run owns the shared metadata buffer. The next command
                    // reads this bracket, never uses it as a guest clock value.
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            bracket.as_ptr().cast::<u8>(),
                            bounds_buffer
                                .contents()
                                .as_ptr()
                                .cast::<u8>()
                                .add(index * 16),
                            16,
                        );
                    }
                }
            }
            let timestamps = read_words(&mirror, count * 2)
                .as_chunks::<2>()
                .0
                .iter()
                .map(|w| u64::from(w[0]) | (u64::from(w[1]) << 32))
                .collect();
            let output = read_words(&output, program.output_words())
                .as_chunks::<4>()
                .0
                .iter()
                .map(|w| [w[0], w[1], w[2], w[3]])
                .collect();
            Ok(ClockRun {
                output,
                timestamps,
                bounds,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{follows_ratio, observe_progress};
    #[test]
    fn clock_progress_guard_checks_ratios_without_overflow() {
        let origin = [100, 200];
        let ratio = [1_000_000, 24_000];
        assert!(follows_ratio(origin, ratio, [2_000_100, 48_200]));
        assert!(follows_ratio(origin, ratio, [2_000_100, 53_000]));
        assert!(!follows_ratio(origin, ratio, [2_000_100, 53_001]));
        assert!(follows_ratio(origin, ratio, [2_000_100, 43_400]));
        assert!(!follows_ratio(origin, ratio, [2_000_100, 43_399]));
        assert!(!follows_ratio(origin, ratio, [2_000_100, 248_200]));
        assert!(!follows_ratio(origin, ratio, [2_000_100, 202]));
        assert!(!follows_ratio(origin, ratio, [99, 48_200]));
        assert!(!follows_ratio(origin, ratio, [2_000_100, 199]));
        assert!(!follows_ratio(origin, ratio, origin));
        assert!(!follows_ratio(origin, ratio, [999_100, 24_176]));
        assert!(!follows_ratio([0, 0], [1, 1], [1_000_000, u64::MAX]));
        assert!(!follows_ratio(
            [0, 0],
            [u64::MAX, u64::MAX],
            [1_000_000, u64::MAX]
        ));
        assert!(!follows_ratio(origin, ratio, [30_000_000_101, 800_000_000]));
    }
    #[test]
    fn calibration_intervals_cannot_hide_behind_cumulative_average() {
        let ratio = [1_000_000, 1_000_000];
        assert!(follows_ratio([0, 0], ratio, [2_000_000, 2_180_000]));
        assert!(!follows_ratio(
            [1_000_000, 1_000_000],
            ratio,
            [2_000_000, 2_180_000]
        ));
        assert!(follows_ratio([0, 0], ratio, [3_000_000, 3_000_000]));
        assert!(!follows_ratio(
            [2_000_000, 2_180_000],
            ratio,
            [3_000_000, 3_000_000]
        ));
    }
    #[test]
    fn local_progress_catches_late_jump_hidden_by_origin_average() {
        let origin = [0, 0];
        let ratio = [1_000_000, 1_000_000];
        let mut window = [100_000_000, 100_000_000];
        let jump = [101_000_000, 102_000_000];
        assert!(follows_ratio(origin, ratio, jump));
        assert!(!observe_progress(origin, ratio, &mut window, jump));
        assert_eq!(window, [100_000_000, 100_000_000]);
        assert!(observe_progress(
            origin,
            ratio,
            &mut window,
            [100_500_000, 100_500_000]
        ));
        assert_eq!(window, [100_000_000, 100_000_000]);
        assert!(observe_progress(
            origin,
            ratio,
            &mut window,
            [101_000_000, 101_000_000]
        ));
        assert_eq!(window, [101_000_000, 101_000_000]);
    }
}
