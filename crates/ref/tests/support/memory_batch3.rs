// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent literal answers: AMD RDNA2 §§10.4.3,12.13,12.18.
//! Exclusive per-lane slices only; no shared LDS or hardware atomicity claim.
#![allow(dead_code)]
#[path = "memory_batch2.rs"]
mod previous;
pub use previous::{
    Case, END, FRAME, LGKM, NegativeCase, VM, VS, atomic, copy, input, memory, mov, wait,
    words_bytes,
};
pub const ATOMICS: [u32; 9] = [85, 86, 87, 88, 89, 90, 91, 92, 93];
pub const DS_OPS: [u32; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43,
    44, 54, 57, 58, 59, 60,
];
pub fn ds(op: u32, address: u32, data: u32, data1: u32, dst: Option<u32>, offset: u32) -> Vec<u32> {
    vec![
        0xd8000000 | op << 18 | offset,
        address | data << 8 | data1 << 16 | dst.unwrap_or(0) << 24,
    ]
}
fn width(op: u32) -> usize {
    match op {
        57 | 58 => 1,
        59 | 60 => 2,
        _ => 4,
    }
}
fn returns(op: u32) -> bool {
    op >= 32
}
// (old, operand, expected). High halves deliberately determine comparisons.
fn wide_answers(op: u32) -> Vec<(u64, u64, u64)> {
    match op {
        85 => vec![
            (0x8000000000000001, 0x7fffffffffffffff, 0x8000000000000001),
            (0x7fffffffffffffff, 0x8000000000000001, 0x8000000000000001),
            (0xffffffff00000000, 0xffffffff00000001, 0xffffffff00000000),
        ],
        86 => vec![
            (0x8000000000000001, 0x7fffffffffffffff, 0x7fffffffffffffff),
            (0x100000000, 0xffffffff, 0xffffffff),
        ],
        87 => vec![
            (0x8000000000000001, 0x7fffffffffffffff, 0x7fffffffffffffff),
            (0x7fffffffffffffff, 0x8000000000000001, 0x7fffffffffffffff),
            (0xffffffff00000000, 0xffffffff00000001, 0xffffffff00000001),
        ],
        88 => vec![
            (0x8000000000000001, 0x7fffffffffffffff, 0x8000000000000001),
            (0x100000000, 0xffffffff, 0x100000000),
        ],
        89 => vec![(0xa5a5ffff12345678, 0x5a5a0ff0ffff0000, 0x00000ff012340000)],
        90 => vec![(0xa5a5000012345678, 0x5a5a0ff0ffff0000, 0xffff0ff0ffff5678)],
        91 => vec![(0xa5a5ffff12345678, 0x5a5a0ff0ffff0000, 0xfffff00fedcb5678)],
        92 => vec![
            (0xffffffff, 0x100000001, 0x100000000),
            (0x100000001, 0x100000001, 0),
            (0x200000000, 0x100000001, 0),
            (u64::MAX, u64::MAX, 0),
            (0, u64::MAX, 1),
        ],
        93 => vec![
            (0, 0x100000001, 0x100000001),
            (0x200000000, 0x100000001, 0x100000001),
            (0x100000001, 0x100000001, 0x100000000),
            (0x100000000, 0x100000001, 0xffffffff),
            (u64::MAX, u64::MAX, 0xfffffffffffffffe),
        ],
        _ => unreachable!(),
    }
}
// (old, DATA0, DATA1, final memory, returned value). No production evaluation.
fn local_answers(op: u32) -> Vec<(u32, u32, u32, u32, u32)> {
    let rows = match op {
        54 => return vec![(0x87654321, 0, 0, 0x87654321, 0x87654321)],
        57 => {
            return vec![
                (0x80ff7f81, 0, 0, 0x80ff7f81, 0xffffff81),
                (0x1234567f, 0, 0, 0x1234567f, 127),
            ];
        }
        58 => return vec![(0x80ff7f81, 0, 0, 0x80ff7f81, 129)],
        59 => {
            return vec![
                (0x12348001, 0, 0, 0x12348001, 0xffff8001),
                (0x87657fff, 0, 0, 0x87657fff, 32767),
            ];
        }
        60 => return vec![(0x12348001, 0, 0, 0x12348001, 32769)],
        _ => match op % 32 {
            0 => vec![(u32::MAX, 1, 0, 0), (0x7fffffff, 1, 0, 0x80000000)],
            1 => vec![(0, 1, 0, u32::MAX)],
            2 => vec![(5, 3, 0, 0xfffffffe), (3, 5, 0, 2)],
            3 => vec![
                (4, 5, 0, 5),
                (5, 5, 0, 0),
                (6, 5, 0, 0),
                (u32::MAX, u32::MAX, 0, 0),
            ],
            4 => vec![(0, 5, 0, 5), (6, 5, 0, 5), (5, 5, 0, 4), (4, 5, 0, 3)],
            5 => vec![
                (0x80000000, 0x7fffffff, 0, 0x80000000),
                (0x7fffffff, 0x80000000, 0, 0x80000000),
            ],
            6 => vec![
                (0x80000000, 0x7fffffff, 0, 0x7fffffff),
                (0x7fffffff, 0x80000000, 0, 0x7fffffff),
            ],
            7 => vec![(0x80000000, 0x7fffffff, 0, 0x7fffffff)],
            8 => vec![(0x80000000, 0x7fffffff, 0, 0x80000000)],
            9 => vec![(0xa5a5ffff, 0x5a5a0ff0, 0, 0xff0)],
            10 => vec![(0xa5a50000, 0x5a5a0ff0, 0, 0xffff0ff0)],
            11 => vec![(0xa5a5ffff, 0x5a5a0ff0, 0, 0xfffff00f)],
            12 => vec![
                (0xa5a5ffff, 0x00ff00ff, 0x5a005a00, 0xff00ff00),
                (0, 0, 0x80000001, 0x80000001),
                (u32::MAX, u32::MAX, 0, 0),
            ],
            13 => vec![(0x87654321, 0x12345678, 0, 0x12345678)],
            _ => unreachable!(),
        },
    };
    rows.into_iter()
        .map(|(a, b, c, d)| (a, b, c, d, a))
        .collect()
}
fn wide_case(
    lanes: usize,
    segment: u32,
    op: u32,
    scenario: usize,
    offset: usize,
    dst: Option<u32>,
) -> Case {
    let (old, src, new) = wide_answers(op)[scenario];
    let mut w = vec![];
    mov(&mut w, 254, src as u32);
    mov(&mut w, 255, (src >> 32) as u32);
    w.extend(atomic(segment, op, 254, dst, offset as i16));
    for r in [254, 255] {
        if !dst.is_some_and(|d| (d..d + 2).contains(&r)) {
            mov(&mut w, r, 0xdeadbeef);
        }
    }
    if segment == 0 {
        w.push(LGKM);
    }
    w.push(if dst.is_some() { VM } else { VS });
    if let Some(d) = dst {
        w.extend(memory(2, 29, d, 16));
        w.push(VS);
    }
    w.push(END);
    let mut input = input(lanes);
    for f in input.as_chunks_mut::<FRAME>().0 {
        f[offset / 4] = old as u32;
        f[offset / 4 + 1] = (old >> 32) as u32;
    }
    let mut expected = input.clone();
    for f in expected.as_chunks_mut::<FRAME>().0 {
        f[offset / 4] = new as u32;
        f[offset / 4 + 1] = (new >> 32) as u32;
        if dst.is_some() {
            f[4] = old as u32;
            f[5] = (old >> 32) as u32;
        }
    }
    Case {
        label: format!("wide seg={segment} op={op} case={scenario} offset={offset} dst={dst:?}"),
        code: words_bytes(&w),
        input,
        expected,
    }
}
fn local_case(
    lanes: usize,
    op: u32,
    scenario: usize,
    (base, offset): (u32, u32),
    (dst, data, data1): (u32, u32, u32),
) -> Case {
    let (old, src, src1, new, returned) = local_answers(op)[scenario];
    let read = op >= 54;
    let two = matches!(op, 12 | 44);
    let returning = returns(op);
    let mut w = vec![];
    mov(&mut w, 2, base);
    if !read {
        mov(&mut w, data, src);
        if two {
            mov(&mut w, data1, src1);
        }
    }
    w.extend(ds(
        op,
        2,
        if read { 0 } else { data },
        if two { data1 } else { 0 },
        returning.then_some(dst),
        offset,
    ));
    // Captured address and all nonpending sources may change before LGKM.
    mov(&mut w, 2, 48);
    for r in [data, data1] {
        if r >= 3 && !(returning && r == dst) {
            mov(&mut w, r, 0xdeadbeef);
        }
    }
    w.push(LGKM);
    if returning {
        mov(&mut w, 2, 0);
        w.extend(ds(13, 2, dst, 0, None, 16));
        w.push(LGKM);
    }
    w.push(END);
    let pos = (base + offset) as usize;
    let mut input = input(lanes);
    for f in input.as_chunks_mut::<FRAME>().0 {
        let mut b = words_bytes(f);
        let n = width(op);
        b[pos..pos + n].copy_from_slice(&old.to_le_bytes()[..n]);
        for (d, b) in f.iter_mut().zip(b.as_chunks::<4>().0) {
            *d = u32::from_le_bytes(*b);
        }
    }
    let mut expected = input.clone();
    for f in expected.as_chunks_mut::<FRAME>().0 {
        if !read {
            f[pos / 4] = new;
        }
        if returning {
            f[4] = returned;
        }
    }
    Case {
        label: format!(
            "DS op={op} case={scenario} base={base} offset={offset} dst={dst} data={data}/{data1}"
        ),
        code: words_bytes(&w),
        input,
        expected,
    }
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut cases = vec![];
    for segment in [0, 2] {
        for op in ATOMICS {
            for scenario in 0..wide_answers(op).len() {
                for offset in [0, 4, 56] {
                    for dst in [None, Some(8), Some(254)] {
                        cases.push(wide_case(lanes, segment, op, scenario, offset, dst));
                    }
                }
            }
        }
    }
    for op in DS_OPS {
        for scenario in 0..local_answers(op).len() {
            let end = 64 - width(op) as u32;
            for (base, offset) in [(0, 0), (0, end), (end, 0)] {
                cases.push(local_case(
                    lanes,
                    op,
                    scenario,
                    (base, offset),
                    (8, 254, 255),
                ));
            }
        }
    }
    cases
}
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut cases = vec![];
    for op in DS_OPS {
        for dst in [254, 255] {
            cases.push(local_case(lanes, op, 0, (1, 3), (dst, 254, 255)));
        }
    }
    for segment in [0, 2] {
        for op in ATOMICS {
            cases.push(wide_case(lanes, segment, op, 0, 4, Some(253)));
        }
    }
    cases
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut cases = vec![];
    let mut add = |label: String, w: Vec<u32>| {
        cases.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: input(1),
        })
    };
    for op in DS_OPS {
        let read = op >= 54;
        let returning = returns(op);
        let two = matches!(op, 12 | 44);
        let instr = ds(
            op,
            2,
            if read { 0 } else { 3 },
            if two { 4 } else { 0 },
            returning.then_some(8),
            0,
        );
        let mut prefix = vec![];
        mov(&mut prefix, 3, 1);
        mov(&mut prefix, 4, 2);
        for waits in [vec![], vec![VM], vec![VS], vec![VM, VS]] {
            let mut w = prefix.clone();
            w.extend(&instr);
            w.extend(&waits);
            w.push(END);
            add(format!("DS wrong wait op={op} {waits:x?}"), w);
        }
        for (word, bit) in [(0, 8), (0, 15), (0, 16), (0, 17)] {
            let mut bad = instr.clone();
            bad[word] |= 1 << bit;
            let mut w = prefix.clone();
            w.extend(bad);
            w.extend([LGKM, END]);
            add(format!("DS fields op={op} bit={bit}"), w);
        }
        let fields: Vec<(usize, u32)> = if read {
            vec![(1, 8), (1, 16)]
        } else if two {
            if returning { vec![] } else { vec![(1, 24)] }
        } else {
            let mut v = vec![(1, 16)];
            if !returning {
                v.push((1, 24));
            }
            v
        };
        for (word, bit) in fields {
            let mut bad = instr.clone();
            bad[word] |= 1 << bit;
            let mut w = prefix.clone();
            w.extend(bad);
            w.extend([LGKM, END]);
            add(format!("DS unused field op={op} bit={bit}"), w);
        }
        for address in [0, 1, 3, 255] {
            let mut bad = instr.clone();
            bad[1] = (bad[1] & !255) | address;
            let mut w = prefix.clone();
            w.extend(bad);
            w.extend([LGKM, END]);
            add(format!("DS address VGPR op={op} addr={address}"), w);
        }
        for (base, offset) in [(64, 0), (u32::MAX, 1), (0, 64), (63, 1), (0, 255)] {
            let mut w = prefix.clone();
            mov(&mut w, 2, base);
            let mut bad = instr.clone();
            bad[0] |= offset;
            w.extend(bad);
            w.extend([LGKM, END]);
            add(format!("DS bounds op={op} base={base} offset={offset}"), w);
        }
        if width(op) > 1 {
            for offset in [1, 63] {
                let mut w = prefix.clone();
                let mut bad = instr.clone();
                bad[0] |= offset;
                w.extend(bad);
                w.extend([LGKM, END]);
                add(format!("DS alignment/span op={op} offset={offset}"), w);
            }
        }
        for second in [ds(13, 2, 3, 0, None, 4), ds(54, 2, 0, 0, Some(9), 4)] {
            let mut w = prefix.clone();
            w.extend(&instr);
            w.extend(second);
            w.extend([LGKM, END]);
            add(format!("DS second pending op={op}"), w);
        }
        if returning {
            for write in [false, true] {
                let mut w = prefix.clone();
                w.extend(&instr);
                if write {
                    mov(&mut w, 8, 0);
                } else {
                    copy(&mut w, 9, 8);
                }
                w.extend([LGKM, END]);
                add(format!("DS pending destination op={op} write={write}"), w);
            }
        }
        if !read {
            let mut w = instr.clone();
            w.extend([LGKM, END]);
            add(format!("DS unknown source op={op}"), w);
        }
        for field in [8, 16, 24] {
            if (field == 8 && read) || (field == 16 && !two) || (field == 24 && !returning) {
                continue;
            }
            for r in 0..3 {
                let mut w = prefix.clone();
                let mut bad = instr.clone();
                bad[1] = (bad[1] & !(255 << field)) | r << field;
                w.extend(bad);
                w.extend([LGKM, END]);
                add(
                    format!("DS reserved operand op={op} field={field} r={r}"),
                    w,
                );
            }
        }
        let mut w = prefix.clone();
        copy(&mut w, 2, 3);
        w.extend(&instr);
        w.extend([LGKM, END]);
        add(format!("DS dynamic address op={op}"), w);
        for segment in [0, 1, 2] {
            for before in [false, true] {
                let mut w = prefix.clone();
                if before {
                    w.extend(memory(segment, 12, 9, 0));
                    wait(&mut w, segment, false);
                }
                w.extend(&instr);
                w.push(LGKM);
                if !before {
                    w.extend(memory(segment, 12, 9, 0));
                    wait(&mut w, segment, false);
                }
                w.push(END);
                add(
                    format!("DS mixed segment={segment} op={op} before={before}"),
                    w,
                );
            }
        }
    }
    for segment in [0, 2] {
        for op in ATOMICS {
            for returning in [false, true] {
                let mut prefix = vec![];
                mov(&mut prefix, 3, 1);
                mov(&mut prefix, 4, 2);
                let instr = atomic(segment, op, 3, returning.then_some(8), 0);
                for waits in [
                    vec![],
                    vec![LGKM],
                    vec![if returning { VS } else { VM }, LGKM],
                ] {
                    let mut w = prefix.clone();
                    w.extend(&instr);
                    w.extend(&waits);
                    w.push(END);
                    add(
                        format!("wide wrong wait {segment}/{op}/{returning} {waits:x?}"),
                        w,
                    );
                }
                if segment == 0 {
                    let mut w = prefix.clone();
                    w.extend(&instr);
                    w.extend([if returning { VM } else { VS }, END]);
                    add(format!("wide missing LGKM {op}/{returning}"), w);
                }
                for offset in [-4, 1, 60, 64] {
                    let mut w = prefix.clone();
                    w.extend(atomic(segment, op, 3, returning.then_some(8), offset));
                    wait(&mut w, segment, !returning);
                    w.push(END);
                    add(format!("wide span {segment}/{op}/{offset}"), w);
                }
                for (word, bit) in [(0, 12), (0, 13), (0, 17), (0, 25), (1, 23)] {
                    let mut w = prefix.clone();
                    let mut bad = instr.clone();
                    bad[word] |= 1 << bit;
                    w.extend(bad);
                    wait(&mut w, segment, !returning);
                    w.push(END);
                    add(format!("wide fields {segment}/{op}/{word}/{bit}"), w);
                }
                for data in [0, 1, 2, 255] {
                    let mut w = prefix.clone();
                    w.extend(atomic(segment, op, data, returning.then_some(8), 0));
                    wait(&mut w, segment, !returning);
                    w.push(END);
                    add(format!("wide data span {segment}/{op}/{data}"), w);
                }
                let mut w = instr.clone();
                wait(&mut w, segment, !returning);
                w.push(END);
                add(format!("wide unknown source {segment}/{op}"), w);
                if returning {
                    for dst in [0, 1, 2, 255] {
                        let mut w = prefix.clone();
                        w.extend(atomic(segment, op, 3, Some(dst), 0));
                        wait(&mut w, segment, false);
                        w.push(END);
                        add(format!("wide dst span {segment}/{op}/{dst}"), w);
                    }
                    for r in [8, 9] {
                        for write in [false, true] {
                            let mut w = prefix.clone();
                            w.extend(&instr);
                            if write {
                                mov(&mut w, r, 0);
                            } else {
                                copy(&mut w, 20, r);
                            }
                            wait(&mut w, segment, false);
                            w.push(END);
                            add(format!("wide pending {segment}/{op}/{r}/{write}"), w);
                        }
                    }
                }
                let mut w = prefix.clone();
                w.extend(&instr);
                w.extend(memory(2, 12, 20, 0));
                w.extend([VM, VS, LGKM, END]);
                add(format!("wide serialized {segment}/{op}/{returning}"), w);
            }
        }
    }
    cases
}
