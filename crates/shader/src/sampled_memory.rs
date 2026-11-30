// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed readonly 1D point samples or 2D gathers, with a disjoint output image.
//! RDNA2 address fields: https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture
//! Gather ordering is an explicit cross-generation/API inference, not AMD hardware evidence:
//! https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/gather4--sm5---asm-
//! https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna35_instruction_set_architecture.pdf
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
    // Sample/gather results hold their complete pending VGPR range until a load wait.
    // A store has a separate completion obligation.
    let mut load: Option<std::ops::Range<usize>> = None;
    let gather = decoded.iter().any(|line| matches!(line.instruction, Instruction::ImageSampleMemory { op, .. } if op.is_gather()));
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
                if dst < 2 || load.as_ref().is_some_and(|range| range.contains(&dst)) {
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
                if op.is_gather() != gather {
                    return Err(error("cannot mix 1D samples and 2D gathers"));
                }
                let words = if gather { 4 } else { 1 };
                let dst = usize::from(data);
                if dst + words > 256 {
                    return Err(error("sample result span exceeds VGPRs"));
                }
                let base = usize::from(address);
                let coordinate = usize::from(op.coordinate_index());
                let compare = op.comparison_index().map(usize::from);
                let offset = op.offset_index().map(usize::from);
                for i in 0..usize::from(op.address_words()) {
                    let bits = constant(base + i)?;
                    if i != coordinate
                        && !(gather && i == coordinate + 1)
                        && Some(i) != compare
                        && Some(i) != offset
                        && bits != 0
                    {
                        return Err(error(
                            "sample LOD, bias, clamp and derivatives must be positive zero",
                        ));
                    }
                }
                // Resolve every source before writing any destination, including aliases.
                let reference = if let Some(i) = compare {
                    let value = constant(base + i)?;
                    if !(0x0080_0000..0x7f80_0000).contains(&value) {
                        return Err(error(
                            "sample comparison reference must be positive normal F32",
                        ));
                    }
                    Some(value)
                } else {
                    None
                };
                let offset_bits = if let Some(i) = offset {
                    constant(base + i)?
                } else {
                    0
                };
                let valid_offset = if gather { 0x3f3f } else { 63 };
                if offset_bits & !valid_offset != 0 {
                    return Err(error("sample offset contains unsupported fields"));
                }
                let dx = ((offset_bits as i32) << 26) >> 26;
                let dy = (((offset_bits >> 8) as i32) << 26) >> 26;
                let texels: Vec<i32> = if gather {
                    let boundary = |r| -> Result<i32, CompileError> {
                        let bits = constant(r)?;
                        (1..=3).find(|&i| (i as f32 / 4.0).to_bits() == bits)
                            .ok_or_else(|| error("gather coordinate must be an interior normalized texel boundary"))
                    };
                    let x = boundary(base + coordinate)? - 1 + dx;
                    let y = boundary(base + coordinate + 1)? - 1 + dy;
                    // RDNA2 ordering inference: Microsoft gather4 specifies these
                    // half-texel signs; later AMD RDNA guides confirm lower-left CCW.
                    [(x, y + 1), (x + 1, y + 1), (x + 1, y), (x, y)]
                        .into_iter()
                        .map(|(x, y)| y.clamp(0, 3) * 4 + x.clamp(0, 3))
                        .collect()
                } else {
                    let bits = constant(base + coordinate)?;
                    let texel = (0..16)
                        .find(|&i| ((2 * i + 1) as f32 / 32.0).to_bits() == bits)
                        .ok_or_else(|| {
                            error("sample coordinate must be an exact normalized texel center")
                        })?;
                    vec![(texel + dx).clamp(0, 15)]
                };
                for (i, texel) in texels.into_iter().enumerate() {
                    let expression = if let Some(reference) = reference {
                        format!("({reference}u <= input[index+{texel}u] ? 1065353216u : 0u)")
                    } else {
                        format!("input[index+{texel}u]")
                    };
                    append_msl(&mut msl, &format!("v[{}]={expression};\n", dst + i))?;
                    ready[dst + i] = false;
                    known[dst + i] = None;
                }
                load = Some(dst..dst + words);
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
                if let Some(range) = load.take() {
                    for dst in range {
                        ready[dst] = true;
                    }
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
        ir: String::from(if gather {
            "readonly 4x4 R32_FLOAT image; normalized interior-boundary gather at mip zero; four pending results in lower-left counter-clockwise order (RDNA2 inference); disjoint eight-word output image; positive-normal input admission\n"
        } else {
            "readonly 16-texel R32_FLOAT image; normalized point sampling at mip zero; disjoint eight-word output image; positive-normal input admission\n"
        }),
        msl,
    })
}
