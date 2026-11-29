// SPDX-License-Identifier: GPL-3.0-or-later
//! Input admission for the finite-normal floating-memory subset. This never
//! supplies GPU output: it rejects unsupported numerical inputs before dispatch.
use crate::{LaunchError, VectorSource};
#[derive(Debug)]
pub(crate) enum Step {
    /// Readonly R32_FLOAT texture admission; output cells are unrestricted.
    SampleInputs,
    Move {
        dst: usize,
        src: VectorSource,
    },
    Transfer {
        word: usize,
        register: usize,
        words: usize,
        store: bool,
    },
    Float {
        word: usize,
        source: usize,
        compare: Option<usize>,
        dst: Option<usize>,
        wide: bool,
        operation: Operation,
    },
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum Operation {
    CompareStore,
    Min,
    Max,
    Add,
}
const NUMERICAL: LaunchError =
    LaunchError("floating memory requires finite normal nonzero operands and results");
fn value(words: &[u32], at: usize, wide: bool) -> u64 {
    u64::from(words[at])
        | if wide {
            u64::from(words[at + 1]) << 32
        } else {
            0
        }
}
fn put(words: &mut [u32], at: usize, bits: u64, wide: bool) {
    words[at] = bits as u32;
    if wide {
        words[at + 1] = (bits >> 32) as u32;
    }
}
fn normal(bits: u64, wide: bool) -> Result<f64, LaunchError> {
    let number = if wide {
        f64::from_bits(bits)
    } else {
        f64::from(f32::from_bits(bits as u32))
    };
    let valid = if wide {
        number.is_normal()
    } else {
        f32::from_bits(bits as u32).is_normal()
    };
    if valid { Ok(number) } else { Err(NUMERICAL) }
}
pub(crate) fn validate(
    steps: &[Step],
    input: &[u32],
    frame_words: usize,
) -> Result<(), LaunchError> {
    if steps.is_empty() {
        return Ok(());
    }
    for frame in input.chunks_exact(frame_words) {
        let mut memory = frame.to_vec();
        let mut registers = [0u32; 256];
        for step in steps {
            match *step {
                Step::SampleInputs => {
                    if memory[..16]
                        .iter()
                        .any(|&bits| !(0x0080_0000..0x7f80_0000).contains(&bits))
                    {
                        return Err(LaunchError(
                            "sampling requires positive normal R32_FLOAT texels",
                        ));
                    }
                }
                Step::Move { dst, src } => {
                    registers[dst] = match src {
                        VectorSource::Immediate(v) => v,
                        VectorSource::Register(r) => registers[usize::from(r)],
                        VectorSource::Scalar(_) => {
                            return Err(LaunchError(
                                "scalar source outside floating memory preflight",
                            ));
                        }
                    }
                }
                Step::Transfer {
                    word,
                    register,
                    words,
                    store,
                } => {
                    if store {
                        memory[word..word + words]
                            .copy_from_slice(&registers[register..register + words]);
                    } else {
                        registers[register..register + words]
                            .copy_from_slice(&memory[word..word + words]);
                    }
                }
                Step::Float {
                    word,
                    source,
                    compare,
                    dst,
                    wide,
                    operation,
                } => {
                    let old = value(&memory, word, wide);
                    let src = value(&registers, source, wide);
                    let a = normal(old, wide)?;
                    let b = normal(src, wide)?;
                    let result = match operation {
                        Operation::CompareStore => {
                            let c = normal(
                                value(
                                    &registers,
                                    compare.expect("compiler supplies comparison register"),
                                    wide,
                                ),
                                wide,
                            )?;
                            if a == c { src } else { old }
                        }
                        Operation::Min => {
                            if b < a {
                                src
                            } else {
                                old
                            }
                        }
                        Operation::Max => {
                            if b > a {
                                src
                            } else {
                                old
                            }
                        }
                        Operation::Add => {
                            let sum = (a as f32) + (b as f32);
                            if !sum.is_normal() {
                                return Err(NUMERICAL);
                            }
                            u64::from(sum.to_bits())
                        }
                    };
                    put(&mut memory, word, result, wide);
                    if let Some(dst) = dst {
                        put(&mut registers, dst, old, wide);
                    }
                }
            }
        }
    }
    Ok(())
}
