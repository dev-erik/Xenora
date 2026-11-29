// SPDX-License-Identifier: GPL-3.0-or-later
//! Lane-private, bounded byte memory ABI. See docs/shader-memory.md.
use super::*;
use xenora_decoder::MemorySpace;

pub(super) const FRAME_WORDS: usize = 24;
struct Pending {
    first: usize,
    words: usize,
    vm: bool,
    vs: bool,
    lgkm: bool,
}

pub(super) fn compile(
    decoded: &[DecodedInstruction],
    code: &[u8],
    config: WaveConfig,
) -> Result<CompiledShader, CompileError> {
    let mut ready = [false; 256];
    let mut known = [None; 256];
    ready[2] = true;
    known[2] = Some(0u32);
    let mut pending: Option<Pending> = None;
    let mut ended = false;
    let mut msl = String::from(
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void xenora_compute(device const uint* input [[buffer(0)]], device uint* output [[buffer(1)]], uint index [[thread_position_in_grid]]) {\n if (index % 24u != 0u) return;\n uchar memory[96];\n uint v[256]; v[2] = 0u;\n for (uint j=0; j<96; ++j) memory[j] = uchar(input[index+j/4] >> ((j%4)*8));\n",
    );
    let mut ir =
        String::from("memory frame: 64 global bytes + 32 scratch bytes per logical lane\n");
    for line in decoded {
        let error = |reason| CompileError::Verify {
            offset: line.offset,
            reason,
        };
        if ended {
            return Err(error("instruction follows endpgm"));
        }
        let read = |r: usize| -> Result<(), CompileError> {
            if !(2..256).contains(&r) || !ready[r] {
                Err(error(
                    "memory program reads uninitialized, reserved or pending VGPR",
                ))
            } else {
                Ok(())
            }
        };
        let mut statement = String::new();
        match line.instruction {
            Instruction::MoveB32 { dst, src } => {
                let raw =
                    u32::from_le_bytes(code[line.offset..line.offset + 4].try_into().unwrap());
                if raw & 0xfe01fe00 != 0x7e000200 {
                    return Err(error("memory program requires plain V_MOV_B32"));
                }
                if dst == 2 && !matches!(src, VectorSource::Immediate(_)) {
                    return Err(error("scratch offset requires a constant move"));
                }
                let dst = usize::from(dst);
                if dst < 2 {
                    return Err(error("memory frame base registers are immutable"));
                }
                if pending
                    .as_ref()
                    .is_some_and(|p| dst >= p.first && dst < p.first + p.words)
                {
                    return Err(error("move overwrites pending load"));
                }
                let (expr, value) = match src {
                    VectorSource::Immediate(bits) => (format!("{bits}u"), Some(bits)),
                    VectorSource::Register(r) => {
                        read(usize::from(r))?;
                        (format!("v[{r}]"), known[usize::from(r)])
                    }
                    VectorSource::Scalar(_) => {
                        return Err(error("memory frame has no scalar input contract"));
                    }
                };
                let _ = writeln!(statement, "v[{dst}] = {expr};");
                ready[dst] = true;
                known[dst] = value;
            }
            Instruction::Memory {
                op,
                address,
                data,
                offset,
            } => {
                if pending.is_some() {
                    return Err(error(
                        "memory operation requires completion of prior transfer",
                    ));
                }
                let scratch = op.space() == MemorySpace::Scratch;
                if address != if scratch { 2 } else { 0 } {
                    return Err(error("memory address is outside the fixed frame ABI"));
                }
                let base = if scratch {
                    i64::from(
                        known[2].ok_or_else(|| error("scratch offset must be a known constant"))?,
                    )
                } else {
                    0
                };
                let local = base + i64::from(offset);
                let bytes = usize::from(op.bytes());
                let limit = if scratch { 32 } else { 64 };
                if local < 0 || local + bytes as i64 > limit {
                    return Err(error("complete memory access must fit its lane window"));
                }
                if !(local as usize).is_multiple_of(bytes.min(4)) {
                    return Err(error(
                        "memory access requires natural alignment up to four bytes",
                    ));
                }
                let position = local as usize + if scratch { 64 } else { 0 };
                let first = usize::from(data);
                let words = usize::from(op.words());
                if first < 3 || first + words > 256 {
                    return Err(error(
                        "memory data span overlaps reserved registers or exceeds VGPRs",
                    ));
                }
                if op.is_store() {
                    for r in first..first + words {
                        read(r)?;
                    }
                    for b in 0..bytes {
                        let shift = (b % 4) * 8 + if op.high_half() { 16 } else { 0 };
                        let _ = writeln!(
                            statement,
                            "memory[{}] = uchar(v[{}] >> {shift}u);",
                            position + b,
                            first + b / 4
                        );
                    }
                } else {
                    if op.is_d16() {
                        read(first)?;
                    }
                    for w in 0..words {
                        let width = (bytes - w * 4).min(4);
                        let mut value = (0..width)
                            .map(|b| {
                                format!("(uint(memory[{}]) << {}u)", position + w * 4 + b, b * 8)
                            })
                            .collect::<Vec<_>>()
                            .join(" | ");
                        if op.signed() {
                            value = format!(
                                "uint(as_type<int>(({value}) << {}u) >> {}u)",
                                32 - width * 8,
                                32 - width * 8
                            );
                        }
                        if op.is_d16() {
                            value = if op.high_half() {
                                format!("(v[{first}] & 65535u) | (({value}) << 16u)")
                            } else {
                                format!("(v[{first}] & 4294901760u) | (({value}) & 65535u)")
                            };
                        }
                        let _ = writeln!(statement, "v[{}] = {value};", first + w);
                        ready[first + w] = false;
                        known[first + w] = None;
                    }
                }
                pending = Some(Pending {
                    first,
                    words: if op.is_store() { 0 } else { words },
                    vm: !op.is_store(),
                    vs: op.is_store(),
                    lgkm: op.space() == MemorySpace::Flat,
                });
            }
            Instruction::WaitLoad
            | Instruction::WaitVmcnt
            | Instruction::WaitLgkm
            | Instruction::WaitStore => {
                if let Some(p) = pending.as_mut() {
                    match line.instruction {
                        Instruction::WaitLoad | Instruction::WaitVmcnt => p.vm = false,
                        Instruction::WaitStore => p.vs = false,
                        _ => p.lgkm = false,
                    }
                    if !p.vm && !p.vs && !p.lgkm {
                        ready[p.first..p.first + p.words].fill(true);
                        pending = None;
                    }
                }
            }
            Instruction::EndProgram => {
                if pending.is_some() {
                    return Err(error("endpgm requires all memory transfers completed"));
                }
                ended = true;
            }
            _ => return Err(error("instruction has no bounded memory frame contract")),
        }
        let _ = writeln!(ir, "{line}");
        append_msl(&mut msl, &statement)?;
    }
    if !ended {
        return Err(CompileError::Verify {
            offset: decoded.last().map_or(0, |i| i.offset),
            reason: "memory program requires endpgm",
        });
    }
    append_msl(
        &mut msl,
        "for (uint j=0; j<24; ++j) output[index+j] = uint(memory[j*4]) | (uint(memory[j*4+1])<<8u) | (uint(memory[j*4+2])<<16u) | (uint(memory[j*4+3])<<24u);\n}\n",
    )?;
    Ok(CompiledShader {
        config,
        frame_words: FRAME_WORDS,
        disassembly: decoded.iter().map(|line| format!("{line}\n")).collect(),
        ir,
        msl,
    })
}
