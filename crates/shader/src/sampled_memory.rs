// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed, readonly point-sampled image and disjoint output-image contract.
use super::*;

pub(super) fn compile(
    decoded: &[DecodedInstruction],
    code: &[u8],
    config: WaveConfig,
) -> Result<CompiledShader, CompileError> {
    let mut ready = [false; 256];
    let mut known = [None; 256];
    ready[2] = true;
    known[2] = Some(0u32);
    // A sample has one pending VGPR; a store has only a completion obligation.
    let mut load: Option<usize> = None;
    let mut store = false;
    let mut ended = false;
    let mut msl = String::from(
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void xenora_compute(device const uint* input [[buffer(0)]], device uint* output [[buffer(1)]], uint index [[thread_position_in_grid]]) {\nif (index % 24u != 0u) return;\nuint v[256]; v[2]=0u;\nfor(uint j=0u;j<24u;++j) output[index+j]=input[index+j];\n",
    );
    for line in decoded {
        let error = |reason| CompileError::Verify {
            offset: line.offset,
            reason,
        };
        if ended {
            return Err(error("instruction follows endpgm"));
        }
        let read = |r: usize| {
            if !(2..256).contains(&r) || !ready[r] {
                Err(error(
                    "sample program reads reserved, uninitialized or pending VGPR",
                ))
            } else {
                Ok(())
            }
        };
        let constant = |r: usize| -> Result<u32, CompileError> {
            read(r)?;
            known[r].ok_or_else(|| error("sample address operands must be statically known"))
        };
        match line.instruction {
            Instruction::MoveB32 { dst, src } => {
                let raw =
                    u32::from_le_bytes(code[line.offset..line.offset + 4].try_into().unwrap());
                if raw & 0xfe01fe00 != 0x7e000200 {
                    return Err(error("sample program requires plain V_MOV_B32"));
                }
                let dst = usize::from(dst);
                if dst < 2 || load == Some(dst) {
                    return Err(error("move overwrites reserved or pending VGPR"));
                }
                let (expression, value) = match src {
                    VectorSource::Immediate(bits) => (format!("{bits}u"), Some(bits)),
                    VectorSource::Register(r) => {
                        read(usize::from(r))?;
                        (format!("v[{r}]"), known[usize::from(r)])
                    }
                    VectorSource::Scalar(_) => {
                        return Err(error("sample program has no scalar source contract"));
                    }
                };
                append_msl(&mut msl, &format!("v[{dst}]={expression};\n"))?;
                ready[dst] = true;
                known[dst] = value;
            }
            Instruction::ImageSampleMemory {
                op,
                address,
                data,
                resource,
                sampler,
            } => {
                if load.is_some() || store {
                    return Err(error("sample requires prior transfer completion"));
                }
                if resource != 0 || sampler != 16 || data < 2 || address < 2 {
                    return Err(error(
                        "sample requires fixed source image and sampler descriptors",
                    ));
                }
                let base = usize::from(address);
                let coordinate = usize::from(op.coordinate_index());
                let compare = op.comparison_index().map(usize::from);
                let offset = op.offset_index().map(usize::from);
                for i in 0..usize::from(op.address_words()) {
                    let bits = constant(base + i)?;
                    if i != coordinate && Some(i) != compare && Some(i) != offset && bits != 0 {
                        return Err(error(
                            "sample LOD, bias, clamp and derivatives must be positive zero",
                        ));
                    }
                }
                let coordinate_bits = constant(base + coordinate)?;
                let texel = (0u32..16)
                    .find(|&i| ((2 * i + 1) as f32 / 32.0).to_bits() == coordinate_bits)
                    .ok_or_else(|| {
                        error("sample coordinate must be an exact normalized texel center")
                    })?;
                let displacement = if let Some(i) = offset {
                    let bits = constant(base + i)?;
                    if bits & !63 != 0 {
                        return Err(error(
                            "sample offset requires only its signed six-bit S field",
                        ));
                    }
                    ((bits as i32) << 26) >> 26
                } else {
                    0
                };
                let texel = (texel as i32 + displacement).clamp(0, 15);
                // All address values are captured before the destination becomes pending.
                let expression = if let Some(i) = compare {
                    let reference = constant(base + i)?;
                    if !(0x0080_0000..0x7f80_0000).contains(&reference) {
                        return Err(error(
                            "sample comparison reference must be positive normal F32",
                        ));
                    }
                    // Positive normal IEEE floats have the same unsigned ordering.
                    format!("({reference}u <= input[index+{texel}u] ? 1065353216u : 0u)")
                } else {
                    format!("input[index+{texel}u]")
                };
                append_msl(&mut msl, &format!("v[{data}]={expression};\n"))?;
                let dst = usize::from(data);
                ready[dst] = false;
                known[dst] = None;
                load = Some(dst);
            }
            Instruction::ImageMemory {
                op,
                address,
                data,
                resource,
                dmask,
                returning,
            } => {
                if load.is_some() || store {
                    return Err(error("image store requires prior transfer completion"));
                }
                if op.opcode() != 9
                    || resource != 8
                    || dmask != 1
                    || returning
                    || address < 2
                    || address == 255
                {
                    return Err(error(
                        "sample output requires fixed separate image_store_mip resource",
                    ));
                }
                let coordinate = constant(usize::from(address))?;
                if coordinate >= 8 || constant(usize::from(address) + 1)? != 0 {
                    return Err(error(
                        "sample output coordinate or mip outside fixed resource",
                    ));
                }
                read(usize::from(data))?;
                append_msl(
                    &mut msl,
                    &format!("output[index+{}u]=v[{data}];\n", 16 + coordinate),
                )?;
                store = true;
            }
            Instruction::WaitLoad | Instruction::WaitVmcnt => {
                if let Some(dst) = load.take() {
                    ready[dst] = true;
                }
            }
            Instruction::WaitStore => {
                store = false;
            }
            Instruction::EndProgram => {
                if load.is_some() || store {
                    return Err(error("sample endpgm requires completed transfers"));
                }
                ended = true;
            }
            _ => return Err(error("instruction has no fixed sampled-image contract")),
        }
    }
    if !ended {
        return Err(replay_error("sample program requires endpgm"));
    }
    append_msl(&mut msl, "}\n")?;
    Ok(CompiledShader {
        config,
        frame_words: 24,
        memory_guard: vec![memory_guard::Step::SampleInputs],
        disassembly: decoded.iter().map(|line| format!("{line}\n")).collect(),
        ir: String::from(
            "readonly 16-texel R32_FLOAT image; normalized point sampling at mip zero; disjoint eight-word output image; positive-normal input admission\n",
        ),
        msl,
    })
}
