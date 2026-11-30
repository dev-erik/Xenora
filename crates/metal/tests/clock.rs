// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::NativeCompute;
use xenora_shader::{ClockConfig, compile_clock};
const END: u32 = 0xbf810000;
const WAIT: u32 = 0xbf8cc07f;
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn clock(words: &mut Vec<u32>, dst: u8) {
    words.extend([0xf4940000 | u32::from(dst) << 6, 0, WAIT]);
}
fn mov(dst: u8, src: u8) -> u32 {
    0xbe800300 | u32::from(dst) << 16 | u32::from(src)
}
fn alu(op: u32, dst: u8, a: u8, b: u8) -> u32 {
    0x80000000 | op << 23 | u32::from(dst) << 16 | u32::from(b) << 8 | u32::from(a)
}
fn gpu() -> NativeCompute {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    NativeCompute::new().unwrap()
}
fn halves(value: u64) -> [u32; 2] {
    [value as u32, (value >> 32) as u32]
}
#[test]
#[ignore = "requires native Metal timestamp counters and validation layers"]
fn actual_guest_realtime_continuations() {
    let gpu = gpu();
    let mut submissions = 0;
    for waves in [1, 3, 32] {
        for dst in [0u8, 14, 30] {
            let mut words = vec![];
            clock(&mut words, dst);
            words.push(END);
            let program = compile_clock(
                &bytes(&words),
                ClockConfig {
                    waves,
                    readback_pairs: [dst, dst],
                },
            )
            .unwrap();
            let run = gpu.run_compiled_clock(&program).unwrap();
            assert_eq!(run.timestamps.len(), 1);
            assert_eq!(run.output.len(), waves as usize);
            let timestamp = run.timestamps[0];
            assert!(timestamp > 0 && timestamp < u64::MAX);
            assert!(run.bounds[0][0] <= timestamp && timestamp <= run.bounds[0][1]);
            let [lo, hi] = halves(timestamp);
            let expected = xenora_ref::clock::execute(
                &bytes(&words),
                &run.timestamps,
                &run.bounds,
                [dst, dst],
            )
            .unwrap();
            assert_eq!(expected, [lo, hi, lo, hi]);
            for output in run.output {
                assert_eq!(output, expected);
            }
            submissions += 1;
        }
        // Guest arithmetic depends on two independently captured times; preserved
        // first-time registers and an overlapping arithmetic destination are checked.
        let mut words = vec![];
        clock(&mut words, 0);
        words.extend([mov(2, 0), mov(3, 1)]);
        clock(&mut words, 0);
        words.extend([alu(18, 2, 2, 0), alu(18, 3, 3, 1), END]);
        let code = bytes(&words);
        assert_eq!(
            code,
            include_bytes!("../../../fixtures/rdna2/realtime-clock.bin")
        );
        let program = compile_clock(
            &code,
            ClockConfig {
                waves,
                readback_pairs: [2, 0],
            },
        )
        .unwrap();
        let run = gpu.run_compiled_clock(&program).unwrap();
        assert!(run.timestamps[1] >= run.timestamps[0]);
        let [a, b] = halves(run.timestamps[0]);
        let [c, d] = halves(run.timestamps[1]);
        let expected =
            xenora_ref::clock::execute(&code, &run.timestamps, &run.bounds, [2, 0]).unwrap();
        assert_eq!(expected, [a ^ c, b ^ d, c, d]);
        for output in run.output {
            assert_eq!(output, expected);
        }
        submissions += 1;
        // The maximum 16 captures span repeated submissions. The output depends
        // on every captured low/high half, preventing a last-sample-only shortcut.
        let mut words = vec![mov(4, 128), mov(5, 128)];
        for _ in 0..16 {
            clock(&mut words, 0);
            words.extend([alu(0, 4, 4, 0), alu(18, 5, 5, 1)]);
        }
        words.push(END);
        let code = bytes(&words);
        let program = compile_clock(
            &code,
            ClockConfig {
                waves,
                readback_pairs: [4, 0],
            },
        )
        .unwrap();
        let run = gpu.run_compiled_clock(&program).unwrap();
        assert_eq!(run.timestamps.len(), 16);
        let mut sum = 0u32;
        let mut xor = 0u32;
        for (i, &timestamp) in run.timestamps.iter().enumerate() {
            assert!(timestamp > 0 && timestamp < u64::MAX);
            assert!(run.bounds[i][0] <= timestamp && timestamp <= run.bounds[i][1]);
            if i > 0 {
                assert!(timestamp >= run.timestamps[i - 1]);
            }
            let [lo, hi] = halves(timestamp);
            sum = sum.wrapping_add(lo);
            xor ^= hi;
        }
        let [lo, hi] = halves(run.timestamps[15]);
        let expected =
            xenora_ref::clock::execute(&code, &run.timestamps, &run.bounds, [4, 0]).unwrap();
        assert_eq!(expected, [sum, xor, lo, hi]);
        for output in run.output {
            assert_eq!(output, expected);
        }
        submissions += 1;
    }
    println!(
        "PASS {submissions} guest programs; 63 GPU clock samples, 78 compute dispatches; one scalar capture per virtual-wave cohort; raw ticks, no AMD units claim"
    );
}
