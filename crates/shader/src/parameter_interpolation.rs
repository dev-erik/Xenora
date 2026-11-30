// SPDX-License-Identifier: GPL-3.0-or-later
//! Synthetic immutable parameter-LDS execution, not rasterizer setup emulation.
//! AMD RDNA2 §§10.4.2,12.11–12.12: raw parameter loads, explicit SRC2,
//! selected packed halves, and P2 destination-half preservation.
use std::fmt::{self, Write};
use xenora_decoder::{Architecture, HalfInterpolationOp, Instruction, VectorSource};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Synthetic admission profiles: P1LV is restricted to Banks16 conservatively;
/// this is not a claim that AMD forbids that instruction with 32 banks.
pub enum ParameterBankMode {
    Banks16,
    Banks32,
}
#[derive(Clone, Copy, Debug)]
pub struct ParameterInterpolationConfig {
    pub bank_mode: ParameterBankMode,
    pub lane_count: usize,
    pub readback: [u8; 4],
}
#[derive(Clone, Debug)]
pub struct ParameterLds {
    pub p0: [u32; 4],
    pub p10: [u32; 4],
    pub p20: [u32; 4],
}
#[derive(Clone, Copy, Debug)]
pub struct InterpolationLane {
    pub i_bits: u32,
    pub j_bits: u32,
    pub seed_bits: u32,
    pub extra_bits: u32,
}
#[derive(Debug, PartialEq, Eq)]
pub struct ParameterInterpolationError {
    pub lane: Option<usize>,
    pub offset: Option<usize>,
    pub reason: &'static str,
}
impl fmt::Display for ParameterInterpolationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "parameter interpolation: {} (lane {:?}, offset {:?})",
            self.reason, self.lane, self.offset
        )
    }
}
impl std::error::Error for ParameterInterpolationError {}
fn error(reason: &'static str) -> ParameterInterpolationError {
    ParameterInterpolationError {
        lane: None,
        offset: None,
        reason,
    }
}
#[derive(Debug)]
pub struct CompiledParameterInterpolation {
    msl: String,
    config: ParameterInterpolationConfig,
    program: Vec<(usize, Instruction)>,
}
impl CompiledParameterInterpolation {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    pub const fn lane_count(&self) -> usize {
        self.config.lane_count
    }
    pub const fn bank_mode(&self) -> ParameterBankMode {
        self.config.bank_mode
    }
    pub const fn readback(&self) -> [u8; 4] {
        self.config.readback
    }
    /// Validate every consumed value with integer arithmetic; computed state is not uploaded.
    pub fn validate_input(
        &self,
        params: &ParameterLds,
        lanes: &[InterpolationLane],
    ) -> Result<(), ParameterInterpolationError> {
        if lanes.len() != self.config.lane_count {
            return Err(error("lane count differs from compiled full-wave geometry"));
        }
        for (lane, input) in lanes.iter().enumerate() {
            let mut regs = [0u32; 256];
            regs[..4].copy_from_slice(&[
                input.i_bits,
                input.j_bits,
                input.seed_bits,
                input.extra_bits,
            ]);
            for &(offset, instruction) in &self.program {
                let fail = |reason| ParameterInterpolationError {
                    lane: Some(lane),
                    offset: Some(offset),
                    reason,
                };
                match instruction {
                    Instruction::MoveB32 { dst, src } => {
                        regs[usize::from(dst)] = match src {
                            VectorSource::Immediate(v) => v,
                            VectorSource::Register(r) => regs[usize::from(r)],
                            VectorSource::Scalar(_) => unreachable!(),
                        };
                    }
                    Instruction::ParameterLoad {
                        dst,
                        selector,
                        component,
                        ..
                    } => {
                        regs[usize::from(dst)] = parameter(params, selector, component);
                    }
                    Instruction::InterpolateHalf {
                        op,
                        dst,
                        coordinate,
                        source,
                        component,
                        high,
                        ..
                    } => {
                        let m = scaled(regs[usize::from(coordinate)], 23, 127, 4, 15, true)
                            .ok_or_else(|| fail("coordinate must be m/16, 1<=m<=15"))?;
                        let half = |word: u32| (word >> (u32::from(high) * 16)) & 65535;
                        let coeff = |word| {
                            scaled(half(word), 10, 15, 3, 32, false).ok_or_else(|| {
                                fail("selected half must be nonzero k/8, abs(k)<=32")
                            })
                        };
                        let k = coeff(if op == HalfInterpolationOp::Second {
                            params.p20[usize::from(component)]
                        } else {
                            params.p10[usize::from(component)]
                        })?;
                        let addend = match op {
                            HalfInterpolationOp::FirstLds => {
                                16 * coeff(params.p0[usize::from(component)])?
                            }
                            HalfInterpolationOp::FirstVgpr => {
                                16 * coeff(regs[usize::from(source.expect("verified source"))])?
                            }
                            HalfInterpolationOp::Second => scaled(
                                regs[usize::from(source.expect("verified source"))],
                                23,
                                127,
                                7,
                                1024,
                                false,
                            )
                            .ok_or_else(|| fail("P2 SRC2 must be nonzero N/128, abs(N)<=1024"))?,
                        };
                        let numerator = k * m + addend;
                        if numerator == 0 {
                            return Err(fail("zero interpolation result outside exact domain"));
                        }
                        let old = regs[usize::from(dst)];
                        regs[usize::from(dst)] = if op == HalfInterpolationOp::Second {
                            (old & 0xffff0000) | encode_scaled(numerator, 10, 15)
                        } else {
                            encode_scaled(numerator, 23, 127)
                        };
                    }
                    Instruction::EndProgram => {}
                    _ => unreachable!("verified program"),
                }
            }
        }
        Ok(())
    }
    pub fn pack_input(
        &self,
        params: &ParameterLds,
        lanes: &[InterpolationLane],
    ) -> Result<Vec<u32>, ParameterInterpolationError> {
        self.validate_input(params, lanes)?;
        let mut words = Vec::with_capacity(12 + 4 * lanes.len());
        words.extend(params.p0);
        words.extend(params.p10);
        words.extend(params.p20);
        for lane in lanes {
            words.extend([lane.i_bits, lane.j_bits, lane.seed_bits, lane.extra_bits]);
        }
        Ok(words)
    }
    pub fn read_output(
        &self,
        params: &ParameterLds,
        words: &[u32],
    ) -> Result<Vec<[u32; 4]>, ParameterInterpolationError> {
        if words.len() != 12 + 4 * self.config.lane_count {
            return Err(error("invalid output length"));
        }
        if words[..4] != params.p0 || words[4..8] != params.p10 || words[8..12] != params.p20 {
            return Err(error("parameter prefix was not preserved"));
        }
        Ok(words[12..].as_chunks::<4>().0.to_vec())
    }
}
fn parameter(p: &ParameterLds, selector: u8, component: u8) -> u32 {
    match selector {
        0 => p.p10[usize::from(component)],
        1 => p.p20[usize::from(component)],
        2 => p.p0[usize::from(component)],
        _ => unreachable!(),
    }
}
/// Decode bits*2^scale to an integer, rejecting every rounded, zero or exceptional value.
fn scaled(
    bits: u32,
    fraction: u32,
    bias: i32,
    scale: i32,
    bound: i32,
    positive: bool,
) -> Option<i32> {
    let exponent_bits = if fraction == 10 { 5 } else { 8 };
    let exponent_mask = (1u32 << exponent_bits) - 1;
    let exponent = (bits >> fraction) & exponent_mask;
    let negative = bits >> (fraction + exponent_bits) != 0;
    if exponent == 0 || exponent == exponent_mask || (positive && negative) {
        return None;
    }
    let significand = u64::from((bits & ((1 << fraction) - 1)) | (1 << fraction));
    let shift = exponent as i32 - bias - fraction as i32 + scale;
    let magnitude = if shift >= 0 {
        if shift > 31 {
            return None;
        }
        significand << shift
    } else {
        let right = (-shift) as u32;
        if right >= 64 || significand & ((1u64 << right) - 1) != 0 {
            return None;
        }
        significand >> right
    };
    if magnitude == 0 || magnitude > bound as u64 {
        return None;
    }
    Some(if negative {
        -(magnitude as i32)
    } else {
        magnitude as i32
    })
}
/// Numerator/128 is proven nonzero with abs<=1504, hence exact even in binary16.
fn encode_scaled(numerator: i32, fraction: u32, bias: i32) -> u32 {
    let magnitude = numerator.unsigned_abs();
    let top = 31 - magnitude.leading_zeros();
    let sign = if numerator < 0 {
        1u32 << (fraction + if fraction == 10 { 5 } else { 8 })
    } else {
        0
    };
    sign | (((top as i32 - 7 + bias) as u32) << fraction)
        | ((magnitude - (1 << top)) << (fraction - top))
}
/// Compile actual decoded pixel-parameter instructions under the synthetic parameter ABI.
pub fn compile_parameter_interpolation(
    architecture: Architecture,
    bytes: &[u8],
    config: ParameterInterpolationConfig,
) -> Result<CompiledParameterInterpolation, ParameterInterpolationError> {
    if !(32..=512).contains(&config.lane_count) || !config.lane_count.is_multiple_of(32) {
        return Err(error("requires 32..512 lanes in full Wave32 multiples"));
    }
    if bytes.len() > 2048 {
        return Err(error("program exceeds 2048 bytes"));
    }
    let decoded =
        xenora_decoder::decode(architecture, bytes).map_err(|e| ParameterInterpolationError {
            lane: None,
            offset: Some(e.offset),
            reason: "central decoder rejected interpolation program",
        })?;
    if decoded.len() > 256 {
        return Err(error("program exceeds 256 instructions"));
    }
    let mut ready = [false; 256];
    ready[..4].fill(true);
    let mut used = ready;
    let mut ended = false;
    let mut count = 0;
    let mut body = String::new();
    let mut program = vec![];
    for line in decoded {
        let fail = |reason| ParameterInterpolationError {
            lane: None,
            offset: Some(line.offset),
            reason,
        };
        if ended {
            return Err(fail("instruction after END"));
        }
        let read = |r: u8| {
            if ready[usize::from(r)] {
                Ok(())
            } else {
                Err(fail("uninitialized source register"))
            }
        };
        let destination = match line.instruction {
            Instruction::MoveB32 { dst, src } => {
                let word = u32::from_le_bytes(
                    bytes[line.offset..line.offset + 4]
                        .try_into()
                        .expect("decoded word"),
                );
                if word & 0xfe01fe00 != 0x7e000200 {
                    return Err(fail("requires plain V_MOV_B32"));
                }
                let expr = match src {
                    VectorSource::Immediate(value) => format!("{value}u"),
                    VectorSource::Register(r) => {
                        read(r)?;
                        used[usize::from(r)] = true;
                        format!("v{r}")
                    }
                    VectorSource::Scalar(_) => return Err(fail("scalar MOV sources unsupported")),
                };
                let _ = writeln!(body, "v{dst}={expr};");
                Some(dst)
            }
            Instruction::ParameterLoad {
                dst,
                selector,
                attribute,
                component,
                ..
            } => {
                if attribute != 0 {
                    return Err(fail("only attr0 is bound"));
                }
                let base = match selector {
                    0 => 4,
                    1 => 8,
                    2 => 0,
                    _ => unreachable!(),
                };
                let _ = writeln!(body, "v{dst}=input[{}];", base + usize::from(component));
                count += 1;
                Some(dst)
            }
            Instruction::InterpolateHalf {
                op,
                dst,
                coordinate,
                source,
                attribute,
                component,
                high,
            } => {
                if attribute != 0 {
                    return Err(fail("only attr0 is bound"));
                }
                if (op == HalfInterpolationOp::FirstLds
                    && config.bank_mode != ParameterBankMode::Banks32)
                    || (op == HalfInterpolationOp::FirstVgpr
                        && config.bank_mode != ParameterBankMode::Banks16)
                {
                    return Err(fail("interpolation stage incompatible with bank profile"));
                }
                read(coordinate)?;
                used[usize::from(coordinate)] = true;
                if let Some(src) = source {
                    read(src)?;
                    used[usize::from(src)] = true;
                }
                if op == HalfInterpolationOp::Second {
                    read(dst)?;
                }
                let shift = if high { 16 } else { 0 };
                let component = usize::from(component);
                let coefficient = if op == HalfInterpolationOp::Second {
                    8 + component
                } else {
                    4 + component
                };
                let addend = match op {
                    HalfInterpolationOp::FirstLds => format!(
                        "float(as_type<half>(ushort((input[{component}]>>{shift})&65535u)))"
                    ),
                    HalfInterpolationOp::FirstVgpr => format!(
                        "float(as_type<half>(ushort((v{}>>{shift})&65535u)))",
                        source.expect("decoded SRC2")
                    ),
                    HalfInterpolationOp::Second => {
                        format!("as_type<float>(v{})", source.expect("decoded SRC2"))
                    }
                };
                // Capture all inputs before writing aliased destinations; no hardware scheduling claim.
                let _ = writeln!(
                    body,
                    "{{ float c=float(as_type<half>(ushort((input[{coefficient}]>>{shift})&65535u))); float x=as_type<float>(v{coordinate}); float a={addend}; float result=c*x+a;"
                );
                if op == HalfInterpolationOp::Second {
                    let _ = writeln!(
                        body,
                        "uint old=v{dst}; v{dst}=(old&0xffff0000u)|uint(as_type<ushort>(half(result))); }}"
                    );
                } else {
                    let _ = writeln!(body, "v{dst}=as_type<uint>(result); }}");
                }
                count += 1;
                Some(dst)
            }
            Instruction::EndProgram => {
                ended = true;
                None
            }
            _ => return Err(fail("instruction outside parameter interpolation subset")),
        };
        if let Some(dst) = destination {
            if dst < 2 {
                return Err(fail("v0/v1 are read-only coordinates"));
            }
            ready[usize::from(dst)] = true;
            used[usize::from(dst)] = true;
        }
        program.push((line.offset, line.instruction));
    }
    if !ended || count == 0 {
        return Err(error("requires interpolation and final END"));
    }
    for r in config.readback {
        if !ready[usize::from(r)] {
            return Err(error("uninitialized readback register"));
        }
    }
    let mut msl = String::from(
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void xenora_parameter_interpolation(device const uint* input [[buffer(0)]],device uint* output [[buffer(1)]],uint gid [[thread_position_in_grid]]) {\n",
    );
    let _ = writeln!(
        msl,
        "if(gid>={}u) return;\nif(gid<12u) output[gid]=input[gid];\nuint base=12u+4u*gid;",
        config.lane_count
    );
    for r in 0..4 {
        let _ = writeln!(msl, "uint v{r}=input[base+{r}u];");
    }
    for (r, is_used) in used.iter().enumerate().skip(4) {
        if *is_used {
            let _ = writeln!(msl, "uint v{r};");
        }
    }
    msl.push_str(&body);
    for (i, r) in config.readback.iter().enumerate() {
        let _ = writeln!(msl, "output[base+{i}u]=v{r};");
    }
    msl.push_str("}\n");
    Ok(CompiledParameterInterpolation {
        msl,
        config,
        program,
    })
}
