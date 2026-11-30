// SPDX-License-Identifier: GPL-3.0-or-later
//! Scalar realtime continuations in an explicit virtual GPU timestamp domain.
//!
//! This does not establish AMD/Xbox clock frequency or epoch. Each dispatch has
//! one invocation per logical guest wave, not per guest lane. All waves consume
//! the same encoder-boundary sample at a given clock instruction.
//!
//! Runtime protocol: execute entry points in order. Sample the end of every
//! nonfinal encoder, wait for that sampling submission to complete BEFORE
//! encoding its GPU resolve, resolve one u64 to clock slot `segment_index`, then
//! execute the next entry point. Guest return values must never be CPU-injected.
//! Buffers must be tracked, disjoint, and sized by the getters below.
//! Reject nonzero per-wave
//! status after each completion and before exposing any output to a caller.
//! Buffer 3 supplies two CPU-obtained GPU-domain bounds per sample, not the
//! guest return value. Runtime must bracket sampling using paired timestamp
//! queries on a supported Apple GPU and enforce its bounded runtime policy.
use crate::CompileError;
use std::fmt::Write;
use xenora_decoder::{Architecture, Instruction, MemoryControlOp, ScalarAluOp, ScalarSource};

pub const SGPR_WORDS: usize = 32;
pub const STATE_WORDS_PER_WAVE: usize = 36;
pub const OUTPUT_WORDS_PER_WAVE: usize = 4;
pub const MAX_WAVES: u32 = 32;
pub const MAX_CLOCKS: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct ClockConfig {
    /// Number of logical scalar waves, independent of native SIMD width.
    pub waves: u32,
    /// Two even SGPR pair starts, each in 0..=30. Duplicates are permitted.
    pub readback_pairs: [u8; 2],
}

/// Validated, immutable source and scheduling metadata.
#[derive(Debug)]
pub struct CompiledClock {
    msl: String,
    entry_points: Vec<String>,
    waves: u32,
    readback_pairs: [u8; 2],
}
impl CompiledClock {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    pub fn entry_points(&self) -> &[String] {
        &self.entry_points
    }
    pub const fn wave_count(&self) -> u32 {
        self.waves
    }
    pub fn clock_count(&self) -> usize {
        self.entry_points.len() - 1
    }
    pub fn state_words(&self) -> usize {
        self.waves as usize * STATE_WORDS_PER_WAVE
    }
    pub fn output_words(&self) -> usize {
        self.waves as usize * OUTPUT_WORDS_PER_WAVE
    }
    pub fn clock_words(&self) -> usize {
        self.clock_count() * 2
    }
    pub fn bounds_words(&self) -> usize {
        self.clock_count() * 4
    }
    pub const fn readback_pairs(&self) -> [u8; 2] {
        self.readback_pairs
    }
}

fn verify(offset: usize, reason: &'static str) -> CompileError {
    CompileError::Verify { offset, reason }
}
fn destination(
    dst: u8,
    pending: &[bool; SGPR_WORDS],
    offset: usize,
) -> Result<usize, CompileError> {
    let d = usize::from(dst);
    if d >= SGPR_WORDS {
        return Err(verify(offset, "clock ABI requires s0..s31"));
    }
    if pending[d] {
        return Err(verify(
            offset,
            "LGKM wait required before destination overwrite",
        ));
    }
    Ok(d)
}
fn source(
    src: ScalarSource,
    ready: &[bool; SGPR_WORDS],
    pending: &[bool; SGPR_WORDS],
    offset: usize,
) -> Result<String, CompileError> {
    match src {
        ScalarSource::Immediate(value) => Ok(format!("{value}u")),
        ScalarSource::Register(r) => {
            let r = usize::from(r);
            if r >= SGPR_WORDS || !ready[r] || pending[r] {
                return Err(verify(
                    offset,
                    "scalar source uninitialized, reserved or LGKM pending",
                ));
            }
            Ok(format!("s[{r}]"))
        }
    }
}
fn begin_segment(msl: &mut String, entries: &mut Vec<String>, waves: u32) {
    let index = entries.len();
    let entry = format!("xenora_clock_segment_{index}");
    writeln!(msl, "kernel void {entry}(device uint* state [[buffer(0)]], const device ulong* clocks [[buffer(1)]], device uint* output [[buffer(2)]], const device ulong* bounds [[buffer(3)]], uint wave [[thread_position_in_grid]]) {{").unwrap();
    writeln!(
        msl,
        "if(wave >= {waves}u) return; device uint* s = state + wave * 36u;"
    )
    .unwrap();
    if index == 0 {
        msl.push_str(
            "for(uint i=0u;i<36u;++i) s[i]=0u;\nfor(uint i=0u;i<4u;++i) output[wave*4u+i]=0u;\n",
        );
    } else {
        msl.push_str("if(s[32] != 0u) return;\n");
    }
    entries.push(entry);
}

