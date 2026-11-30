// SPDX-License-Identifier: GPL-3.0-or-later
//! AMD RDNA2 §12.13: LDS_BASE + OFFSET16 + M0[15:0] + TID*4.
//! Synthetic M0=0 and one exclusive 1024-byte LDS_BASE slice per logical lane.
use super::*;
use xenora_decoder::MemoryControlOp;

pub(super) fn compile(
    decoded: &[DecodedInstruction],
    code: &[u8],
    config: WaveConfig,
) -> Result<CompiledShader, CompileError> {
    let mut ready = [false; 256];
    ready[2] = true;
    let mut pending = false;
    let mut destination = None;
    let mut ended = false;
    let wave = config.size.lanes();
    let mut msl = format!(
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void xenora_compute(device const uint* input [[buffer(0)]], device uint* output [[buffer(1)]], uint index [[thread_position_in_grid]]) {{\nif(index%264u!=0u)return;\nuint tid=(index/264u)%{wave}u;\nuint memory[256]; uint v[256]; v[2]=0u;\nfor(uint j=0u;j<256u;++j) memory[j]=input[index+j];\n"
    );
    let mut ir = String::from(
        "ADDTID: synthetic M0=0; LDS_BASE=exclusive per-lane 1024-byte slice; TID=logical lane modulo selected wave; eight preserved tail words; maximum 128 lanes\n",
    );
    for line in decoded {
        let error = |reason| CompileError::Verify {
            offset: line.offset,
            reason,
        };
        if ended {
            return Err(error("instruction follows endpgm"));
        }
        match line.instruction {
            Instruction::MoveB32 { dst, src } => {
                let raw =
                    u32::from_le_bytes(code[line.offset..line.offset + 4].try_into().unwrap());
                if raw & 0xfe01fe00 != 0x7e000200 || dst < 2 || destination == Some(dst) {
                    return Err(error(
                        "ADDTID move requires plain unreserved nonpending destination",
                    ));
                }
                let value = match src {
                    VectorSource::Immediate(bits) => format!("{bits}u"),
                    VectorSource::Register(r) if r >= 2 && ready[usize::from(r)] => {
                        format!("v[{r}]")
                    }
                    _ => {
                        return Err(error(
                            "ADDTID move source is reserved, pending or unsupported",
                        ));
                    }
                };
                append_msl(&mut msl, &format!("v[{dst}]={value};\n"))?;
                ready[usize::from(dst)] = true;
            }
            Instruction::LocalAddTid {
                store,
                data,
                offset,
            } => {
                if pending {
                    return Err(error("ADDTID requires prior LGKM completion"));
                }
                if data < 2 || offset % 4 != 0 || u32::from(offset) + 4 * wave > 1024 {
                    return Err(error(
                        "ADDTID register or aligned whole-wave address span outside private slice",
                    ));
                }
                let word = offset / 4;
                if store {
                    if !ready[usize::from(data)] {
                        return Err(error("ADDTID store reads uninitialized VGPR"));
                    }
                    append_msl(&mut msl, &format!("memory[{word}u+tid]=v[{data}];\n"))?;
                } else {
                    append_msl(&mut msl, &format!("v[{data}]=memory[{word}u+tid];\n"))?;
                    ready[usize::from(data)] = false;
                    destination = Some(data);
                }
                pending = true;
            }
            Instruction::WaitLgkm
            | Instruction::MemoryControl {
                op: MemoryControlOp::WaitLgkm,
                ..
            } => {
                if let Some(dst) = destination.take() {
                    ready[usize::from(dst)] = true;
                }
                pending = false;
            }
            Instruction::EndProgram => {
                if pending {
                    return Err(error("ADDTID end requires LGKM completion"));
                }
                ended = true;
            }
            _ => {
                return Err(error(
                    "ADDTID admits only plain MOV, ADDTID transfers and LGKM-zero waits",
                ));
            }
        }
        use std::fmt::Write;
        let _ = writeln!(ir, "{line}");
    }
    if !ended {
        return Err(replay_error("ADDTID program requires endpgm"));
    }
    append_msl(
        &mut msl,
        "for(uint j=0u;j<256u;++j) output[index+j]=memory[j];\nfor(uint j=256u;j<264u;++j) output[index+j]=input[index+j];\n}\n",
    )?;
    Ok(CompiledShader {
        config,
        frame_words: 264,
        memory_guard: vec![],
        disassembly: decoded.iter().map(|i| format!("{i}\n")).collect(),
        ir,
        msl,
    })
}
