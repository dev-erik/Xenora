// SPDX-License-Identifier: GPL-3.0-or-later
//! RDNA2 70648 §12.18.3 p230: SADDR64 + signed OFFSET12 + wave-local TID*4.
//! Dedicated synthetic wave allocation; LDS=0, no M0 contribution (Table 51).
use crate::{CompileError, LaunchError, WaveSize};
use std::fmt::Write;
use xenora_decoder::{Architecture, Instruction, MemoryControlOp, VectorSource};
pub const FRAME_WORDS: usize = 1152;
pub const ENTRY_POINT: &str = "xenora_global_addtid_compute";
#[derive(Clone, Copy, Debug)]
pub struct GlobalAddtidConfig {
    pub wave: WaveSize,
}
#[derive(Debug)]
pub struct CompiledGlobalAddtid {
    msl: String,
    ir: String,
    wave: WaveSize,
}
impl CompiledGlobalAddtid {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    pub fn ir(&self) -> &str {
        &self.ir
    }
    pub const fn frame_words(&self) -> usize {
        FRAME_WORDS
    }
    pub const fn wave_size(&self) -> WaveSize {
        self.wave
    }
    pub fn validate_input(&self, input: &[u32]) -> Result<(), LaunchError> {
        if input.is_empty()
            || input.len() > FRAME_WORDS * 32
            || !input.len().is_multiple_of(FRAME_WORDS)
        {
            return Err(LaunchError(
                "GLOBAL ADDTID requires 1..32 complete 1152-word wave frames",
            ));
        }
        Ok(())
    }
}
pub fn compile_global_addtid(
    bytes: &[u8],
    config: GlobalAddtidConfig,
) -> Result<CompiledGlobalAddtid, CompileError> {
    let error = |reason| CompileError::Verify { offset: 0, reason };
    if bytes.is_empty() || bytes.len() > 2048 {
        return Err(error("GLOBAL ADDTID program size outside bounds"));
    }
    let decoded =
        xenora_decoder::decode(Architecture::Gfx1030, bytes).map_err(CompileError::Decode)?;
    if decoded.len() > 256 {
        return Err(error("GLOBAL ADDTID program exceeds 256 instructions"));
    }
    let w = config.wave.lanes();
    let mut msl = format!(
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void {ENTRY_POINT}(device const uint* input [[buffer(0)]], device uint* output [[buffer(1)]], uint gid [[thread_position_in_grid]]) {{\nuint lane=gid%1152u; if(lane>={w}u) return; uint base=(gid/1152u)*1152u;\n// Each lane owns every word with this residue, including initialization.\nfor(uint i=lane;i<1152u;i+={w}u) output[base+i]=input[base+i];\nuint v[256]; v[2]=lane; v[3]=input[base+1024u+lane];\n"
    );
    let mut ir = format!(
        "global_addtid wave={w} frame=1152 scalar_base=2048 LDS=0; signed_offset+4*lane; private wave allocation\n"
    );
    let mut ready = [false; 256];
    ready[2] = true;
    ready[3] = true;
    let mut pending = [false; 256];
    let mut store_pending = false;
    let mut ended = false;
    let mut memory = false;
    for line in decoded {
        let fail = |reason| CompileError::Verify {
            offset: line.offset,
            reason,
        };
        if ended {
            return Err(fail("instruction after END"));
        }
        match line.instruction {
            Instruction::GlobalAddTid {
                store,
                data,
                saddr,
                offset,
            } => {
                let start = 2048 + i32::from(offset);
                if saddr != 0
                    || i32::from(offset) % (4 * w as i32) != 0
                    || start < 0
                    || start + 4 * w as i32 > 4096
                {
                    return Err(fail(
                        "GLOBAL ADDTID requires s[0:1], whole-wave plane offsets and in-bounds addresses",
                    ));
                }
                if store_pending {
                    return Err(fail("VS wait required before further memory"));
                }
                let d = usize::from(data);
                if store {
                    if pending.iter().any(|p| *p) || data < 2 || !ready[d] {
                        return Err(fail("store source unavailable or VM pending"));
                    }
                    writeln!(msl, "output[base+{}u+lane]=v[{data}];", start / 4).unwrap();
                    store_pending = true;
                } else {
                    if data < 3 || pending[d] {
                        return Err(fail("load destination reserved or pending"));
                    }
                    writeln!(msl, "v[{data}]=output[base+{}u+lane];", start / 4).unwrap();
                    ready[d] = true;
                    pending[d] = true;
                }
                memory = true;
            }
            Instruction::MoveB32 { dst, src } => {
                let word =
                    u32::from_le_bytes(bytes[line.offset..line.offset + 4].try_into().unwrap());
                if dst < 3 || pending[usize::from(dst)] || word & 0xfe01fe00 != 0x7e000200 {
                    return Err(fail("plain MOV requires writable nonpending destination"));
                }
                let value = match src {
                    VectorSource::Register(r)
                        if r >= 2 && ready[usize::from(r)] && !pending[usize::from(r)] =>
                    {
                        format!("v[{r}]")
                    }
                    VectorSource::Immediate(v) => format!("{v}u"),
                    _ => return Err(fail("MOV source unavailable")),
                };
                writeln!(msl, "v[{dst}]={value};").unwrap();
                ready[usize::from(dst)] = true;
            }
            Instruction::WaitLoad | Instruction::WaitVmcnt => pending.fill(false),
            Instruction::WaitStore => store_pending = false,
            Instruction::WaitLgkm
            | Instruction::MemoryControl {
                op: MemoryControlOp::WaitLgkm | MemoryControlOp::WaitExp,
                ..
            } => {}
            Instruction::EndProgram => {
                if store_pending || pending.iter().any(|p| *p) {
                    return Err(fail("END requires all VM and VS transfers complete"));
                }
                ended = true;
            }
            _ => return Err(fail("instruction outside dedicated GLOBAL ADDTID contract")),
        }
        writeln!(ir, "{}: {}", line.offset, line.instruction).unwrap();
    }
    if !ended || !memory {
        return Err(error("explicit END and GLOBAL ADDTID operation required"));
    }
    msl.push_str("output[base+1024u+lane]=v[3];\n}\n");
    Ok(CompiledGlobalAddtid {
        msl,
        ir,
        wave: config.wave,
    })
}
