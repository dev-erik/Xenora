// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent raw-byte parameter interpolation reference.
//! AMD RDNA2 §§10.4.2,12.11,12.12 (pp93–94,166,180,182).
//! This synthetic exact domain is not general floating-point interpolation.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub lane: Option<usize>,
    pub offset: Option<usize>,
    pub reason: &'static str,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "parameter reference lane {:?}, byte {:?}: {}",
            self.lane, self.offset, self.reason
        )
    }
}
impl std::error::Error for Error {}
fn err(offset: Option<usize>, reason: &'static str) -> Error {
    Error {
        lane: None,
        offset,
        reason,
    }
}
#[derive(Clone, Copy)]
enum Source {
    Register(usize),
    Bits(u32),
}
#[derive(Clone, Copy)]
enum Kind {
    Ll,
    Lv,
    Second,
}
#[derive(Clone, Copy)]
enum Op {
    Copy {
        dst: usize,
        src: Source,
    },
    Parameter {
        dst: usize,
        slot: usize,
        component: usize,
    },
    Arithmetic {
        kind: Kind,
        dst: usize,
        coordinate: usize,
        source: usize,
        component: usize,
        high: bool,
    },
    End,
}
fn take(code: &[u8], at: &mut usize) -> Result<u32, Error> {
    let w = code
        .get(*at..*at + 4)
        .ok_or_else(|| err(Some(*at), "truncated instruction or literal"))?;
    *at += 4;
    Ok(u32::from_le_bytes(w.try_into().unwrap()))
}
fn decode(code: &[u8], bank: usize, readback: [u8; 4]) -> Result<Vec<(usize, Op)>, Error> {
    if code.is_empty() || code.len() > 2048 || !code.len().is_multiple_of(4) {
        return Err(err(None, "invalid code length"));
    }
    let mut at = 0;
    let mut ops = Vec::new();
    let mut ended = false;
    let mut interpolation = false;
    let mut known = [false; 256];
    known[..4].fill(true);
    while at < code.len() {
        let offset = at;
        let fail = |s| err(Some(offset), s);
        if ended {
            return Err(fail("instruction after END"));
        }
        let a = take(code, &mut at)?;
        let op = if a == 0xbf810000 {
            Op::End
        } else if a >> 26 == 50 {
            let selector = a & 255;
            if (a >> 16) & 3 != 2 || (a >> 10) & 63 != 0 || selector > 2 {
                return Err(fail("noncanonical VINTRP MOV parameter"));
            }
            interpolation = true;
            Op::Parameter {
                dst: ((a >> 18) & 255) as usize,
                slot: [1, 2, 0][selector as usize],
                component: ((a >> 8) & 3) as usize,
            }
        } else if matches!(
            a & 0xffffff00,
            0xd6020000 | 0xd7420000 | 0xd7430000 | 0xd75a0000
        ) {
            let b = take(code, &mut at)?;
            let opcode = (a >> 16) & 1023;
            let attr = b & 511;
            let s1 = (b >> 9) & 511;
            let s2 = (b >> 18) & 511;
            if b >> 27 != 0 || attr & 63 != 0 {
                return Err(fail("interpolation modifiers or attribute outside subset"));
            }
            let dst = (a & 255) as usize;
            let component = ((attr >> 6) & 3) as usize;
            let high = attr & 256 != 0;
            interpolation = true;
            if opcode == 514 {
                if high || s1 > 2 || s2 != 128 {
                    return Err(fail("noncanonical VOP3 MOV parameter operands"));
                }
                Op::Parameter {
                    dst,
                    slot: [1, 2, 0][s1 as usize],
                    component,
                }
            } else {
                if s1 < 256 || (opcode == 834 && s2 != 128) || (opcode != 834 && s2 < 256) {
                    return Err(fail("arithmetic requires canonical VGPR operands"));
                }
                if (opcode == 834 && bank != 32) || (opcode == 835 && bank != 16) {
                    return Err(fail("interpolation bank profile mismatch"));
                }
                Op::Arithmetic {
                    kind: match opcode {
                        834 => Kind::Ll,
                        835 => Kind::Lv,
                        _ => Kind::Second,
                    },
                    dst,
                    coordinate: (s1 - 256) as usize,
                    source: if opcode == 834 {
                        0
                    } else {
                        (s2 - 256) as usize
                    },
                    component,
                    high,
                }
            }
        } else if a & 0xfe01fe00 == 0x7e000200 {
            let src = match a & 511 {
                n @ 128..=192 => Source::Bits(n - 128),
                n @ 193..=208 => Source::Bits(0u32.wrapping_sub(n - 192)),
                n @ 240..=248 => Source::Bits(
                    [
                        0x3f000000, 0xbf000000, 0x3f800000, 0xbf800000, 0x40000000, 0xc0000000,
                        0x40800000, 0xc0800000, 0x3e22f983,
                    ][(n - 240) as usize],
                ),
                255 => Source::Bits(take(code, &mut at)?),
                n @ 256..=511 => Source::Register((n - 256) as usize),
                _ => return Err(fail("MOV source outside raw immediate/vector subset")),
            };
            Op::Copy {
                dst: ((a >> 17) & 255) as usize,
                src,
            }
        } else {
            return Err(fail("instruction outside parameter interpolation subset"));
        };
        let dst = match op {
            Op::Copy { dst, src } => {
                if let Source::Register(r) = src
                    && !known[r]
                {
                    return Err(fail("uninitialized MOV source"));
                }
                Some(dst)
            }
            Op::Parameter { dst, .. } => Some(dst),
            Op::Arithmetic {
                kind,
                dst,
                coordinate,
                source,
                ..
            } => {
                if !known[coordinate] || (!matches!(kind, Kind::Ll) && !known[source]) {
                    return Err(fail("uninitialized arithmetic source"));
                }
                if matches!(kind, Kind::Second) && !known[dst] {
                    return Err(fail("P2 requires initialized preserved destination half"));
                }
                Some(dst)
            }
            Op::End => {
                if readback.iter().any(|&r| !known[r as usize]) {
                    return Err(fail("uninitialized readback register"));
                }
                ended = true;
                None
            }
        };
        if let Some(dst) = dst {
            if dst < 2 {
                return Err(fail("v0 and v1 are read-only"));
            }
            known[dst] = true;
        }
        ops.push((offset, op));
        if ops.len() > 256 {
            return Err(fail("more than 256 decoded instructions"));
        }
    }
    if !ended {
        return Err(err(Some(at), "missing END"));
    }
    if !interpolation {
        return Err(err(None, "at least one interpolation form required"));
    }
    Ok(ops)
}