/// Compile gfx1030 bytes. The decoder owns canonical SMEM37 field validation.
/// No branches, vector operations, memory operations or MEMTIME are admitted.
pub fn compile_clock(bytes: &[u8], config: ClockConfig) -> Result<CompiledClock, CompileError> {
    if config.waves == 0 || config.waves > MAX_WAVES {
        return Err(verify(0, "clock ABI requires 1..32 logical waves"));
    }
    if config
        .readback_pairs
        .iter()
        .any(|r| *r > 30 || !r.is_multiple_of(2))
    {
        return Err(verify(0, "readback requires even pairs in s0..s31"));
    }
    if bytes.is_empty() || bytes.len() > 2048 {
        return Err(verify(0, "clock program size outside bounds"));
    }
    let decoded =
        xenora_decoder::decode(Architecture::Gfx1030, bytes).map_err(CompileError::Decode)?;
    if decoded.len() > 256 {
        return Err(verify(0, "clock program exceeds 256 instructions"));
    }
    let mut msl = String::from("#include <metal_stdlib>\nusing namespace metal;\n");
    let mut entry_points = Vec::new();
    begin_segment(&mut msl, &mut entry_points, config.waves);
    let mut ready = [false; SGPR_WORDS];
    let mut pending = [false; SGPR_WORDS];
    let mut ended = false;
    for line in decoded {
        let offset = line.offset;
        if ended {
            return Err(verify(offset, "instruction after END"));
        }
        match line.instruction {
            Instruction::ScalarClock {
                realtime: true,
                dst,
            } => {
                if dst > 30 || !dst.is_multiple_of(2) {
                    return Err(verify(
                        offset,
                        "clock destination requires even pair in s0..s31",
                    ));
                }
                if entry_points.len() > MAX_CLOCKS {
                    return Err(verify(offset, "clock program exceeds 16 samples"));
                }
                let d = destination(dst, &pending, offset)?;
                destination(dst + 1, &pending, offset)?;
                let slot = entry_points.len() - 1;
                msl.push_str("}\n");
                begin_segment(&mut msl, &mut entry_points, config.waves);
                writeln!(msl, "ulong timestamp=clocks[{slot}]; ulong lower=bounds[{}]; ulong upper=bounds[{}];", 2*slot, 2*slot+1).unwrap();
                // Reject before either half reaches the guest scalar register file.
                msl.push_str("ulong previous=ulong(s[34]) | (ulong(s[35]) << 32);\nif(timestamp == 0ul || timestamp == ~0ul || lower >= upper || timestamp < lower || timestamp > upper || timestamp < previous) { s[32]=1u; return; }\ns[34]=uint(timestamp); s[35]=uint(timestamp >> 32);\n");
                writeln!(
                    msl,
                    "s[{d}]=uint(timestamp); s[{}]=uint(timestamp >> 32);",
                    d + 1
                )
                .unwrap();
                ready[d] = true;
                ready[d + 1] = true;
                pending[d] = true;
                pending[d + 1] = true;
            }
            Instruction::WaitLgkm
            | Instruction::MemoryControl {
                op: MemoryControlOp::WaitLgkm,
                immediate: 0,
            } => {
                pending.fill(false);
            }
            // These waits do not release scalar-memory destinations.
            Instruction::WaitLoad
            | Instruction::WaitVmcnt
            | Instruction::WaitStore
            | Instruction::MemoryControl {
                op: MemoryControlOp::WaitExp,
                immediate: 0,
            } => {}
            Instruction::ScalarMoveB32 { dst, src } => {
                let d = destination(dst, &pending, offset)?;
                let value = source(src, &ready, &pending, offset)?;
                writeln!(msl, "s[{d}]={value};").unwrap();
                ready[d] = true;
            }
            Instruction::ScalarAlu {
                op,
                dst,
                src0,
                src1,
            } => {
                let d = destination(dst, &pending, offset)?;
                let a = source(src0, &ready, &pending, offset)?;
                let b = source(src1, &ready, &pending, offset)?;
                match op {
                    ScalarAluOp::AddU32 => {
                        // Capture sources before writing an overlapping destination.
                        writeln!(msl, "{{ ulong sum=ulong({a})+ulong({b}); s[{d}]=uint(sum); s[33]=uint(sum >> 32); }}").unwrap();
                    }
                    ScalarAluOp::XorB32 => {
                        writeln!(
                            msl,
                            "{{ uint value={a}^{b}; s[{d}]=value; s[33]=uint(value != 0u); }}"
                        )
                        .unwrap();
                    }
                    _ => return Err(verify(offset, "unsupported scalar clock arithmetic")),
                }
                ready[d] = true;
            }
            Instruction::EndProgram => {
                if pending.iter().any(|p| *p) {
                    return Err(verify(offset, "END requires completed LGKM results"));
                }
                for (i, pair) in config.readback_pairs.iter().enumerate() {
                    for half in 0..2 {
                        let r = usize::from(*pair) + half;
                        if !ready[r] {
                            return Err(verify(offset, "readback source uninitialized"));
                        }
                        writeln!(msl, "output[wave*4u+{}u]=s[{r}];", 2 * i + half).unwrap();
                    }
                }
                ended = true;
            }
            _ => {
                return Err(verify(
                    offset,
                    "unsupported instruction in realtime continuation",
                ));
            }
        }
    }
    if !ended {
        return Err(verify(bytes.len(), "clock program requires END"));
    }
    if entry_points.len() == 1 {
        return Err(verify(0, "clock program requires S_MEMREALTIME"));
    }
    msl.push_str("}\n");
    Ok(CompiledClock {
        msl,
        entry_points,
        waves: config.waves,
        readback_pairs: config.readback_pairs,
    })
}
