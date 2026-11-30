// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent raw-byte oracle for a bounded IMAGE_GET_LOD compatibility policy.
//!
//! RDNA2 ISA sections 12.16 and 13.7 (tables 100/101): opcode96, clamped/raw FP32.
//! Encoding corroboration: llvmorg-20.1.8 llvm/test/MC/AMDGPU/gfx10_asm_mimg.s.
//! AMD LLPC 40cb8d95ad8d6f7f1652e3fd47d39667594cce08:
//! lgc/builder/ImageBuilder.cpp:1539 and llpc/translator/lib/SPIRV/SPIRVReader.cpp:7835.
//! Exact exponent/clamp answers are project policy, not general AMD bit equivalence.
//!
//! Synthetic binding: resource s[0:7], sampler s[8:11]; 64x64, seven mips,
//! base0, normalized, linear min/mag/mip, clamp-to-edge, anisotropy16, zero bias.
//! Full fragment quads with affine equal-axis texel derivatives of magnitude 2^k.
//! Initial v2/v3 are symbolic U/V; all other VGPRs are uninitialized. This API
//! describes the fixed binding, not arbitrary descriptor bytes or arbitrary pixels.
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub detail: &'static str,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.detail)
    }
}
impl std::error::Error for Error {}
fn error(detail: &'static str) -> Error {
    Error { detail }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Value {
    U,
    V,
    Bits(u32),
}

/// Returns the selected ready registers as FP32/raw bits. Readback of symbolic
/// coordinates rejects: no pixel position is supplied by this oracle's API.
/// Exactly one query, at most 256 instructions and 2048 bytes are admitted.
pub fn execute(
    code: &[u8],
    exponent: i32,
    lod_clamp: [u32; 2],
    readback: [u8; 4],
) -> Result<[u32; 4], Error> {
    if !(-2..=4).contains(&exponent) {
        return Err(error("affine exponent"));
    }
    if ![[0, 6], [0, 2], [1, 3]].contains(&lod_clamp) {
        return Err(error("LOD clamp"));
    }
    if code.is_empty() || code.len() > 2048 || !code.len().is_multiple_of(4) {
        return Err(error("code size"));
    }
    let words: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let mut regs = [None; 256];
    regs[2] = Some(Value::U);
    regs[3] = Some(Value::V);
    let mut pending = [false; 256];
    let mut pc = 0;
    let mut instructions = 0;
    let mut queries = 0;
    let mut ended = false;
    while pc < words.len() {
        instructions += 1;
        if instructions > 256 {
            return Err(error("instruction limit"));
        }
        let w = words[pc];
        pc += 1;
        match w {
            0xbf810000 => {
                if pc != words.len() {
                    return Err(error("trailing code"));
                }
                if queries != 1 {
                    return Err(error("exactly one query required"));
                }
                if pending.iter().any(|v| *v) {
                    return Err(error("pending VM at END"));
                }
                ended = true;
            }
            0xbf8c3f70 | 0xbc7d0000 => pending.fill(false),
            // Canonical unrelated LGKM, EXP and VS waits do not complete VM.
            0xbf8cc07f | 0xbd7d0000 | 0xbbfd0000 | 0xbcfd0000 => {}
            0xf1800308 => {
                let tail = *words.get(pc).ok_or(error("truncated query"))?;
                pc += 1;
                if tail & 0xffff0000 != 0x00400000 {
                    return Err(error("resource/sampler or flags"));
                }
                let src = (tail & 255) as usize;
                let dst = ((tail >> 8) & 255) as usize;
                if src > 254 || !(2..=254).contains(&dst) {
                    return Err(error("register span"));
                }
                if pending[src] || pending[src + 1] || pending[dst] || pending[dst + 1] {
                    return Err(error("pending query operand"));
                }
                if regs[src] != Some(Value::U) || regs[src + 1] != Some(Value::V) {
                    return Err(error("affine coordinate provenance"));
                }
                queries += 1;
                if queries != 1 {
                    return Err(error("exactly one query required"));
                }
                let clamped = exponent.clamp(lod_clamp[0] as i32, lod_clamp[1] as i32);
                regs[dst] = Some(Value::Bits(integer_float_bits(clamped)));
                regs[dst + 1] = Some(Value::Bits(integer_float_bits(exponent)));
                pending[dst] = true;
                pending[dst + 1] = true;
            }
            _ if w & 0xfe01fe00 == 0x7e000200 => {
                let dst = ((w >> 17) & 255) as usize;
                if dst < 2 {
                    return Err(error("reserved destination"));
                }
                if pending[dst] {
                    return Err(error("pending MOV destination"));
                }
                let value = match w & 511 {
                    n @ 256..=511 => {
                        let src = (n - 256) as usize;
                        if pending[src] {
                            return Err(error("pending MOV source"));
                        }
                        regs[src].ok_or(error("uninitialized MOV source"))?
                    }
                    n @ 128..=192 => Value::Bits(n - 128),
                    n @ 193..=208 => Value::Bits((192i32 - n as i32) as u32),
                    n @ 240..=248 => Value::Bits(
                        [
                            0x3f000000, 0xbf000000, 0x3f800000, 0xbf800000, 0x40000000, 0xc0000000,
                            0x40800000, 0xc0800000, 0x3e22f983,
                        ][(n - 240) as usize],
                    ),
                    255 => {
                        let literal = *words.get(pc).ok_or(error("truncated literal"))?;
                        pc += 1;
                        Value::Bits(literal)
                    }
                    _ => return Err(error("MOV source class")),
                };
                regs[dst] = Some(value);
            }
            _ => return Err(error("unsupported encoding")),
        }
    }
    if !ended {
        return Err(error("missing END"));
    }
    let mut result = [0; 4];
    for (out, reg) in result.iter_mut().zip(readback) {
        match regs[reg as usize] {
            Some(Value::Bits(bits)) => *out = bits,
            _ => return Err(error("readback not initialized numeric value")),
        }
    }
    Ok(result)
}
// All admitted integers have exact binary32 encodings. No floating operations,
// Apple API, production helpers or logarithm approximation is used.
fn integer_float_bits(n: i32) -> u32 {
    let magnitude = [0, 0x3f800000, 0x40000000, 0x40400000, 0x40800000][n.unsigned_abs() as usize];
    magnitude | if n < 0 { 0x80000000 } else { 0 }
}
