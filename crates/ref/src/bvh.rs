// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent raw-byte oracle for a bounded RDNA2 four-box query.
//!
//! Encoding: RDNA2 ISA tables 48, 49, 100, 101. Layout and semantics:
//! AMD GPURT 7b226d48b46b7e92fec3b9ecc5712e5bf2bf3dd9,
//! BoxNode1_0.hlsli, ShaderDefs.hlsli, IntersectCommon.hlsl, Common.hlsli.
//! Original integer interval/rank implementation; no production decoder helpers.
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
fn err(detail: &'static str) -> Error {
    Error { detail }
}
#[derive(Clone, Copy)]
enum Source {
    Register(usize),
    Bits(u32),
}
#[derive(Clone, Copy)]
enum Inst {
    Move(usize, Source),
    Query(bool, usize),
    Wait(bool),
    End,
}
fn decode(code: &[u8]) -> Result<Vec<Inst>, Error> {
    if code.is_empty() || code.len() > 2048 || !code.len().is_multiple_of(4) {
        return Err(err("code size"));
    }
    let words: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let mut p = 0;
    let mut result = Vec::new();
    let mut queries = 0;
    while p < words.len() {
        let w = words[p];
        p += 1;
        let inst = match w {
            0xbf810000 => {
                if p != words.len() {
                    return Err(err("trailing instructions"));
                }
                Inst::End
            }
            0xbf8c3f70 | 0xbc7d0000 => Inst::Wait(true),
            0xbf8cc07f | 0xbd7d0000 | 0xbbfd0000 | 0xbcfd0000 => Inst::Wait(false),
            0xf1989f01 | 0xf19c9f01 => {
                let tail = *words.get(p).ok_or(err("truncated query"))?;
                p += 1;
                if tail & !0xff00 != 2 {
                    return Err(err("query operands or flags"));
                }
                let dst = ((tail >> 8) & 255) as usize;
                if !(2..=252).contains(&dst) {
                    return Err(err("query destination span"));
                }
                queries += 1;
                Inst::Query(w == 0xf19c9f01, dst)
            }
            _ if w & 0xfe01fe00 == 0x7e000200 => {
                let dst = ((w >> 17) & 255) as usize;
                if dst < 2 {
                    return Err(err("reserved destination"));
                }
                let src = match w & 511 {
                    n @ 256..=511 => Source::Register((n - 256) as usize),
                    n @ 128..=192 => Source::Bits(n - 128),
                    n @ 193..=208 => Source::Bits((192i32 - n as i32) as u32),
                    240 => Source::Bits(0x3f000000),
                    241 => Source::Bits(0xbf000000),
                    242 => Source::Bits(0x3f800000),
                    243 => Source::Bits(0xbf800000),
                    244 => Source::Bits(0x40000000),
                    245 => Source::Bits(0xc0000000),
                    246 => Source::Bits(0x40800000),
                    247 => Source::Bits(0xc0800000),
                    248 => Source::Bits(0x3e22f983),
                    255 => {
                        let v = *words.get(p).ok_or(err("truncated literal"))?;
                        p += 1;
                        Source::Bits(v)
                    }
                    _ => return Err(err("unsupported MOV source")),
                };
                Inst::Move(dst, src)
            }
            _ => return Err(err("unsupported instruction")),
        };
        result.push(inst);
        if result.len() > 256 {
            return Err(err("instruction count"));
        }
    }
    if queries != 1 || !matches!(result.last(), Some(Inst::End)) {
        return Err(err("one query and final END required"));
    }
    Ok(result)
}
// Decode small signed integers from IEEE bits without a floating-point cast.
fn integer(bits: u32, low: i32, high: i32) -> Result<i32, Error> {
    let mag = bits & 0x7fffffff;
    let value = if mag == 0 {
        0
    } else {
        let exp = ((mag >> 23) & 255) as i32 - 127;
        if !(0..=7).contains(&exp) {
            return Err(err("nonintegral or out-of-domain float"));
        }
        let mant = (mag & 0x7fffff) | 0x800000;
        let shift = (23 - exp) as u32;
        if mant & ((1 << shift) - 1) != 0 {
            return Err(err("fractional float"));
        }
        let n = (mant >> shift) as i32;
        if bits >> 31 != 0 { -n } else { n }
    };
    if !(low..=high).contains(&value) {
        return Err(err("numeric domain"));
    }
    Ok(value)
}
fn intersections(arena: &[u8], ray: &[u32], wide: bool) -> Result<[u32; 4], Error> {
    if wide && ray[1] != 0 {
        return Err(err("high pointer"));
    }
    let pointer = ray[0];
    if pointer & 7 != 5 {
        return Err(err("node type"));
    }
    let start = u64::from(pointer >> 3) * 64;
    if start + 128 > arena.len() as u64 {
        return Err(err("node span"));
    }
    let node = &arena[start as usize..start as usize + 128];
    let word =
        |index: usize| u32::from_le_bytes(node[index * 4..index * 4 + 4].try_into().unwrap());
    if node[112..].iter().any(|&b| b != 0) {
        return Err(err("node padding"));
    }
    let e = if wide { 2 } else { 1 };
    let extent = integer(ray[e], 1, 128)?;
    let mut origin = [0; 3];
    let mut sign = [0; 3];
    for axis in 0..3 {
        origin[axis] = integer(ray[e + 1 + axis], -64, 64)?;
        let direction = ray[e + 4 + axis];
        if !matches!(direction, 0x3f800000 | 0xbf800000) || ray[e + 7 + axis] != direction {
            return Err(err("direction and inverse"));
        }
        sign[axis] = if direction >> 31 == 0 { 1 } else { -1 };
    }
    let mut hits = Vec::new();
    for child in 0..4 {
        let payload = word(child);
        if payload == u32::MAX {
            return Err(err("invalid child payload"));
        }
        let mut near = 0;
        let mut far = extent;
        for axis in 0..3 {
            let lo = integer(word(4 + 6 * child + axis), -64, 64)?;
            let hi = integer(word(7 + 6 * child + axis), -64, 64)?;
            if lo >= hi {
                return Err(err("box bounds"));
            }
            let a = (lo - origin[axis]) * sign[axis];
            let b = (hi - origin[axis]) * sign[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        if near == far {
            return Err(err("tangent interval"));
        }
        if near < far {
            hits.push((near, payload));
        }
    }
    let mut result = [u32::MAX; 4];
    // Rank by the number of strictly nearer hits, independent of AMD's network.
    for &(distance, payload) in &hits {
        if hits.iter().filter(|&&(d, _)| d == distance).count() != 1 {
            return Err(err("tied hit distances"));
        }
        let rank = hits.iter().filter(|&&(d, _)| d < distance).count();
        result[rank] = payload;
    }
    Ok(result)
}
/// Execute raw instructions and return the complete preserved-prefix packed ABI.
/// Lane count and arena size are inferred from the borrowed input slices.
pub fn execute(
    code: &[u8],
    descriptor: &[u32; 4],
    arena: &[u8],
    lanes: &[[u32; 12]],
    readback: [u8; 4],
) -> Result<Vec<u32>, Error> {
    let program = decode(code)?;
    if *descriptor != [0, 0x80000000, u32::MAX, 0x800003ff] {
        return Err(err("descriptor"));
    }
    if !(128..=4096).contains(&arena.len()) || !arena.len().is_multiple_of(64) {
        return Err(err("arena size"));
    }
    if !(32..=128).contains(&lanes.len()) || !lanes.len().is_multiple_of(32) {
        return Err(err("lane count"));
    }
    let wide = program.iter().any(|i| matches!(i, Inst::Query(true, _)));
    let mut output = descriptor.to_vec();
    output.extend(
        arena
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w)),
    );
    for lane in lanes {
        if !wide && lane[11] != 0 {
            return Err(err("unused narrow input"));
        }
        let mut registers = [None; 256];
        for (i, &v) in lane.iter().enumerate() {
            registers[2 + i] = Some(v);
        }
        let mut pending = [false; 256];
        let read = |r: usize,
                    registers: &[Option<u32>; 256],
                    pending: &[bool; 256]|
         -> Result<u32, Error> {
            if pending[r] {
                return Err(err("pending register read"));
            }
            registers[r].ok_or(err("uninitialized register"))
        };
        for &inst in &program {
            match inst {
                Inst::Move(dst, source) => {
                    if pending[dst] {
                        return Err(err("pending register overwrite"));
                    }
                    let value = match source {
                        Source::Bits(v) => v,
                        Source::Register(r) => read(r, &registers, &pending)?,
                    };
                    registers[dst] = Some(value);
                }
                Inst::Query(wide, dst) => {
                    let mut ray = [0; 12];
                    for (i, value) in ray.iter_mut().enumerate().take(if wide { 12 } else { 11 }) {
                        *value = read(2 + i, &registers, &pending)?;
                    }
                    let values = intersections(arena, &ray, wide)?;
                    for (i, v) in values.into_iter().enumerate() {
                        registers[dst + i] = Some(v);
                        pending[dst + i] = true;
                    }
                }
                Inst::Wait(true) => pending.fill(false),
                Inst::Wait(false) => {}
                Inst::End => {
                    if pending.iter().any(|&p| p) {
                        return Err(err("pending query at END"));
                    }
                }
            }
        }
        output.extend(lane);
        for r in readback {
            output.push(read(r as usize, &registers, &pending)?);
        }
    }
    Ok(output)
}
