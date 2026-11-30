// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent raw encodings and literal answers: AMD RDNA2 §§12.13,12.16,12.18.
#![allow(dead_code)]
#[path = "memory_batch.rs"]
mod foundation;
pub use foundation::{Case, END, LGKM, NegativeCase, VM, VS, input, mov, words_bytes};
pub const IMAGE_OPS: [u32; 18] = [
    0, 1, 2, 9, 14, 15, 16, 17, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28,
];
pub fn image(op: u32, data: u32, mask: u32, returning: bool) -> Vec<u32> {
    vec![
        0xf0000000
            | op << 18
            | mask << 8
            | u32::from(returning) << 13
            | if op == 14 { 0 } else { 1 << 12 },
        2 | data << 8,
    ]
}
fn observe(w: &mut Vec<u32>, data: u32, position: u32) {
    mov(w, 2, position);
    mov(w, 3, 0);
    w.extend(image(9, data, 1, false));
    w.push(VS);
}
fn base_matrix(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for op in IMAGE_OPS {
        for position in [0, 15] {
            for returning in [false, true] {
                if op < 15 && returning {
                    continue;
                }
                let mut w = vec![];
                mov(&mut w, 2, if op == 14 { 0 } else { position });
                mov(&mut w, 3, 0);
                mov(&mut w, 4, 5);
                mov(&mut w, 5, 9);
                let mask = if op == 16 { 3 } else { 1 };
                w.extend(image(op, 4, mask, returning));
                w.push(if op == 9 || op >= 15 && !returning {
                    VS
                } else {
                    VM
                });
                let result = op != 9 && (op < 15 || returning);
                if result {
                    for i in 0..1 {
                        observe(&mut w, 4 + i, 8 + i);
                    }
                }
                w.push(END);
                let mut input = input(lanes);
                for f in input.as_chunks_mut::<24>().0 {
                    f[position as usize] = 9;
                }
                let mut expected = input.clone();
                for f in expected.as_chunks_mut::<24>().0 {
                    let after = match op {
                        9 | 15 | 16 => 5,
                        17 => 14,
                        18 => 4,
                        20 | 21 => 5,
                        22 | 23 => 9,
                        24 => 1,
                        25 => 13,
                        26 => 12,
                        27 => 0,
                        28 => 5,
                        _ => 9,
                    };
                    if op == 9 || op >= 15 {
                        f[position as usize] = after;
                    }
                    if result {
                        if op == 14 {
                            f[8] = 16;
                        } else {
                            f[8] = 9;
                        }
                    }
                }
                out.push(Case {
                    label: format!("image op={op} coordinate={position} return={returning}"),
                    code: words_bytes(&w),
                    input,
                    expected,
                });
            }
        }
    }
    out
}

fn base_negatives() -> Vec<NegativeCase> {
    let mut out = vec![];
    for op in IMAGE_OPS {
        for wait in [
            None,
            Some(LGKM),
            Some(if op == 9 || op >= 15 { VM } else { VS }),
        ] {
            let mut w = vec![];
            mov(&mut w, 3, 0);
            mov(&mut w, 4, 5);
            mov(&mut w, 5, 9);
            w.extend(image(op, 4, if op == 16 { 3 } else { 1 }, false));
            if let Some(wait) = wait {
                w.push(wait);
            }
            w.push(END);
            out.push(NegativeCase {
                label: format!("image wrong wait op={op} wait={wait:?}"),
                code: words_bytes(&w),
                input: input(1),
            });
        }
    }
    out
}

pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut out = base_matrix(lanes);
    out.extend(float_matrix(lanes));
    out.extend(rounding_cases(lanes));
    // Each result is a literal, independent of the reference atomic evaluator.
    let rows = [
        (15, 0xffffffff, 0x80000000, 0, 0x80000000),
        (16, 9, 0x80000000, 8, 9),
        (16, 9, 0xffffffff, 9, 0xffffffff),
        (17, 0xffffffff, 1, 0, 0),
        (17, 0x80000000, 0x80000000, 0, 0),
        (18, 0, 1, 0, 0xffffffff),
        (18, 0x80000000, 0xffffffff, 0, 0x80000001),
        (20, 0x80000000, 0x7fffffff, 0, 0x80000000),
        (20, 0x7fffffff, 0xffffffff, 0, 0xffffffff),
        (21, 0xffffffff, 0x80000000, 0, 0x80000000),
        (21, 1, 0xffffffff, 0, 1),
        (22, 0x80000000, 0x7fffffff, 0, 0x7fffffff),
        (22, 0x7fffffff, 0xffffffff, 0, 0x7fffffff),
        (23, 0xffffffff, 0x80000000, 0, 0xffffffff),
        (23, 1, 0xffffffff, 0, 0xffffffff),
        (24, 0xa5a5ffff, 0x00ff00ff, 0, 0x00a500ff),
        (25, 0xa500ff00, 0x5a005a00, 0, 0xff00ff00),
        (26, 0xa5a5ffff, 0x00ff00ff, 0, 0xa55aff00),
        (27, 3, 5, 0, 4),
        (27, 5, 5, 0, 0),
        (27, 0xffffffff, 0xffffffff, 0, 0),
        (28, 0, 5, 0, 5),
        (28, 3, 5, 0, 2),
        (28, 5, 5, 0, 4),
        (28, 0xffffffff, 5, 0, 5),
    ];
    for (op, old, source, compare, after) in rows {
        for returning in [false, true] {
            let mut w = vec![];
            mov(&mut w, 4, source);
            mov(&mut w, 5, compare);
            w.extend(image(op, 4, if op == 16 { 3 } else { 1 }, returning));
            mov(&mut w, 5, 0xdeadbeef);
            if !returning {
                mov(&mut w, 4, 0);
            }
            mov(&mut w, 2, 15);
            w.push(if returning { VM } else { VS });
            if returning {
                observe(&mut w, 4, 8);
            }
            w.push(END);
            let mut input = input(lanes);
            for f in input.as_chunks_mut::<24>().0 {
                f[0] = old;
            }
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[0] = after;
                if returning {
                    f[8] = old;
                }
            }
            out.push(Case{label:format!("image literal op={op} old={old:x} source={source:x} compare={compare:x} return={returning}"),code:words_bytes(&w),input,expected});
        }
    }
    out
}
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut out = float_interactions(lanes);
    for mask in [1] {
        for first in [4, 252] {
            let mut w = image(14, first, mask, false);
            w.push(VM);
            for i in 0..1 {
                observe(&mut w, first + i, 8 + i);
            }
            w.push(END);
            let input = input(lanes);
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[8] = 16;
            }
            out.push(Case {
                label: format!("image info mask={mask} dst={first}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    for op in [0, 1, 2] {
        for dst in [3, 255] {
            let mut w = vec![];
            mov(&mut w, 3, 0);
            mov(&mut w, 2, 15);
            w.extend(image(op, dst, 1, false));
            mov(&mut w, 2, 0);
            w.push(VM);
            foundation::copy(&mut w, 4, dst);
            observe(&mut w, 4, 8);
            w.push(END);
            let input = input(lanes);
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[8] = f[15];
            }
            out.push(Case {
                label: format!("image coordinate capture op={op} dst={dst}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    for data in [3, 255] {
        let mut w = vec![];
        mov(&mut w, 3, 0);
        if data != 3 {
            mov(&mut w, data, 0xdeadbeef);
        }
        w.extend(image(9, data, 1, false));
        mov(&mut w, data, 1);
        mov(&mut w, 2, 15);
        w.extend([VS, END]);
        let input = input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[0] = if data == 3 { 0 } else { 0xdeadbeef };
        }
        out.push(Case {
            label: format!("image store source/address/mip capture data={data}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    out
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut out = base_negatives();
    out.extend(float_structural_negatives());
    out.extend(float_register_negatives());
    let mut add = |label: String, w: Vec<u32>| {
        out.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: input(1),
        })
    };
    for op in IMAGE_OPS {
        let info = op == 14;
        let atomic = op >= 15;
        let mask = if op == 16 { 3 } else { 1 };
        let mut prefix = vec![];
        mov(&mut prefix, 3, 0);
        mov(&mut prefix, 4, 5);
        mov(&mut prefix, 5, 9);
        for returning in [false, true] {
            if !atomic && returning {
                continue;
            }
            let raw = image(op, 4, mask, returning);
            let wait = if op == 9 || atomic && !returning {
                VS
            } else {
                VM
            };
            for (field, bit) in (0..26)
                .filter(|b| !matches!(b,8..=11|13|18..=24))
                .map(|b| (0, b))
                .chain((21..32).map(|b| (1, b)))
            {
                let mut w = prefix.clone();
                let mut bad = raw.clone();
                bad[field] ^= 1 << bit;
                w.extend(bad);
                w.extend([wait, END]);
                add(
                    format!("image flags op={op} return={returning} field={field} bit={bit}"),
                    w,
                );
            }
            for resource in [4, 8, 96, 100, 104, 124] {
                let mut w = prefix.clone();
                let mut bad = raw.clone();
                bad[1] |= (resource / 4) << 16;
                w.extend(bad);
                w.extend([wait, END]);
                add(
                    format!("image resource op={op} resource={resource} return={returning}"),
                    w,
                );
            }
            for mask2 in [0, 2, 3, 7, 15] {
                if mask2 == mask {
                    continue;
                }
                let mut w = prefix.clone();
                w.extend(image(op, 4, mask2, returning));
                w.extend([wait, END]);
                add(
                    format!("image dmask op={op} mask={mask2} return={returning}"),
                    w,
                );
            }
            for coordinate in if info {
                vec![1, 15, 16, u32::MAX]
            } else {
                vec![16, 17, u32::MAX]
            } {
                let mut w = prefix.clone();
                mov(&mut w, 2, coordinate);
                w.extend(&raw);
                w.extend([wait, END]);
                add(
                    format!("image coordinate op={op} coordinate={coordinate} return={returning}"),
                    w,
                );
            }
            if matches!(op, 1 | 9) {
                for mip in [1, 16, u32::MAX] {
                    let mut w = prefix.clone();
                    mov(&mut w, 3, mip);
                    w.extend(&raw);
                    w.extend([wait, END]);
                    add(format!("image mip op={op} mip={mip} return={returning}"), w);
                }
            }
            if wait == VM {
                for i in 0..1 {
                    for read_result in [false, true] {
                        let mut w = prefix.clone();
                        w.extend(&raw);
                        if read_result {
                            foundation::copy(&mut w, 32, 4 + i);
                        } else {
                            mov(&mut w, 4 + i, 0);
                        }
                        w.extend([wait, END]);
                        add(
                            format!(
                                "image pending op={op} word={i} read={read_result} return={returning}"
                            ),
                            w,
                        );
                    }
                }
            }
            let mut w = prefix.clone();
            w.extend(&raw);
            w.extend(image(0, 16, 1, false));
            w.extend([wait, VM, END]);
            add(format!("image second issue op={op} return={returning}"), w);
        }
        if atomic || op == 9 {
            for missing in 0..if op == 16 { 2 } else { 1 } {
                let mut w = vec![];
                mov(&mut w, 3, 0);
                if missing != 0 {
                    mov(&mut w, 4, 5);
                }
                if missing != 1 {
                    mov(&mut w, 5, 9);
                }
                w.extend(image(op, 4, mask, false));
                w.extend([VS, END]);
                add(format!("image missing source op={op} word={missing}"), w);
            }
        }
        if op == 16 {
            let mut w = prefix.clone();
            w.extend(image(op, 255, mask, false));
            w.extend([VM, VS, END]);
            add(format!("image register overflow op={op}"), w);
        }
    }
    for other in [
        vec![0xd8340000, 0x00000402],
        vec![0xe0701000, 0x80000402],
        vec![0xdc708000, 0x007d0400],
        vec![0xf4000100, 0xfa000000],
    ] {
        let mut w = vec![];
        mov(&mut w, 4, 1);
        w.extend(image(0, 4, 1, false));
        w.push(VM);
        w.extend(other);
        w.extend([VM, VS, LGKM, END]);
        add("image mixed memory family".into(), w);
    }
    let mut w = image(0, 3, 1, false);
    w.push(VM);
    w.extend(image(1, 4, 1, false));
    w.extend([VM, END]);
    add(
        "image mip loaded from memory is not statically known".into(),
        w,
    );
    out
}

pub const FLOAT_DS: [u32; 14] = [17, 18, 19, 21, 49, 50, 51, 81, 82, 83, 85, 113, 114, 115];
pub const FLOAT_ATOMICS: [u32; 6] = [62, 63, 64, 94, 95, 96];
fn float_raw(family: u32, op: u32, data: u32, dst: Option<u32>, position: u32) -> Vec<u32> {
    match family {
        3 => vec![
            0xd8000000 | op << 18 | position,
            2 | data << 8
                | if matches!(op, 17 | 49 | 81 | 113) {
                    12 << 16
                } else {
                    0
                }
                | dst.unwrap_or(0) << 24,
        ],
        2 => vec![
            0xe0001000 | op << 18 | position | u32::from(dst.is_some()) << 14,
            0x80000002 | data << 8,
        ],
        _ => vec![
            0xdc000000
                | if family == 0 { 0 } else { 2 << 14 }
                | op << 18
                | position
                | u32::from(dst.is_some()) << 16,
            0x007d0000 | data << 8 | dst.unwrap_or(0) << 24,
        ],
    }
}
fn float_wait(w: &mut Vec<u32>, family: u32, returning: bool) {
    if family == 3 {
        w.push(LGKM);
    } else {
        w.push(if returning { VM } else { VS });
        if family == 0 {
            w.push(LGKM);
        }
    }
}
fn float_store(w: &mut Vec<u32>, family: u32, wide: bool, data: u32, position: u32) {
    w.extend(match family {
        3 => vec![
            0xd8000000 | if wide { 77 << 18 } else { 13 << 18 } | position,
            2 | data << 8,
        ],
        2 => vec![
            0xe0001000 | if wide { 29 << 18 } else { 28 << 18 } | position,
            0x80000002 | data << 8,
        ],
        _ => foundation::memory(
            if family == 0 { 0 } else { 2 },
            if wide { 29 } else { 28 },
            data,
            position as i16,
        ),
    });
    float_wait(w, family, false);
}
fn fp_mov(w: &mut Vec<u32>, reg: u32, bits: u64, wide: bool) {
    mov(w, reg, bits as u32);
    if wide {
        mov(w, reg + 1, (bits >> 32) as u32);
    }
}
fn fp_rows(wide: bool) -> [(u64, u64, u64, u64, u64); 10] {
    if wide {
        [
            (
                0x4008000000000000,
                0x4014000000000000,
                0x4008000000000000,
                0x4014000000000000,
                0,
            ),
            (
                0xc008000000000000,
                0xc014000000000000,
                0xc014000000000000,
                0xc008000000000000,
                0,
            ),
            (
                0x4008000000000000,
                0xc014000000000000,
                0xc014000000000000,
                0x4008000000000000,
                0,
            ),
            (
                0xc008000000000000,
                0x4014000000000000,
                0xc008000000000000,
                0x4014000000000000,
                0,
            ),
            (
                0x3ff0000000000000,
                0x3ff0000000000001,
                0x3ff0000000000000,
                0x3ff0000000000001,
                0,
            ),
            (
                0x0010000000000000,
                0x0010000000000001,
                0x0010000000000000,
                0x0010000000000001,
                0,
            ),
            (
                0x7fefffffffffffff,
                0x0010000000000000,
                0x0010000000000000,
                0x7fefffffffffffff,
                0,
            ),
            (
                0xffefffffffffffff,
                0x8010000000000000,
                0xffefffffffffffff,
                0x8010000000000000,
                0,
            ),
            (
                0x3ff0000000000000,
                0x3ff0000000000000,
                0x3ff0000000000000,
                0x3ff0000000000000,
                0,
            ),
            (
                0xbff0000000000001,
                0xbff0000000000000,
                0xbff0000000000001,
                0xbff0000000000000,
                0,
            ),
        ]
    } else {
        [
            (0x40400000, 0x40a00000, 0x40400000, 0x40a00000, 0x41000000),
            (0xc0400000, 0xc0a00000, 0xc0a00000, 0xc0400000, 0xc1000000),
            (0x40400000, 0xc0a00000, 0xc0a00000, 0x40400000, 0xc0000000),
            (0xc0400000, 0x40a00000, 0xc0400000, 0x40a00000, 0x40000000),
            (0x3f800000, 0x3f800001, 0x3f800000, 0x3f800001, 0x40000000),
            (0x00800000, 0x00800001, 0x00800000, 0x00800001, 0x01000000),
            (0x7f7fffff, 0x00800000, 0x00800000, 0x7f7fffff, 0x7f7fffff),
            (0xff7fffff, 0x80800000, 0xff7fffff, 0x80800000, 0xff7fffff),
            (0x3f800000, 0x3f800000, 0x3f800000, 0x3f800000, 0x40000000),
            (0xbf800001, 0xbf800000, 0xbf800001, 0xbf800000, 0xc0000000),
        ]
    }
}
fn float_matrix(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for family in 0..4 {
        for op in if family == 3 {
            FLOAT_DS.to_vec()
        } else {
            FLOAT_ATOMICS.to_vec()
        } {
            let wide = if family == 3 {
                op >= 64 && op != 85
            } else {
                op >= 94
            };
            let cmp = if family == 3 {
                matches!(op, 17 | 49 | 81 | 113)
            } else {
                matches!(op, 62 | 94)
            };
            let min = if family == 3 {
                matches!(op, 18 | 50 | 82 | 114)
            } else {
                matches!(op, 63 | 95)
            };
            let add = family == 3 && matches!(op, 21 | 85);
            let dsret = matches!(op,49..=51|85|113..=115);
            for returning in [false, true] {
                if family == 3 && returning != dsret {
                    continue;
                }
                for (case, (old, source, minimum, maximum, sum)) in
                    fp_rows(wide).into_iter().enumerate()
                {
                    for position in [0, if wide { 56 } else { 60 }] {
                        let mut w = vec![];
                        let comparison = if case % 2 == 0 { old } else { source };
                        fp_mov(
                            &mut w,
                            4,
                            if family == 3 && cmp {
                                comparison
                            } else {
                                source
                            },
                            wide,
                        );
                        if cmp {
                            fp_mov(
                                &mut w,
                                if family == 3 {
                                    12
                                } else if wide {
                                    6
                                } else {
                                    5
                                },
                                if family == 3 { source } else { comparison },
                                wide,
                            );
                        }
                        let dst = returning.then_some(if family == 2 { 4 } else { 16 });
                        w.extend(float_raw(family, op, 4, dst, position));
                        float_wait(&mut w, family, returning);
                        if returning {
                            float_store(&mut w, family, wide, dst.unwrap(), 32);
                        }
                        w.push(END);
                        let after = if cmp {
                            if comparison == old { source } else { old }
                        } else if add {
                            sum
                        } else if min {
                            minimum
                        } else {
                            maximum
                        };
                        let mut input = input(lanes);
                        for f in input.as_chunks_mut::<24>().0 {
                            f[position as usize / 4] = old as u32;
                            if wide {
                                f[position as usize / 4 + 1] = (old >> 32) as u32;
                            }
                        }
                        let mut expected = input.clone();
                        for f in expected.as_chunks_mut::<24>().0 {
                            f[position as usize / 4] = after as u32;
                            if wide {
                                f[position as usize / 4 + 1] = (after >> 32) as u32;
                            }
                            if returning {
                                f[8] = old as u32;
                                if wide {
                                    f[9] = (old >> 32) as u32;
                                }
                            }
                        }
                        out.push(Case{label:format!("float family={family} op={op} case={case} position={position} return={returning}"),code:words_bytes(&w),input,expected});
                    }
                }
            }
        }
    }
    out
}
pub fn input_negative_cases() -> Vec<NegativeCase> {
    let mut out = float_result_negatives();
    for family in 0..4 {
        for op in if family == 3 {
            FLOAT_DS.to_vec()
        } else {
            FLOAT_ATOMICS.to_vec()
        } {
            let wide = if family == 3 {
                op >= 64 && op != 85
            } else {
                op >= 94
            };
            let cmp = if family == 3 {
                matches!(op, 17 | 49 | 81 | 113)
            } else {
                matches!(op, 62 | 94)
            };
            let returning = family != 3 || matches!(op,49..=51|85|113..=115);
            let normal = if wide { 0x3ff0000000000000 } else { 0x3f800000 };
            let bad = if wide {
                vec![
                    0,
                    0x8000000000000000,
                    1,
                    0x800fffffffffffff,
                    0x7ff0000000000000,
                    0xfff0000000000000,
                    0x7ff8000000001234,
                    0x7ff0000000000001,
                ]
            } else {
                vec![
                    0, 0x80000000, 1, 0x807fffff, 0x7f800000, 0xff800000, 0x7fc01234, 0x7f800001,
                ]
            };
            for (index, bad) in bad.into_iter().enumerate() {
                for operand in 0..if cmp { 3 } else { 2 } {
                    let old = if operand == 0 { bad } else { normal };
                    let source = if operand == 1 { bad } else { normal };
                    let compare = if operand == 2 { bad } else { normal };
                    let mut w = vec![];
                    fp_mov(
                        &mut w,
                        4,
                        if family == 3 && cmp { compare } else { source },
                        wide,
                    );
                    if cmp {
                        fp_mov(
                            &mut w,
                            if family == 3 {
                                12
                            } else if wide {
                                6
                            } else {
                                5
                            },
                            if family == 3 { source } else { compare },
                            wide,
                        );
                    }
                    w.extend(float_raw(
                        family,
                        op,
                        4,
                        returning.then_some(if family == 2 { 4 } else { 16 }),
                        0,
                    ));
                    float_wait(&mut w, family, returning);
                    w.push(END);
                    let mut input = input(1);
                    input[0] = old as u32;
                    if wide {
                        input[1] = (old >> 32) as u32;
                    }
                    out.push(NegativeCase{label:format!("float exceptional family={family} op={op} bad={index} operand={operand}"),code:words_bytes(&w),input});
                }
            }
        }
    }
    out
}

fn float_interactions(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for family in 0..4 {
        for op in if family == 3 {
            FLOAT_DS.to_vec()
        } else {
            FLOAT_ATOMICS.to_vec()
        } {
            let wide = if family == 3 {
                op >= 64 && op != 85
            } else {
                op >= 94
            };
            let cmp = if family == 3 {
                matches!(op, 17 | 49 | 81 | 113)
            } else {
                matches!(op, 62 | 94)
            };
            let returning = family != 3 || matches!(op,49..=51|85|113..=115);
            let min = if family == 3 {
                matches!(op, 18 | 50 | 82 | 114)
            } else {
                matches!(op, 63 | 95)
            };
            let add = family == 3 && matches!(op, 21 | 85);
            let (old, source, _, _, sum) = fp_rows(wide)[0];
            let after = if add {
                sum
            } else if min {
                old
            } else {
                source
            };
            for overlap in [false, true] {
                let mut w = vec![];
                fp_mov(&mut w, 20, old, wide);
                float_store(&mut w, family, wide, 20, 0);
                fp_mov(
                    &mut w,
                    4,
                    if family == 3 && cmp { old } else { source },
                    wide,
                );
                if cmp {
                    fp_mov(
                        &mut w,
                        if family == 3 {
                            12
                        } else if wide {
                            6
                        } else {
                            5
                        },
                        if family == 3 { source } else { old },
                        wide,
                    );
                }
                let dst = if family == 2 {
                    4
                } else if overlap {
                    if family == 3 && cmp { 12 } else { 5 }
                } else {
                    if wide { 254 } else { 255 }
                };
                w.extend(float_raw(family, op, 4, returning.then_some(dst), 0));
                if !returning {
                    fp_mov(&mut w, 4, 0, wide);
                    if cmp {
                        fp_mov(&mut w, 12, 0, wide);
                    }
                }
                float_wait(&mut w, family, returning);
                if returning {
                    float_store(&mut w, family, wide, dst, 32);
                }
                // Read the new memory through the admitted full-width transfer path.
                w.extend(match family {
                    3 => vec![
                        0xd8000000 | if wide { 118 << 18 } else { 54 << 18 },
                        2 | 20 << 24,
                    ],
                    2 => vec![
                        0xe0001000 | if wide { 13 << 18 } else { 12 << 18 },
                        0x80000002 | 20 << 8,
                    ],
                    _ => foundation::memory(
                        if family == 0 { 0 } else { 2 },
                        if wide { 13 } else { 12 },
                        20,
                        0,
                    ),
                });
                float_wait(&mut w, family, true);
                float_store(&mut w, family, wide, 20, 40);
                w.push(END);
                let input = input(lanes);
                let mut expected = input.clone();
                for f in expected.as_chunks_mut::<24>().0 {
                    for (pos, value) in [(0, after), (10, after)] {
                        f[pos] = value as u32;
                        if wide {
                            f[pos + 1] = (value >> 32) as u32;
                        }
                    }
                    if returning {
                        f[8] = old as u32;
                        if wide {
                            f[9] = (old >> 32) as u32;
                        }
                    }
                }
                out.push(Case {
                    label: format!(
                        "float initialized pipeline family={family} op={op} overlap={overlap}"
                    ),
                    code: words_bytes(&w),
                    input,
                    expected,
                });
            }
        }
    }
    out
}
fn float_result_negatives() -> Vec<NegativeCase> {
    let mut out = vec![];
    for op in [21, 85] {
        for (old, source, label) in [
            (0x3f800000, 0xbf800000, "zero"),
            (0xbf800000, 0x3f800000, "reversed zero"),
            (0x00800001, 0x80800000, "subnormal"),
            (0x80800001, 0x00800000, "negative subnormal"),
            (0x7f7fffff, 0x7f7fffff, "overflow"),
            (0xff7fffff, 0xff7fffff, "negative overflow"),
        ] {
            let mut w = vec![];
            mov(&mut w, 4, source);
            w.extend(float_raw(3, op, 4, (op == 85).then_some(16), 0));
            w.extend([LGKM, END]);
            let mut input = input(1);
            input[0] = old;
            out.push(NegativeCase {
                label: format!("DS ADD invalid result op={op} {label}"),
                code: words_bytes(&w),
                input,
            });
        }
    }
    // Runtime validation must follow raw stores and fail on a later operation,
    // even when the incoming memory itself was entirely valid for the first one.
    for family in 0..4 {
        let op = if family == 3 { 18 } else { 63 };
        let mut w = vec![];
        mov(&mut w, 4, 0x3f800000);
        w.extend(float_raw(family, op, 4, None, 0));
        float_wait(&mut w, family, false);
        mov(&mut w, 4, 0);
        float_store(&mut w, family, false, 4, 0);
        mov(&mut w, 4, 0x3f800000);
        w.extend(float_raw(family, op, 4, None, 0));
        float_wait(&mut w, family, false);
        w.push(END);
        let mut input = input(1);
        input[0] = 0x40000000;
        out.push(NegativeCase {
            label: format!("float preflight follows zero store family={family}"),
            code: words_bytes(&w),
            input,
        });
    }
    out
}
fn float_structural_negatives() -> Vec<NegativeCase> {
    let mut out = vec![];
    for family in 0..4 {
        for op in if family == 3 {
            FLOAT_DS.to_vec()
        } else {
            FLOAT_ATOMICS.to_vec()
        } {
            let wide = if family == 3 {
                op >= 64 && op != 85
            } else {
                op >= 94
            };
            let count = if wide { 2 } else { 1 };
            let cmp = if family == 3 {
                matches!(op, 17 | 49 | 81 | 113)
            } else {
                matches!(op, 62 | 94)
            };
            let dsret = matches!(op,49..=51|85|113..=115);
            let normal = if wide { 0x3ff0000000000000 } else { 0x3f800000 };
            let mut input = input(1);
            input[0] = normal as u32;
            if wide {
                input[1] = (normal >> 32) as u32;
            }
            let mut add = |label: String, w: Vec<u32>| {
                out.push(NegativeCase {
                    label,
                    code: words_bytes(&w),
                    input: input.clone(),
                })
            };
            for returning in [false, true] {
                if family == 3 && returning != dsret {
                    continue;
                }
                let mut prefix = vec![];
                fp_mov(&mut prefix, 4, normal, wide);
                if cmp {
                    fp_mov(
                        &mut prefix,
                        if family == 3 {
                            12
                        } else if wide {
                            6
                        } else {
                            5
                        },
                        normal,
                        wide,
                    );
                }
                let dst = if family == 2 { 4 } else { 16 };
                let raw = float_raw(family, op, 4, returning.then_some(dst), 0);
                for wrong in [
                    None,
                    Some(if family == 3 { VM } else { LGKM }),
                    Some(if returning { VS } else { VM }),
                ] {
                    let mut w = prefix.clone();
                    w.extend(&raw);
                    if let Some(wait) = wrong {
                        w.push(wait);
                    }
                    w.push(END);
                    add(
                        format!(
                            "float wait family={family} op={op} return={returning} wrong={wrong:?}"
                        ),
                        w,
                    );
                }
                for position in [1, 64, if wide { 60 } else { 63 }] {
                    let mut w = prefix.clone();
                    w.extend(float_raw(family, op, 4, returning.then_some(dst), position));
                    float_wait(&mut w, family, returning);
                    w.push(END);
                    add(
                        format!(
                            "float span family={family} op={op} return={returning} position={position}"
                        ),
                        w,
                    );
                }
                if returning {
                    for high in [false, true] {
                        let highdst = if high { 256 - count } else { dst };
                        let mut raw = float_raw(family, op, 4, Some(highdst), 0);
                        if family == 2 && high {
                            raw[1] = (raw[1] & !0xff00) | (highdst << 8);
                            let mut w = prefix.clone();
                            fp_mov(&mut w, highdst, normal, wide);
                            if cmp {
                                continue;
                            }
                            for i in 0..count {
                                let mut bad = w.clone();
                                bad.extend(&raw);
                                mov(&mut bad, highdst + i, 0);
                                float_wait(&mut bad, family, true);
                                bad.push(END);
                                add(
                                    format!("float high pending family={family} op={op} word={i}"),
                                    bad,
                                );
                            }
                            continue;
                        }
                        for i in 0..count {
                            for read_result in [false, true] {
                                let mut w = prefix.clone();
                                w.extend(&raw);
                                if read_result {
                                    foundation::copy(&mut w, 32, highdst + i);
                                } else {
                                    mov(&mut w, highdst + i, 0);
                                }
                                float_wait(&mut w, family, true);
                                w.push(END);
                                add(
                                    format!(
                                        "float pending family={family} op={op} high={high} word={i} read={read_result}"
                                    ),
                                    w,
                                );
                            }
                        }
                    }
                }
                for bit in if family == 3 {
                    vec![16, 17]
                } else if family == 2 {
                    vec![13, 15, 16, 17]
                } else {
                    vec![12, 13, 17, 25]
                } {
                    let mut w = prefix.clone();
                    let mut bad = raw.clone();
                    bad[0] ^= 1 << bit;
                    w.extend(bad);
                    float_wait(&mut w, family, returning);
                    w.push(END);
                    add(
                        format!("float flags family={family} op={op} bit={bit} return={returning}"),
                        w,
                    );
                }
                let mut w = prefix.clone();
                w.extend(&raw);
                w.extend(&raw);
                float_wait(&mut w, family, returning);
                w.push(END);
                add(
                    format!("float second issue family={family} op={op} return={returning}"),
                    w,
                );
            }
            // The bounded floating pipeline excludes non-floating atomics and DS_NOP.
            let mut w = vec![];
            fp_mov(&mut w, 4, normal, wide);
            if cmp {
                fp_mov(
                    &mut w,
                    if family == 3 {
                        12
                    } else if wide {
                        6
                    } else {
                        5
                    },
                    normal,
                    wide,
                );
            }
            w.extend(float_raw(family, op, 4, dsret.then_some(16), 0));
            float_wait(&mut w, family, dsret);
            w.extend(if family == 3 {
                vec![0xd8500000, 0]
            } else if family == 2 {
                vec![0xe0c81000, 0x80000402]
            } else {
                vec![
                    0xdcc80000 | if family == 1 { 0x8000 } else { 0 },
                    0x007d0400,
                ]
            });
            w.extend([VM, VS, LGKM, END]);
            add(
                format!("float unsupported pipeline family={family} op={op}"),
                w,
            );
        }
    }
    out
}

fn rounding_cases(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for op in [21, 85] {
        for (old, source, after) in [
            (0x3f800000, 0x337fffff, 0x3f800000),
            (0x3f800000, 0x33800000, 0x3f800000),
            (0x3f800000, 0x33800001, 0x3f800001),
            (0x3f800001, 0x33800000, 0x3f800002),
            (0xbf800000, 0xb3800000, 0xbf800000),
            (0xbf800001, 0xb3800000, 0xbf800002),
            (0x3f800001, 0x3f800001, 0x40000001),
            (0x00800001, 0x00800001, 0x01000001),
        ] {
            let mut w = vec![];
            mov(&mut w, 4, source);
            w.extend(float_raw(3, op, 4, (op == 85).then_some(255), 60));
            w.push(LGKM);
            if op == 85 {
                float_store(&mut w, 3, false, 255, 32);
            }
            w.push(END);
            let mut input = input(lanes);
            for f in input.as_chunks_mut::<24>().0 {
                f[15] = old;
            }
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[15] = after;
                if op == 85 {
                    f[8] = old;
                }
            }
            out.push(Case {
                label: format!("DS ADD RNE op={op} old={old:x} source={source:x}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    out
}
fn float_register_negatives() -> Vec<NegativeCase> {
    let mut out = vec![];
    for family in 0..4 {
        for op in if family == 3 {
            FLOAT_DS.to_vec()
        } else {
            FLOAT_ATOMICS.to_vec()
        } {
            let wide = if family == 3 {
                op >= 64 && op != 85
            } else {
                op >= 94
            };
            let count = if wide { 2 } else { 1 };
            let cmp = if family == 3 {
                matches!(op, 17 | 49 | 81 | 113)
            } else {
                matches!(op, 62 | 94)
            };
            let returning = family != 3 || matches!(op,49..=51|85|113..=115);
            let normal = if wide { 0x3ff0000000000000 } else { 0x3f800000 };
            let mut input = input(1);
            input[0] = normal as u32;
            if wide {
                input[1] = (normal >> 32) as u32;
            }
            let mut add = |label: String, w: Vec<u32>| {
                out.push(NegativeCase {
                    label,
                    code: words_bytes(&w),
                    input: input.clone(),
                })
            };
            let sources: Vec<u32> = (4..4 + count)
                .chain(if cmp {
                    if family == 3 {
                        12..12 + count
                    } else {
                        4 + count..4 + 2 * count
                    }
                } else {
                    0..0
                })
                .collect();
            for missing in &sources {
                let mut w = vec![];
                for r in &sources {
                    if r != missing {
                        mov(
                            &mut w,
                            *r,
                            if wide && r % 2 == 1 {
                                (normal >> 32) as u32
                            } else {
                                normal as u32
                            },
                        );
                    }
                }
                w.extend(float_raw(
                    family,
                    op,
                    4,
                    returning.then_some(if family == 2 { 4 } else { 16 }),
                    0,
                ));
                float_wait(&mut w, family, returning);
                w.push(END);
                add(
                    format!("float missing source family={family} op={op} r={missing}"),
                    w,
                );
            }
            for invalid in [0, 1, 2] {
                let mut w = vec![];
                fp_mov(&mut w, 4, normal, wide);
                if cmp {
                    fp_mov(
                        &mut w,
                        if family == 3 { 12 } else { 4 + count },
                        normal,
                        wide,
                    );
                }
                w.extend(float_raw(
                    family,
                    op,
                    invalid,
                    returning.then_some(if family == 2 { invalid } else { 16 }),
                    0,
                ));
                float_wait(&mut w, family, returning);
                w.push(END);
                add(
                    format!("float reserved source family={family} op={op} r={invalid}"),
                    w,
                );
            }
            if wide || cmp && family != 3 {
                let span = count * if cmp && family != 3 { 2 } else { 1 };
                let mut w = vec![];
                w.extend(float_raw(
                    family,
                    op,
                    257 - span,
                    returning.then_some(if family == 2 { 257 - span } else { 16 }),
                    0,
                ));
                float_wait(&mut w, family, returning);
                w.push(END);
                add(
                    format!("float source span overflow family={family} op={op}"),
                    w,
                );
            }
            if wide && returning && family != 2 {
                let mut w = vec![];
                fp_mov(&mut w, 4, normal, wide);
                if cmp {
                    fp_mov(&mut w, if family == 3 { 12 } else { 6 }, normal, wide);
                }
                w.extend(float_raw(family, op, 4, Some(255), 0));
                float_wait(&mut w, family, true);
                w.push(END);
                add(
                    format!("float result span overflow family={family} op={op}"),
                    w,
                );
            }
            if family == 3 && wide && cmp {
                let mut raw = float_raw(family, op, 4, returning.then_some(16), 0);
                raw[1] = (raw[1] & !0xff0000) | (255 << 16);
                raw.extend([LGKM, END]);
                add(format!("float DS replacement span overflow op={op}"), raw);
            }
        }
    }
    out
}
