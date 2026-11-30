// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded affine fragment LOD compatibility policy, not general AMD numerical identity.
//! RDNA2 ISA IMAGE_GET_LOD (opcode96) defines clamped/raw result order.
//! https://gpuopen.com/download/rdna2-shader-instruction-set-architecture.pdf
//! Native queries evaluate the footprint; no host-calculated LOD is uploaded.
use crate::{CompileError, LaunchError};
use std::fmt::Write;
use xenora_decoder::{Architecture, Instruction, MemoryControlOp, VectorSource};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageLodClamp {
    ZeroToSix,
    ZeroToTwo,
    OneToThree,
}
impl ImageLodClamp {
    pub const fn bounds(self) -> [u8; 2] {
        match self {
            Self::ZeroToSix => [0, 6],
            Self::ZeroToTwo => [0, 2],
            Self::OneToThree => [1, 3],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageLodConfig {
    pub exponent: i8,
    pub clamp: ImageLodClamp,
    pub readback: [u8; 4],
}
/// Owned, immutable program and geometry; no caller-controlled MSL or dispatch fields.
#[derive(Debug)]
pub struct CompiledImageLod {
    msl: String,
    config: ImageLodConfig,
}
impl CompiledImageLod {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    pub const fn config(&self) -> ImageLodConfig {
        self.config
    }
    /// Original texels in mip-major order, 64x64 through 1x1. Values are not sampled.
    pub fn validate_texture(&self, words: &[u32]) -> Result<(), LaunchError> {
        if words.len() == 5461 {
            Ok(())
        } else {
            Err(LaunchError(
                "LOD requires exactly seven complete R32Float mip levels (5461 words)",
            ))
        }
    }
}
/// Compile one normalized DIM2D query in a fixed full-quad 16x16 affine draw.
pub fn compile_image_lod(
    architecture: Architecture,
    bytes: &[u8],
    config: ImageLodConfig,
) -> Result<CompiledImageLod, CompileError> {
    let fail = |offset, reason| CompileError::Verify { offset, reason };
    if !(-2..=4).contains(&config.exponent) {
        return Err(fail(0, "LOD exponent outside exact -2..4 domain"));
    }
    if bytes.len() > 2048 {
        return Err(fail(0, "LOD program exceeds 2048 bytes"));
    }
    let decoded = xenora_decoder::decode(architecture, bytes).map_err(CompileError::Decode)?;
    if decoded.len() > 256 {
        return Err(fail(0, "LOD program exceeds 256 instructions"));
    }
    // 0=uninitialized, 1=original U, 2=original V, 3=other initialized value.
    let mut origin = [0u8; 256];
    origin[2] = 1;
    origin[3] = 2;
    let mut used = [false; 256];
    used[2..4].fill(true);
    let mut pending = [false; 256];
    let mut queried = false;
    let mut ended = false;
    let mut body = String::new();
    for line in decoded {
        let err = |reason| fail(line.offset, reason);
        if ended {
            return Err(err("instruction after LOD END"));
        }
        let read = |r: u8| {
            if r >= 2 && origin[usize::from(r)] != 0 && !pending[usize::from(r)] {
                Ok(())
            } else {
                Err(err("LOD source reserved, uninitialized or VM-pending"))
            }
        };
        match line.instruction {
            Instruction::MoveB32 { dst, src } => {
                let raw =
                    u32::from_le_bytes(bytes[line.offset..line.offset + 4].try_into().unwrap());
                if dst < 2 || pending[usize::from(dst)] || raw & 0xfe01fe00 != 0x7e000200 {
                    return Err(err(
                        "LOD MOV destination reserved/pending or nonplain encoding",
                    ));
                }
                let (value, tag) = match src {
                    VectorSource::Register(r) => {
                        read(r)?;
                        used[usize::from(r)] = true;
                        (format!("v{r}"), origin[usize::from(r)])
                    }
                    VectorSource::Immediate(v) => (format!("{v}u"), 3),
                    _ => return Err(err("LOD scalar MOV unsupported")),
                };
                writeln!(body, "v{dst}={value};").unwrap();
                origin[usize::from(dst)] = tag;
                used[usize::from(dst)] = true;
            }
            Instruction::ImageGetLod {
                address,
                data,
                resource,
                sampler,
            } => {
                if queried || resource != 0 || sampler != 8 || data < 2 {
                    return Err(err(
                        "LOD requires one query with resource0 sampler8 and dst>=2",
                    ));
                }
                read(address)?;
                read(address + 1)?;
                if origin[usize::from(address)] != 1 || origin[usize::from(address) + 1] != 2 {
                    return Err(err(
                        "LOD coordinates must copy original affine U,V in order",
                    ));
                }
                // Snapshot coordinates before either result is assigned, including alias cases.
                writeln!(body,"{{ float2 uv=as_type<float2>(uint2(v{address},v{}));\nfloat clamped=t.calculate_clamped_lod(s,uv);\nfloat raw=t.calculate_unclamped_lod(s,uv);\nv{data}=as_type<uint>(clamped);v{}=as_type<uint>(raw); }}",address+1,data+1).unwrap();
                for r in usize::from(data)..usize::from(data) + 2 {
                    origin[r] = 3;
                    used[r] = true;
                    pending[r] = true;
                }
                queried = true;
            }
            Instruction::WaitLoad | Instruction::WaitVmcnt => pending.fill(false),
            Instruction::WaitStore
            | Instruction::WaitLgkm
            | Instruction::MemoryControl {
                op: MemoryControlOp::WaitLgkm | MemoryControlOp::WaitExp,
                ..
            } => {}
            Instruction::EndProgram => {
                if pending.iter().any(|v| *v) {
                    return Err(err("LOD END requires VM-zero"));
                }
                ended = true;
            }
            _ => return Err(err("instruction outside dedicated IMAGE_GET_LOD subset")),
        }
    }
    if !ended || !queried {
        return Err(fail(0, "LOD requires one query and final END"));
    }
    for r in config.readback {
        if r < 2 || origin[usize::from(r)] != 3 {
            return Err(fail(
                0,
                "LOD readback must be a ready constant or query result",
            ));
        }
    }
    let scale = 2f32.powi(i32::from(config.exponent) - 2);
    let mut msl = format!(
        "#include <metal_stdlib>\nusing namespace metal;\nstruct LodVertex {{ float4 position [[position]]; float2 uv; }};\nvertex LodVertex xenora_lod_vertex(uint id [[vertex_id]]) {{\nfloat2 p=id==0?float2(-1,-1):(id==1?float2(3,-1):float2(-1,3));\nLodVertex o;o.position=float4(p,0,1);o.uv=(p+1)*0.5f*{scale:.8}f;return o;}}\nfragment uint4 xenora_lod_fragment(LodVertex in [[stage_in]], texture2d<float> t [[texture(0)]], sampler s [[sampler(0)]]) {{\nuint v2=as_type<uint>(in.uv.x),v3=as_type<uint>(in.uv.y);\n"
    );
    for (r, yes) in used.iter().enumerate().skip(4) {
        if *yes {
            writeln!(msl, "uint v{r};").unwrap();
        }
    }
    msl.push_str(&body);
    let [a, b, c, d] = config.readback;
    writeln!(msl, "return uint4(v{a},v{b},v{c},v{d});\n}}").unwrap();
    Ok(CompiledImageLod { msl, config })
}
