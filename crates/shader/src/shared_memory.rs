// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded shared LDS: two full Wave32s sharing sixteen real threadgroup counters.
//! AMD RDNA2 70648 §12.13 DS_APPEND/CONSUME: one update by popcount(EXEC),
//! broadcasting the same pre-operation value to every active lane. §4.3 S_BARRIER.
//! Use the dedicated byte-stream compiler and explicit-width native dispatch wrapper.
use std::fmt::{self, Write};

pub const FRAME_WORDS: usize = 128;
pub const ENTRY_POINT: &str = "xenora_shared_compute";

#[derive(Clone, Copy, Debug)]
pub struct SharedMemoryConfig {
    /// Guest lanes: exactly 64. The native group has 128 threads.
    pub workgroup_size: usize,
}
#[derive(Clone, Copy, Debug)]
pub enum SharedSource {
    Immediate(u32),
    Register(u8),
}
#[derive(Clone, Copy, Debug)]
pub enum SharedInstruction {
    Move { dst: u8, src: SharedSource },
    Append { dst: u8, byte_offset: u16 },
    Consume { dst: u8, byte_offset: u16 },
    WaitLgkm,
    WaitVm,
    WaitVs,
    WaitExp,
    Barrier,
    End,
}
#[derive(Debug, PartialEq, Eq)]
pub struct SharedMemoryError(pub &'static str);
impl fmt::Display for SharedMemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for SharedMemoryError {}
#[derive(Debug)]
pub struct CompiledSharedMemory {
    msl: String,
    ir: String,
    workgroup_size: usize,
    added: [u64; 16],
    consumed: [u64; 16],
}
impl CompiledSharedMemory {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    pub fn ir(&self) -> &str {
        &self.ir
    }
    pub const fn required_threadgroup_width(&self) -> usize {
        FRAME_WORDS
    }
    pub const fn workgroup_size(&self) -> usize {
        self.workgroup_size
    }
    pub const fn frame_words(&self) -> usize {
        FRAME_WORDS
    }
    /// A native wrapper must query/probe these properties before dispatch.
    pub fn validate_native_layout(
        &self,
        simd_width: usize,
        group_width: usize,
    ) -> Result<(), SharedMemoryError> {
        if simd_width != 32 || group_width != FRAME_WORDS {
            return Err(SharedMemoryError(
                "shared LDS requires native SIMD32 and the compiled workgroup width",
            ));
        }
        Ok(())
    }
    pub fn validate_input(&self, input: &[u32]) -> Result<(), SharedMemoryError> {
        if input.is_empty() || input.len() > 4096 || !input.len().is_multiple_of(FRAME_WORDS) {
            return Err(SharedMemoryError(
                "shared LDS requires complete workgroups within 4096 words",
            ));
        }
        for group in input.as_chunks::<FRAME_WORDS>().0 {
            for slot in 0..16 {
                let initial = u64::from(group[64 + slot]);
                if initial < self.consumed[slot] || initial + self.added[slot] > u64::from(u32::MAX)
                {
                    return Err(SharedMemoryError(
                        "shared counter arithmetic may underflow or overflow",
                    ));
                }
            }
        }
        Ok(())
    }
}

pub fn compile(
    program: &[SharedInstruction],
    config: SharedMemoryConfig,
) -> Result<CompiledSharedMemory, SharedMemoryError> {
    if config.workgroup_size != 64 {
        return Err(SharedMemoryError(
            "shared LDS requires exactly two full Wave32s",
        ));
    }
    if program.len() > 256 {
        return Err(SharedMemoryError("shared program exceeds 256 instructions"));
    }
    let mut ready = [false; 256];
    ready[2] = true;
    ready[3] = true;
    let mut pending = None;
    let mut ended = false;
    let mut transfers = 0;
    let mut added = [0u64; 16];
    let mut consumed = [0u64; 16];
    let mut msl = String::from(
        r"#include <metal_stdlib>
using namespace metal;
kernel void xenora_shared_compute(device const uint* input [[buffer(0)]], device uint* output [[buffer(1)]],
 uint index [[thread_position_in_grid]], uint lid [[thread_index_in_threadgroup]],
 uint sid [[simdgroup_index_in_threadgroup]], uint lane [[thread_index_in_simdgroup]],
 uint sw [[threads_per_simdgroup]], uint group_size [[threads_per_threadgroup]]) {
 // Uniform failure guard; the native wrapper rejects this layout before dispatch.
 if(sw!=32u || group_size!=128u) return;
 uint base=index-lid;
 uint guest=sid*32u+lane;
 threadgroup atomic_uint counter[16];
 if(lid<16u) atomic_store_explicit(&counter[lid],input[base+64u+lid],memory_order_relaxed);
 threadgroup_barrier(mem_flags::mem_threadgroup);
 uint v[256];
 if(sid<2u) { v[2]=guest; v[3]=input[base+guest]; }
",
    );
    let mut ir = String::from(
        "shared LDS: full Wave32s; M0=0; 16 workgroup-shared counters; frame_words=128; words0..63 guest v3; words64..79 counters; words80..127 preserved; LGKM separate from rendezvous\n",
    );
    for instruction in program {
        if ended {
            return Err(SharedMemoryError("instruction follows endpgm"));
        }
        match *instruction {
            SharedInstruction::Move { dst, src } => {
                if dst < 2 || pending == Some(dst) {
                    return Err(SharedMemoryError("move destination reserved or pending"));
                }
                let value = match src {
                    SharedSource::Immediate(value) => format!("{value}u"),
                    SharedSource::Register(r) => {
                        if r < 2 || !ready[usize::from(r)] {
                            return Err(SharedMemoryError(
                                "move source reserved, uninitialized or pending",
                            ));
                        }
                        format!("v[{r}]")
                    }
                };
                let _ = writeln!(msl, "if(sid<2u) {{ v[{dst}]={value}; }}");
                ready[usize::from(dst)] = true;
            }
            SharedInstruction::Append { dst, byte_offset }
            | SharedInstruction::Consume { dst, byte_offset } => {
                if pending.is_some() {
                    return Err(SharedMemoryError(
                        "shared transfer requires prior LGKM completion",
                    ));
                }
                if dst < 2 || byte_offset % 4 != 0 || byte_offset > 60 {
                    return Err(SharedMemoryError(
                        "shared counter offset or destination outside contract",
                    ));
                }
                let add = matches!(instruction, SharedInstruction::Append { .. });
                let slot = usize::from(byte_offset / 4);
                if add {
                    added[slot] += 64;
                } else {
                    consumed[slot] += 64;
                }
                let op = if add { "add" } else { "sub" };
                let _ = writeln!(
                    msl,
                    "if(sid<2u) {{ uint old=0u; if(lane==0u) old=atomic_fetch_{op}_explicit(&counter[{slot}],32u,memory_order_relaxed); v[{dst}]=simd_broadcast(old,0u); }}"
                );
                ready[usize::from(dst)] = false;
                pending = Some(dst);
                transfers += 1;
            }
            SharedInstruction::WaitLgkm => {
                if let Some(dst) = pending.take() {
                    ready[usize::from(dst)] = true;
                }
                msl.push_str("// LGKM-zero: shared result ready; no workgroup rendezvous.\n");
            }
            SharedInstruction::WaitVm | SharedInstruction::WaitVs | SharedInstruction::WaitExp => {
                msl.push_str("// Unrelated counter wait: LGKM remains unchanged.\n");
            }
            SharedInstruction::Barrier => {
                if pending.is_some() {
                    return Err(SharedMemoryError(
                        "barrier requires explicit prior LGKM completion",
                    ));
                }
                msl.push_str(
                    "threadgroup_barrier(mem_flags::mem_threadgroup); // guest S_BARRIER\n",
                );
            }
            SharedInstruction::End => {
                if pending.is_some() {
                    return Err(SharedMemoryError("endpgm has pending LGKM result"));
                }
                ended = true;
            }
        }
        let _ = writeln!(ir, "{instruction:?}");
    }
    if !ended || transfers == 0 {
        return Err(SharedMemoryError(
            "shared program requires transfer and endpgm",
        ));
    }
    if !ready[3] {
        return Err(SharedMemoryError("output register is not ready"));
    }
    msl.push_str("threadgroup_barrier(mem_flags::mem_threadgroup); // ABI counter readback\nif(sid<2u) output[base+guest]=v[3];\nif(lid>=64u && lid<80u) output[index]=atomic_load_explicit(&counter[lid-64u],memory_order_relaxed);\nif(lid>=80u) output[index]=input[index];\n}\n");
    Ok(CompiledSharedMemory {
        msl,
        ir,
        workgroup_size: config.workgroup_size,
        added,
        consumed,
    })
}

/// Decode the original byte stream through Xenora's central decoder, then admit
/// only this dedicated shared-memory subset. DS61/62 and SOPP10 must first be
/// enabled by the producer's decoder integration; there is no raw-byte fallback.
pub fn compile_shared_memory(
    architecture: xenora_decoder::Architecture,
    bytes: &[u8],
    config: SharedMemoryConfig,
) -> Result<CompiledSharedMemory, SharedMemoryError> {
    use xenora_decoder::{Instruction, MemoryControlOp, VectorSource};
    if bytes.len() > 1024 {
        return Err(SharedMemoryError("shared byte stream exceeds 1024 bytes"));
    }
    let decoded = xenora_decoder::decode(architecture, bytes)
        .map_err(|_| SharedMemoryError("shared byte stream failed central decoding"))?;
    let mut program = Vec::new();
    for line in decoded {
        let a = u32::from_le_bytes(
            bytes[line.offset..line.offset + 4]
                .try_into()
                .expect("decoded word"),
        );
        let op = if a >> 26 == 54 && matches!((a >> 18) & 255, 61 | 62) {
            let b = u32::from_le_bytes(
                bytes[line.offset + 4..line.offset + 8]
                    .try_into()
                    .expect("decoded DS word"),
            );
            if a & 0x30000 != 0 || b & 0x00ffffff != 0 {
                return Err(SharedMemoryError(
                    "shared DS requires LDS and zero unused operands",
                ));
            }
            let dst = (b >> 24) as u8;
            let byte_offset = a as u16;
            if (a >> 18) & 255 == 61 {
                SharedInstruction::Consume { dst, byte_offset }
            } else {
                SharedInstruction::Append { dst, byte_offset }
            }
        } else if a == 0xbf8a0000 {
            SharedInstruction::Barrier
        } else {
            match line.instruction {
                Instruction::MoveB32 { dst, src } => {
                    if a & 0xfe01fe00 != 0x7e000200 {
                        return Err(SharedMemoryError("shared program requires plain V_MOV_B32"));
                    }
                    let src = match src {
                        VectorSource::Immediate(v) => SharedSource::Immediate(v),
                        VectorSource::Register(r) => SharedSource::Register(r),
                        VectorSource::Scalar(_) => {
                            return Err(SharedMemoryError(
                                "shared program excludes scalar MOV sources",
                            ));
                        }
                    };
                    SharedInstruction::Move { dst, src }
                }
                Instruction::WaitLgkm
                | Instruction::MemoryControl {
                    op: MemoryControlOp::WaitLgkm,
                    ..
                } => SharedInstruction::WaitLgkm,
                Instruction::WaitLoad | Instruction::WaitVmcnt => SharedInstruction::WaitVm,
                Instruction::WaitStore => SharedInstruction::WaitVs,
                Instruction::MemoryControl {
                    op: MemoryControlOp::WaitExp,
                    ..
                } => SharedInstruction::WaitExp,
                Instruction::EndProgram => SharedInstruction::End,
                _ => return Err(SharedMemoryError("instruction outside shared LDS contract")),
            }
        };
        program.push(op);
    }
    compile(&program, config)
}