// Recover integer n from a normal IEEE value n / 2^scale. Inspect the
// significand and exponent directly; fractional grid residues are rejected.
fn numerator(bits: u32, half: bool, scale: i32, bound: u32, positive: bool) -> Option<i32> {
    let (fraction, bias, exponent_mask, sign_bit) = if half {
        (10, 15, 31, 15)
    } else {
        (23, 127, 255, 31)
    };
    let exponent = (bits >> fraction) & exponent_mask;
    if exponent == 0 || exponent == exponent_mask {
        return None;
    }
    let negative = bits & (1 << sign_bit) != 0;
    if positive && negative {
        return None;
    }
    let mantissa = (1u64 << fraction) | u64::from(bits & ((1 << fraction) - 1));
    let shift = exponent as i32 - bias - fraction + scale;
    let magnitude = if shift >= 0 {
        if shift > 31 || mantissa > (u64::from(bound) >> shift) {
            return None;
        }
        mantissa << shift
    } else {
        let down = (-shift) as u32;
        if down >= 64 || mantissa & ((1u64 << down) - 1) != 0 {
            return None;
        }
        mantissa >> down
    };
    if magnitude == 0 || magnitude > u64::from(bound) {
        return None;
    }
    Some(if negative {
        -(magnitude as i32)
    } else {
        magnitude as i32
    })
}
// Every result is n/128, 1<=|n|<=1504. Its leading-bit index is <=10;
// therefore it fits the full binary16 significand, with unbiased exponent
// -7..3. This also proves normality and exactness in binary32. Products have
// |n|<=480 and P1 sums <=992; there is no rounding-dependent intermediate.
fn encode_result(n: i32, half: bool) -> u32 {
    let magnitude = n.unsigned_abs();
    let lead = 31 - magnitude.leading_zeros();
    let (fraction, bias, sign_bit) = if half { (10, 15, 15) } else { (23, 127, 31) };
    let exponent = (lead as i32 - 7 + bias) as u32;
    let significand = magnitude << (fraction - lead);
    (u32::from(n < 0) << sign_bit) | (exponent << fraction) | (significand & ((1 << fraction) - 1))
}
/// Parameter order P0/P10/P20; lane words I/J/seed/extra. Bank is 16 or 32.
/// Returns preserved twelve-word parameter prefix followed by four raw
/// readback registers per lane. Every consumed arithmetic operand is checked.
pub fn execute(
    code: &[u8],
    parameters: &[[u32; 4]; 3],
    lanes: &[[u32; 4]],
    bank: usize,
    readback: [u8; 4],
) -> Result<Vec<u32>, Error> {
    if !matches!(bank, 16 | 32) {
        return Err(err(None, "bank must be 16 or 32"));
    }
    if !(32..=512).contains(&lanes.len()) || !lanes.len().is_multiple_of(32) {
        return Err(err(None, "lane count must be 32..512 and divisible by 32"));
    }
    let ops = decode(code, bank, readback)?;
    let mut output = Vec::with_capacity(12 + 4 * lanes.len());
    output.extend_from_slice(parameters.as_flattened());
    for (lane, input) in lanes.iter().enumerate() {
        let mut registers = [0u32; 256];
        registers[..4].copy_from_slice(input);
        for &(offset, op) in &ops {
            let fail = |reason| Error {
                lane: Some(lane),
                offset: Some(offset),
                reason,
            };
            match op {
                Op::Copy { dst, src } => {
                    registers[dst] = match src {
                        Source::Register(r) => registers[r],
                        Source::Bits(v) => v,
                    }
                }
                Op::Parameter {
                    dst,
                    slot,
                    component,
                } => registers[dst] = parameters[slot][component],
                Op::Arithmetic {
                    kind,
                    dst,
                    coordinate,
                    source,
                    component,
                    high,
                } => {
                    // Capture all inputs before writing any aliased destination.
                    let coordinate_bits = registers[coordinate];
                    let source_bits = registers[source];
                    let old = registers[dst];
                    let selected = |word: u32| (word >> (16 * u32::from(high))) & 65535;
                    let m = numerator(coordinate_bits, false, 4, 15, true)
                        .ok_or_else(|| fail("coordinate outside positive m/16 domain"))?;
                    let slot = if matches!(kind, Kind::Second) { 2 } else { 1 };
                    let k = numerator(selected(parameters[slot][component]), true, 3, 32, false)
                        .ok_or_else(|| fail("selected parameter coefficient outside k/8 domain"))?;
                    let addend = match kind {
                        Kind::Second => numerator(source_bits, false, 7, 1024, false)
                            .ok_or_else(|| fail("P2 SRC2 outside N/128 domain"))?,
                        Kind::Ll | Kind::Lv => {
                            let bits = if matches!(kind, Kind::Ll) {
                                parameters[0][component]
                            } else {
                                source_bits
                            };
                            16 * numerator(selected(bits), true, 3, 32, false)
                                .ok_or_else(|| fail("selected P1 addend outside k/8 domain"))?
                        }
                    };
                    let n = k * m + addend;
                    if n == 0 {
                        return Err(fail("zero arithmetic result outside exact domain"));
                    }
                    registers[dst] = if matches!(kind, Kind::Second) {
                        (old & 0xffff0000) | encode_result(n, true)
                    } else {
                        encode_result(n, false)
                    };
                }
                Op::End => break,
            }
        }
        output.extend(readback.map(|r| registers[r as usize]));
    }
    Ok(output)
}
