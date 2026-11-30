// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent remaining-sixteen fixtures. AMD RDNA2 §§12.13,12.16 establishes
//! ADDTID byte addressing and image replacement-before-comparison ordering.
//! LLVM llvmorg-20.1.8 SMInstructions.td / SIInsertWaitcnts.cpp establishes
//! destinationless SMEM LGKM events and excludes MUBUF invalidations from VMEM events.
//! Controls assume immutable code/scalar inputs and privately owned allocations.
#![allow(dead_code)]
#[path = "memory_batch.rs"]
mod foundation;
pub use foundation::{Case, END, LGKM, NegativeCase, VM, VS, copy, mov, words_bytes};
pub const IMAGE_OPS: [u32; 3] = [29, 30, 31];
pub const LOCAL_OPS: [u32; 2] = [176, 177];
pub const LOCAL_FRAME_WORDS: usize = 264;
// Distinct encoding identities; two PIPEFLUSH spellings remain separate forms.
pub const CONTROL_FORMS: [(&str, u32); 11] = [
    ("MUBUF", 113),
    ("MUBUF", 114),
    ("SMEM", 31),
    ("SMEM", 32),
    ("SOPP", 19),
    ("SOPP", 32),
    ("SOPK", 25),
    ("SOPK", 26),
    ("SOPP", 35),
    ("VOP1", 27),
    ("VOP3", 411),
];
pub const EXP: u32 = 0xbcfd0000;
pub const LGKM_DIRECT: u32 = 0xbd7d0000;
pub const DEPCTR: u32 = 0xbfa30000;
pub fn control(index: usize) -> Vec<u32> {
    match index {
        0 => vec![0xe1c40000, 0],
        1 => vec![0xe1c80000, 0],
        2 => vec![0xf47c0000, 0],
        3 => vec![0xf4800000, 0],
        4 => vec![0xbf930000],
        5 => vec![0xbfa00001],
        6 => vec![EXP],
        7 => vec![LGKM_DIRECT],
        8 => vec![DEPCTR],
        9 => vec![0x7e003600],
        10 => vec![0xd59b0000, 0x02010080],
        _ => unreachable!(),
    }
}
pub fn image(op: u32, data: u32, returning: bool) -> Vec<u32> {
    vec![
        0xf0001000 | op << 18 | if op == 29 { 3 << 8 } else { 1 << 8 } | u32::from(returning) << 13,
        2 | data << 8,
    ]
}
pub fn addtid(op: u32, data: u32, offset: u16) -> Vec<u32> {
    vec![
        0xd8000000 | op << 18 | u32::from(offset),
        if op == 176 { data << 8 } else { data << 24 },
    ]
}
pub fn input(lanes: usize) -> Vec<u32> {
    foundation::input(lanes)
}
pub fn local_input(lanes: usize) -> Vec<u32> {
    (0..lanes * 264)
        .map(|i| 0xdead0000u32.wrapping_add((i as u32).wrapping_mul(0x010307)))
        .collect()
}
fn complete_control(w: &mut Vec<u32>, index: usize) {
    w.extend(control(index));
    if matches!(index, 2 | 3) {
        w.push(LGKM);
    }
}
fn transfer(op: u32, data: u32, offset: i16) -> Vec<u32> {
    foundation::memory(2, op, data, offset)
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for op in IMAGE_OPS {
        for returning in [false, true] {
            for coordinate in [0, 15] {
                // Each tuple is a literal (old,replacement,comparison,after) known answer.
                let rows: Vec<(f32, f32, f32, f32)> = match op {
                    29 => vec![
                        (2., -3., 2., -3.),
                        (2., -3., -3., 2.),
                        (-2., 3., -2., 3.),
                        (-2., 3., 2., -2.),
                    ],
                    30 => vec![
                        (2., -3., 1., -3.),
                        (-2., 3., 1., -2.),
                        (-2., -3., 1., -3.),
                        (2., 2., 1., 2.),
                    ],
                    31 => vec![
                        (2., -3., 1., 2.),
                        (-2., 3., 1., 3.),
                        (-2., -3., 1., -2.),
                        (2., 2., 1., 2.),
                    ],
                    _ => unreachable!(),
                };
                for (old, src, cmp, after) in rows {
                    let mut w = vec![];
                    mov(&mut w, 2, coordinate);
                    mov(&mut w, 3, 0);
                    mov(&mut w, 254, src.to_bits());
                    mov(&mut w, 255, cmp.to_bits());
                    w.extend(image(op, 254, returning));
                    w.push(if returning { VM } else { VS });
                    if returning {
                        mov(&mut w, 2, 8);
                        w.extend(image(9, 254, false));
                        w.push(VS);
                    }
                    w.push(END);
                    let mut input = input(lanes);
                    for f in input.as_chunks_mut::<24>().0 {
                        f[coordinate as usize] = old.to_bits();
                    }
                    let mut expected = input.clone();
                    for f in expected.as_chunks_mut::<24>().0 {
                        f[coordinate as usize] = after.to_bits();
                        if returning {
                            f[8] = old.to_bits();
                        }
                    }
                    out.push(Case{label:format!("float image {op} return={returning} at={coordinate} old={old} src={src} cmp={cmp}"),code:words_bytes(&w),input,expected});
                }
            }
        }
    }
    for (index, form) in CONTROL_FORMS.iter().enumerate() {
        for bits in [0x80000001, 0x7fc01234] {
            let mut w = vec![];
            mov(&mut w, 3, bits);
            complete_control(&mut w, index);
            w.extend(transfer(28, 3, 0));
            w.extend([VS, END]);
            let input = input(lanes);
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[0] = bits;
            }
            out.push(Case {
                label: format!("control {:?} retains register bits={bits:x}", form),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    for mode in 1..=3 {
        let mut w = transfer(12, 255, 0);
        w.extend([VM, 0xbfa00000 | mode, END]);
        let input = input(lanes);
        out.push(Case {
            label: format!("prefetch mode={mode} immutable code"),
            code: words_bytes(&w),
            expected: input.clone(),
            input,
        });
    }
    out
}
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for index in 0..11 {
        let mut w = transfer(12, 255, 0);
        w.push(VM);
        complete_control(&mut w, index);
        w.extend(transfer(28, 255, 4));
        w.push(VS);
        complete_control(&mut w, index);
        w.push(END);
        let input = input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[1] = f[0];
        }
        out.push(Case {
            label: format!("control {index} between complete transfers"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    // No invented completion event for buffer invalidations: termination immediately follows.
    for index in [0, 1, 4, 5, 6, 7, 8, 9, 10] {
        let mut w = transfer(12, 255, 0);
        w.push(VM);
        w.extend(control(index));
        w.push(END);
        let input = input(lanes);
        out.push(Case {
            label: format!("control {index} has no memory event"),
            code: words_bytes(&w),
            expected: input.clone(),
            input,
        });
    }
    // Non-memory controls cannot clear a pending transfer, but may appear before its real wait.
    for index in 4..11 {
        let mut w = transfer(12, 255, 0);
        w.extend(control(index));
        w.push(VM);
        w.extend(transfer(28, 255, 4));
        w.extend([VS, END]);
        let input = input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[1] = f[0];
        }
        out.push(Case {
            label: format!("control {index} leaves VM pending"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    for index in [2, 3] {
        for wait in [LGKM, LGKM_DIRECT] {
            let mut w = control(index);
            mov(&mut w, 255, 0xabcdef01);
            w.push(wait);
            w.extend(transfer(28, 255, 4));
            w.extend([VS, END]);
            let input = input(lanes);
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[1] = 0xabcdef01;
            }
            out.push(Case {
                label: format!("SMEM {index} destinationless event wait={wait:x}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    // Scalar loads read immutable input even after a private GLOBAL store changed its copy.
    for index in 0..4 {
        let mut w = vec![];
        mov(&mut w, 3, 0x12345678);
        w.extend(transfer(28, 3, 0));
        w.push(VS);
        complete_control(&mut w, index);
        w.extend([0xf4000100, 0xfa000000, LGKM_DIRECT, 0x7e080204]);
        w.extend(transfer(28, 4, 4));
        w.extend([VS, END]);
        let mut input = input(lanes);
        for f in input.as_chunks_mut::<24>().0 {
            f[0] = 0x76543210;
        }
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[0] = 0x12345678;
            f[1] = 0x76543210;
        }
        out.push(Case {
            label: format!("cache {index} immutable scalar allocation"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    for op in IMAGE_OPS {
        for returning in [false, true] {
            let mut w = vec![];
            mov(&mut w, 3, 0);
            mov(&mut w, 254, (-3f32).to_bits());
            mov(&mut w, 255, 2f32.to_bits());
            w.extend(image(op, 254, returning));
            mov(&mut w, 255, 99f32.to_bits());
            if !returning {
                mov(&mut w, 254, 99f32.to_bits());
            }
            w.push(if returning { VM } else { VS });
            if returning {
                mov(&mut w, 2, 8);
                w.extend(image(9, 254, false));
                w.push(VS);
            }
            w.push(END);
            let mut input = input(lanes);
            for f in input.as_chunks_mut::<24>().0 {
                f[0] = 2f32.to_bits();
            }
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[0] = if op == 31 {
                    2f32.to_bits()
                } else {
                    (-3f32).to_bits()
                };
                if returning {
                    f[8] = 2f32.to_bits();
                }
            }
            out.push(Case {
                label: format!("image float {op} captured sources return={returning}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    out
}
pub fn local_matrix(lanes: usize, wave_lanes: usize) -> Vec<Case> {
    assert!(matches!(wave_lanes, 32 | 64));
    let mut out = vec![];
    for op in LOCAL_OPS {
        for offset in [0, 4, 256, (1024 - 4 * wave_lanes) as u16] {
            for data in [2, 3, 255] {
                let mut w = vec![];
                if op == 176 {
                    mov(&mut w, data, 0x81234567);
                }
                w.extend(addtid(op, data, offset));
                w.push(LGKM);
                if op == 177 {
                    w.extend(addtid(176, data, 0));
                    w.push(LGKM);
                }
                w.push(END);
                let input = local_input(lanes);
                let mut expected = input.clone();
                for (lane, f) in expected.as_chunks_mut::<264>().0.iter_mut().enumerate() {
                    let tid = lane % wave_lanes;
                    let p = usize::from(offset) / 4 + tid;
                    if op == 176 {
                        f[p] = 0x81234567;
                    } else {
                        f[tid] = f[p];
                    }
                }
                out.push(Case {
                    label: format!("addtid {op} offset={offset} data={data} wave={wave_lanes}"),
                    code: words_bytes(&w),
                    input,
                    expected,
                });
            }
        }
    }
    out
}
pub fn local_interaction_cases(lanes: usize, wave_lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for offset in [0, 256, (1024 - 4 * wave_lanes) as u16] {
        let mut w = vec![];
        mov(&mut w, 255, 0x7fc0beef);
        w.extend(addtid(176, 255, offset));
        mov(&mut w, 255, 0);
        w.push(LGKM);
        w.extend(addtid(177, 255, offset));
        mov(&mut w, 200, 0x55555555);
        w.push(LGKM);
        copy(&mut w, 254, 255);
        w.extend(addtid(176, 254, 0));
        w.extend([LGKM, END]);
        let input = local_input(lanes);
        let mut expected = input.clone();
        for (lane, f) in expected.as_chunks_mut::<264>().0.iter_mut().enumerate() {
            let tid = lane % wave_lanes;
            f[tid] = 0x7fc0beef;
            f[usize::from(offset) / 4 + tid] = 0x7fc0beef;
        }
        out.push(Case {
            label: format!("addtid capture/reload offset={offset} wave={wave_lanes}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    // ADDTID has no address VGPR; v2 is ordinary data, initially zero.
    for load in [false, true] {
        let mut w = vec![];
        if load {
            w.extend(addtid(177, 2, 256));
            w.push(LGKM);
            copy(&mut w, 255, 2);
        }
        w.extend(addtid(176, if load { 255 } else { 2 }, 0));
        w.extend([LGKM, END]);
        let input = local_input(lanes);
        let mut expected = input.clone();
        for (lane, f) in expected.as_chunks_mut::<264>().0.iter_mut().enumerate() {
            let tid = lane % wave_lanes;
            f[tid] = if load { f[64 + tid] } else { 0 };
        }
        out.push(Case {
            label: format!("ADDTID v2 initial/load/copy load={load} wave={wave_lanes}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    out
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut out = vec![];
    let mut add = |label: String, w: Vec<u32>| {
        out.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: input(1),
        })
    };
    for index in 0..11 {
        let mut w = vec![];
        complete_control(&mut w, index);
        w.push(END);
        add(
            format!("control {index} lacks a memory binding instruction"),
            w,
        );
    }
    for index in 0..4 {
        for (prefix, wait) in [
            (transfer(12, 3, 0), VM),
            (
                {
                    let mut w = vec![];
                    mov(&mut w, 3, 1);
                    w.extend(transfer(28, 3, 0));
                    w
                },
                VS,
            ),
            (vec![0xf4000100, 0xfa000000], LGKM),
        ] {
            let mut w = prefix;
            w.extend(control(index));
            w.extend([wait, LGKM, END]);
            add(
                format!("cache {index} requires all prior events complete"),
                w,
            );
        }
    }
    for index in [2, 3] {
        for wait in [VM, VS, DEPCTR, EXP] {
            let mut w = control(index);
            w.extend([wait, END]);
            add(format!("SMEM {index} wrong wait={wait:x}"), w);
        }
        let mut w = control(index);
        w.extend(control(0));
        w.extend([LGKM, END]);
        add(format!("SMEM {index} event blocks next invalidation"), w);
        let mut w = control(index);
        w.extend(transfer(12, 3, 0));
        w.extend([VM, LGKM, END]);
        add(format!("SMEM {index} event blocks next load"), w);
    }
    for index in [4, 5, 6, 7, 8, 9, 10] {
        for store in [false, true] {
            let mut w = vec![];
            mov(&mut w, 3, 1);
            w.extend(transfer(if store { 28 } else { 12 }, 3, 0));
            w.extend(control(index));
            w.push(END);
            add(
                format!("control {index} does not finish VM/VS store={store}"),
                w,
            );
        }
    }
    for index in 0..11 {
        let raw = control(index);
        for field in 0..raw.len() {
            let mask = if field == 1 {
                u32::MAX
            } else {
                match index {
                    0..=3 => 0x3ffff,
                    4 | 5 | 8 => 0xffff,
                    6 | 7 => 0x007fffff,
                    9 => 0x01fe01ff,
                    10 => 0xffff,
                    _ => 0,
                }
            };
            for bit in 0..32 {
                if mask & (1 << bit) == 0 {
                    continue;
                }
                let mut bad = raw.clone();
                bad[field] ^= 1 << bit;
                if index == 5 && (1..=3).contains(&(bad[0] & 0xffff)) {
                    continue;
                }
                bad.extend([LGKM, END]);
                add(
                    format!("control {index} malformed field={field} bit={bit}"),
                    bad,
                );
            }
        }
        let mut w = raw.clone();
        w.insert(0, 0xbf820000);
        w.extend([LGKM, END]);
        add(format!("control {index} branch rejected"), w);
    }
    for mode in [0, 4, 0xffff] {
        add(
            format!("invalid prefetch {mode}"),
            vec![0xbfa00000 | mode, END],
        );
    }
    for op in IMAGE_OPS {
        for returning in [false, true] {
            let mut w = vec![];
            mov(&mut w, 254, 2f32.to_bits());
            mov(&mut w, 255, 3f32.to_bits());
            w.extend(image(op, 254, returning));
            w.extend([if returning { VS } else { VM }, END]);
            add(format!("float {op} wrong completion return={returning}"), w);
        }
    }
    for op in IMAGE_OPS {
        for bits in [
            0, 0x80000000, 1, 0x007fffff, 0x7f800000, 0xff800000, 0x7fc00001,
        ] {
            for operand in 0..if op == 29 { 2 } else { 1 } {
                let mut w = vec![];
                mov(&mut w, 254, 2f32.to_bits());
                mov(&mut w, 255, 3f32.to_bits());
                mov(&mut w, 254 + operand, bits);
                w.extend(image(op, 254, false));
                w.extend([VS, END]);
                add(format!("float {op} bad source {operand} bits={bits:x}"), w);
            }
        }
    }
    // Sample/gather composition is deliberately outside the controls contract.
    for index in 0..11 {
        let mut w = vec![];
        mov(&mut w, 10, 0.5f32.to_bits());
        mov(&mut w, 11, 0.5f32.to_bits());
        complete_control(&mut w, index);
        w.extend([0xf1000108, 10 | 100 << 8 | 4 << 21, VM]);
        complete_control(&mut w, index);
        mov(&mut w, 241, 0);
        for i in 0..4 {
            mov(&mut w, 240, i);
            w.extend([0xf0241100, 240 | (100 + i) << 8 | 2 << 16, VS]);
        }
        w.push(END);
        let input: Vec<u32> = (0..1)
            .flat_map(|lane| {
                (0..24).map(move |i| {
                    if i < 16 {
                        (i as f32 + 1.0 + lane as f32).to_bits()
                    } else {
                        0xabcdef00 | i
                    }
                })
            })
            .collect();
        out.push(NegativeCase {
            label: format!("control {index} cannot compose with gather"),
            code: words_bytes(&w),
            input,
        });
    }
    out
}
pub fn local_negative_cases(wave_lanes: usize) -> Vec<NegativeCase> {
    let mut out = vec![];
    let mut add = |label: String, w: Vec<u32>| {
        out.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: local_input(wave_lanes),
        })
    };
    for op in LOCAL_OPS {
        for offset in [1, 2, 3, (1024 - 4 * wave_lanes + 4) as u16, 1024, 65532] {
            let mut w = vec![];
            mov(&mut w, 3, 1);
            w.extend(addtid(op, 3, offset));
            w.extend([LGKM, END]);
            add(
                format!("ADDTID {op} invalid offset {offset} wave={wave_lanes}"),
                w,
            );
        }
        for wait in [VM, VS, DEPCTR] {
            let mut w = vec![];
            mov(&mut w, 3, 1);
            w.extend(addtid(op, 3, 0));
            w.extend([wait, END]);
            add(format!("ADDTID {op} wrong wait {wait:x}"), w);
        }
        for field in [0, 1] {
            for bit in 0..32 {
                let unused = if field == 0 {
                    matches!(bit, 16 | 17)
                } else if op == 176 {
                    !(8..16).contains(&bit)
                } else {
                    bit < 24
                };
                if unused {
                    let mut w = vec![];
                    mov(&mut w, 3, 1);
                    let mut raw = addtid(op, 3, 0);
                    raw[field] ^= 1 << bit;
                    w.extend(raw);
                    w.extend([LGKM, END]);
                    add(format!("ADDTID {op} unused field={field} bit={bit}"), w);
                }
            }
        }
    }
    for write in [false, true] {
        let mut w = addtid(177, 255, 0);
        if write {
            mov(&mut w, 255, 0)
        } else {
            copy(&mut w, 3, 255)
        }
        w.extend([LGKM, END]);
        add(format!("ADDTID pending destination write={write}"), w);
    }
    let mut w = addtid(176, 3, 0);
    w.extend([LGKM, END]);
    add("ADDTID uninitialized store".into(), w);
    let mut w = addtid(177, 3, 0);
    w.extend(addtid(177, 4, 0));
    w.extend([LGKM, END]);
    add("ADDTID second issue pending".into(), w);
    let mut w = addtid(177, 3, 0);
    w.push(LGKM);
    w.extend(transfer(28, 3, 0));
    w.extend([VS, END]);
    add("ADDTID mixed GLOBAL".into(), w);
    for r in [0, 1] {
        let mut w = addtid(177, r, 0);
        w.extend([LGKM, END]);
        add(format!("ADDTID reserved result {r}"), w);
    }
    out
}
pub fn input_negative_cases() -> Vec<NegativeCase> {
    let mut out = vec![];
    for op in IMAGE_OPS {
        let mut w = vec![];
        mov(&mut w, 254, 2f32.to_bits());
        mov(&mut w, 255, 3f32.to_bits());
        w.extend(image(op, 254, false));
        w.extend([VS, END]);
        for bits in [
            0, 0x80000000, 1, 0x007fffff, 0x7f800000, 0xff800000, 0x7fc00001,
        ] {
            let mut input = input(13);
            for f in input.as_chunks_mut::<24>().0 {
                f[0] = 3f32.to_bits();
            }
            input[12 * 24] = bits;
            out.push(NegativeCase {
                label: format!("float image {op} invalid old bits={bits:x}"),
                code: words_bytes(&w),
                input,
            });
        }
    }
    out
}
