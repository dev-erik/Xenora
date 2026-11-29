// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent AMD RDNA2 §8.1 buffer encodings and literal expectations.
#![allow(dead_code)]
#[path = "memory_batch.rs"]
mod basics;
pub use basics::{Case, END, FRAME, LGKM, NegativeCase, VM, VS, copy, input, mov, words_bytes};
pub const BUFFER_OPS: [u32; 50] = [
    0, 1, 2, 3, 4, 5, 6, 7, 13, 14, 15, 24, 25, 26, 27, 29, 30, 31, 32, 33, 34, 35, 36, 37, 48, 49,
    50, 51, 53, 54, 55, 56, 57, 58, 59, 60, 61, 80, 81, 82, 83, 85, 86, 87, 88, 89, 90, 91, 92, 93,
];
pub const LEGACY_OPS: [u32; 6] = [8, 9, 10, 11, 12, 28];
pub fn resource(op: u32) -> u32 {
    if op < 8 { (op % 4) * 4 } else { 0 }
}
pub fn buffer(op: u32, data: u32, offset: u32, returning: bool) -> Vec<u32> {
    vec![
        0xe0001000 | op << 18 | u32::from(returning) << 14 | offset,
        0x80000002 | data << 8 | (resource(op) / 4) << 16,
    ]
}
pub fn width(op: u32) -> usize {
    match op {
        0..=7 => ((op % 4 + 1) * 4) as usize,
        8 | 9 | 24 | 25 | 32..=35 => 1,
        10 | 11 | 26 | 27 | 36 | 37 => 2,
        13 | 29 | 80..=93 => 8,
        14 | 30 => 16,
        15 | 31 => 12,
        _ => 4,
    }
}
pub fn atomic(op: u32) -> bool {
    op >= 48
}
pub fn store(op: u32) -> bool {
    matches!(op,4..=7|24..=31)
}
pub fn sources(op: u32) -> usize {
    width(op).div_ceil(4) * if matches!(op, 49 | 81) { 2 } else { 1 }
}
fn store_op(n: usize) -> u32 {
    [28, 29, 31, 30][n - 1]
}
fn answers(op: u32) -> Vec<(u64, u64, u64, u64)> {
    match op {
        48 => vec![(0x80000000, 0x12345678, 0, 0x12345678)],
        49 => vec![
            (0x87654321, 0x12345678, 0x87654321, 0x12345678),
            (0x87654321, 0x12345678, 0x87654320, 0x87654321),
        ],
        50 => vec![(0xffffffff, 1, 0, 0), (0x7fffffff, 1, 0, 0x80000000)],
        51 => vec![(0, 1, 0, 0xffffffff), (0x80000000, 1, 0, 0x7fffffff)],
        53 => vec![
            (0x7fffffff, 0x80000000, 0, 0x80000000),
            (0x80000000, 0x7fffffff, 0, 0x80000000),
        ],
        54 => vec![
            (0x7fffffff, 0x80000000, 0, 0x7fffffff),
            (0xffffffff, 0, 0, 0),
        ],
        55 => vec![
            (0x80000000, 0x7fffffff, 0, 0x7fffffff),
            (0x7fffffff, 0x80000000, 0, 0x7fffffff),
        ],
        56 => vec![
            (0x7fffffff, 0x80000000, 0, 0x80000000),
            (0xffffffff, 0, 0, 0xffffffff),
        ],
        57 => vec![(0xa5a5ffff, 0x5a5a0ff0, 0, 0x00000ff0)],
        58 => vec![(0xa5a50000, 0x5a5a0ff0, 0, 0xffff0ff0)],
        59 => vec![(0xa5a5ffff, 0x5a5a0ff0, 0, 0xfffff00f)],
        60 => vec![
            (4, 5, 0, 5),
            (5, 5, 0, 0),
            (6, 5, 0, 0),
            (0xffffffff, 0xffffffff, 0, 0),
        ],
        61 => vec![(0, 5, 0, 5), (6, 5, 0, 5), (5, 5, 0, 4), (4, 5, 0, 3)],
        80 => vec![(
            0xfedcba9876543210,
            0x123456789abcdef0,
            0,
            0x123456789abcdef0,
        )],
        81 => vec![
            (
                0x1234567887654321,
                0xfedcba9876543210,
                0x1234567887654321,
                0xfedcba9876543210,
            ),
            (
                0x1234567887654321,
                0xfedcba9876543210,
                0x1234567987654321,
                0x1234567887654321,
            ),
            (
                0x1234567887654321,
                0xfedcba9876543210,
                0x1234567887654320,
                0x1234567887654321,
            ),
        ],
        82 => vec![
            (0xffffffffffffffff, 1, 0, 0),
            (0xffffffff, 1, 0, 0x100000000),
        ],
        83 => vec![
            (0, 1, 0, 0xffffffffffffffff),
            (0x100000000, 1, 0, 0xffffffff),
        ],
        _ => unreachable!(),
    }
}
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

fn atomic_cases(lanes: usize, op: u32) -> Vec<Case> {
    let rows = if op >= 85 {
        wide_answers(op)
            .into_iter()
            .map(|(a, b, c)| (a, b, 0, c))
            .collect()
    } else {
        answers(op)
    };
    let mut out = vec![];
    let n = width(op) / 4;
    let count = sources(op);
    for (scenario, (old, src, cmp, new)) in rows.into_iter().enumerate() {
        for ret in [false, true] {
            for offset in [0, 4, 64 - width(op)] {
                let data = 256 - count;
                let mut w = vec![];
                for i in 0..count {
                    mov(
                        &mut w,
                        (data + i) as u32,
                        ((if i < n { src } else { cmp }) >> ((i % n) * 32)) as u32,
                    );
                }
                w.extend(buffer(op, data as u32, offset as u32, ret));
                for i in 0..count {
                    if !ret || i >= n {
                        mov(&mut w, (data + i) as u32, 0xdeadbeef);
                    }
                }
                w.push(if ret { VM } else { VS });
                if ret {
                    w.extend(buffer(store_op(n), data as u32, 32, false));
                    w.push(VS);
                }
                w.push(END);
                let mut input = input(lanes);
                for f in input.as_chunks_mut::<FRAME>().0 {
                    for i in 0..n {
                        f[offset / 4 + i] = (old >> (32 * i)) as u32;
                    }
                }
                let mut expected = input.clone();
                for f in expected.as_chunks_mut::<FRAME>().0 {
                    for i in 0..n {
                        f[offset / 4 + i] = (new >> (32 * i)) as u32;
                    }
                    if ret {
                        for i in 0..n {
                            f[8 + i] = (old >> (32 * i)) as u32;
                        }
                    }
                }
                out.push(Case {
                    label: format!(
                        "buffer atomic {op} scenario={scenario} ret={ret} offset={offset}"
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
fn transfer_cases(lanes: usize, op: u32) -> Vec<Case> {
    let mut out = vec![];
    let size = width(op);
    let n = size.div_ceil(4);
    let data = 256 - n;
    for offset in [0, 64 - size] {
        for base in [0, offset] {
            let mut w = vec![];
            mov(&mut w, 2, base as u32);
            for i in 0..n {
                mov(&mut w, (data + i) as u32, 0xa5c381e7 + i as u32);
            }
            w.extend(buffer(op, data as u32, (offset - base) as u32, false));
            if store(op) {
                for i in 0..n {
                    mov(&mut w, (data + i) as u32, 0xdeadbeef);
                }
            }
            // Base is captured at issue as well as source data.
            mov(&mut w, 2, 0);
            w.push(if store(op) { VS } else { VM });
            if !store(op) {
                w.extend(buffer(store_op(n), data as u32, 32, false));
                w.push(VS);
            }
            w.push(END);
            let mut input = input(lanes);
            for f in input.as_chunks_mut::<FRAME>().0 {
                f[..16].fill(0x80ff7f81);
            }
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<FRAME>().0 {
                let mut bytes = words_bytes(f);
                if store(op) {
                    let src: Vec<u8> = (0..n)
                        .flat_map(|i| (0xa5c381e7 + i as u32).to_le_bytes())
                        .collect();
                    let skip = if matches!(op, 25 | 27) { 2 } else { 0 };
                    bytes[offset..offset + size].copy_from_slice(&src[skip..skip + size]);
                } else {
                    let values = if size >= 4 {
                        vec![0x80ff7f81; n]
                    } else {
                        vec![match (op, offset % 4) {
                            (8, 0) => 0x81,
                            (8, _) => 0x80,
                            (9, 0) => 0xffffff81,
                            (9, _) => 0xffffff80,
                            (10, 0) | (11, 0) => 0x7f81,
                            (10, _) => 0x80ff,
                            (11, _) => 0xffff80ff,
                            (32, 0) => 0xa5c30081,
                            (32, _) => 0xa5c30080,
                            (33, 0) => 0x008181e7,
                            (33, _) => 0x008081e7,
                            (34, 0) => 0xa5c3ff81,
                            (34, _) => 0xa5c3ff80,
                            (35, 0) => 0xff8181e7,
                            (35, _) => 0xff8081e7,
                            (36, 0) => 0xa5c37f81,
                            (36, _) => 0xa5c380ff,
                            (37, 0) => 0x7f8181e7,
                            (37, _) => 0x80ff81e7,
                            _ => unreachable!(),
                        }]
                    };
                    bytes[32..32 + n * 4].copy_from_slice(&words_bytes(&values));
                }
                for (d, b) in f.iter_mut().zip(bytes.as_chunks::<4>().0.iter()) {
                    *d = u32::from_le_bytes(*b);
                }
            }
            out.push(Case {
                label: format!("buffer transfer {op} offset={offset} base={base}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    out
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    BUFFER_OPS
        .into_iter()
        .flat_map(|op| {
            if atomic(op) {
                atomic_cases(lanes, op)
            } else {
                transfer_cases(lanes, op)
            }
        })
        .collect()
}
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut out: Vec<Case> = LEGACY_OPS
        .into_iter()
        .flat_map(|op| transfer_cases(lanes, op))
        .collect();
    // All four descriptor widths alias the same bytes; raw and formatted views agree.
    for count in 1..=4 {
        let mut w = vec![];
        for i in 0..4 {
            mov(&mut w, 3 + i, 0x87654321 + i);
        }
        w.extend(buffer(7, 3, 0, false));
        w.push(VS);
        w.extend(buffer(count - 1, 3, 0, false));
        w.push(VM);
        w.extend(buffer(count + 3, 3, 48, false));
        w.extend([VS, END]);
        let input = input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<FRAME>().0 {
            for (i, value) in f[..4].iter_mut().enumerate() {
                *value = 0x87654321 + i as u32;
            }
            for i in 0..count as usize {
                f[12 + i] = 0x87654321 + i as u32;
            }
        }
        out.push(Case {
            label: format!("matched descriptor alias count={count}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }

    for (op, old, answer) in [
        (9, 0x1234567f, 127),
        (11, 0x12348001, 0xffff8001),
        (34, 0x1234567f, 0xa5c3007f),
        (35, 0x1234567f, 0x007f81e7),
        (36, 0x12348001, 0xa5c38001),
        (37, 0x12348001, 0x800181e7),
    ] {
        let mut w = vec![];
        mov(&mut w, 3, 0xa5c381e7);
        w.extend(buffer(op, 3, 0, false));
        w.push(VM);
        w.extend(buffer(28, 3, 48, false));
        w.extend([VS, END]);
        let mut input = input(lanes);
        for f in input.as_chunks_mut::<FRAME>().0 {
            f[0] = old;
        }
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<FRAME>().0 {
            f[12] = answer;
        }
        out.push(Case {
            label: format!("literal signed/half op={op}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    for op in [0, 1, 2, 3, 12, 13, 14, 15] {
        let n = width(op) / 4;
        for dest in [4, 48] {
            let mut w = buffer(op, 3, 0, false);
            w.push(VM);
            w.extend(buffer(store_op(n), 3, dest, false));
            for i in 0..n {
                mov(&mut w, 3 + i as u32, 0);
            }
            w.extend([VS, END]);
            let mut input = input(lanes);
            for f in input.as_chunks_mut::<FRAME>().0 {
                f[..4].copy_from_slice(&[0x80000000, 0x7fc01234, 0xffffffff, 0x12345678]);
            }
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<FRAME>().0 {
                let values = f[..n].to_vec();
                f[dest as usize / 4..dest as usize / 4 + n].copy_from_slice(&values);
            }
            out.push(Case {
                label: format!("bit transfer op={op} overlapping destination={dest}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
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
    for op in BUFFER_OPS.into_iter().chain(LEGACY_OPS) {
        for ret in [false, true] {
            if ret && !atomic(op) {
                continue;
            }
            let mut prefix = vec![];
            for i in 0..sources(op) {
                mov(&mut prefix, 3 + i as u32, 0x12345678);
            }
            let raw = buffer(op, 3, 0, ret);
            let wait = if store(op) || atomic(op) && !ret {
                VS
            } else {
                VM
            };
            for (field, bit) in [
                (0, 13),
                (0, 15),
                (0, 16),
                (0, 17),
                (1, 21),
                (1, 22),
                (1, 23),
                (1, 24),
            ] {
                let mut w = prefix.clone();
                let mut bad = raw.clone();
                bad[field] ^= 1 << bit;
                w.extend(bad);
                w.extend([wait, END]);
                add(
                    format!("flags op={op} ret={ret} field={field} bit={bit}"),
                    w,
                );
            }
            for res in [0, 4, 8, 12, 124] {
                if res == resource(op) {
                    continue;
                }
                let mut bad = raw.clone();
                bad[1] = (bad[1] & !0x1f0000) | (res / 4) << 16;
                let mut w = prefix.clone();
                w.extend(bad);
                w.extend([wait, END]);
                add(format!("resource op={op} res={res}"), w);
            }
            for (base, offset) in [
                (0, 65 - width(op) as u32),
                (64, 0),
                (u32::MAX, 1),
                (0, 4095),
            ] {
                let mut w = prefix.clone();
                mov(&mut w, 2, base);
                w.extend(buffer(op, 3, offset, ret));
                w.extend([wait, END]);
                add(format!("bounds op={op} base={base} offset={offset}"), w);
            }
            if width(op) > 1 {
                let mut w = prefix.clone();
                w.extend(buffer(op, 3, 1, ret));
                w.extend([wait, END]);
                add(format!("alignment op={op}"), w);
            }
            for wrong in [0, LGKM, if wait == VM { VS } else { VM }] {
                let mut w = prefix.clone();
                w.extend(&raw);
                if wrong != 0 {
                    w.push(wrong);
                }
                w.push(END);
                add(format!("wait op={op} wrong={wrong}"), w);
            }
            let returns = !store(op) && (!atomic(op) || ret);
            if returns {
                for i in 0..width(op).div_ceil(4) {
                    for read in [false, true] {
                        let mut w = prefix.clone();
                        w.extend(&raw);
                        if read {
                            copy(&mut w, 16, 3 + i as u32);
                        } else {
                            mov(&mut w, 3 + i as u32, 0);
                        }
                        w.extend([wait, END]);
                        add(format!("pending op={op} word={i} read={read}"), w);
                    }
                }
            }
            if store(op) || atomic(op) || matches!(op, 32..=37) {
                for missing in 0..sources(op) {
                    let mut w = vec![];
                    for i in 0..sources(op) {
                        if i != missing {
                            mov(&mut w, 3 + i as u32, 0);
                        }
                    }
                    w.extend(&raw);
                    w.extend([wait, END]);
                    add(format!("uninitialized op={op} word={missing}"), w);
                }
            }
            for addr in [0, 1, 3, 255] {
                let mut w = prefix.clone();
                let mut bad = raw.clone();
                bad[1] = (bad[1] & !255) | addr;
                w.extend(bad);
                w.extend([wait, END]);
                add(format!("address op={op} reg={addr}"), w);
            }
            for data in [0, 1, 2] {
                let mut w = prefix.clone();
                w.extend(buffer(op, data, 0, ret));
                w.extend([wait, END]);
                add(format!("reserved data op={op} data={data}"), w);
            }
            let span = sources(op);
            if span > 1 {
                let mut w = prefix.clone();
                w.extend(buffer(op, (257 - span) as u32, 0, ret));
                w.extend([wait, END]);
                add(format!("span op={op}"), w);
            }
            let mut w = prefix.clone();
            w.extend(&raw);
            w.extend(buffer(12, 20, 0, false));
            w.extend([wait, VM, END]);
            add(format!("second pending op={op}"), w);
        }
    }
    for other in [
        vec![0xe0302000, 0x80000300],
        basics::memory(2, 12, 3, 0),
        basics::memory(0, 12, 3, 0),
        basics::memory(1, 12, 3, 0),
        vec![0xd8d80000, 0x03000002],
    ] {
        for before in [false, true] {
            let mut w = vec![];
            if before {
                w.extend(&other);
                w.extend([VM, LGKM]);
            }
            w.extend(buffer(12, 3, 0, false));
            w.push(VM);
            if !before {
                w.extend(&other);
                w.extend([VM, LGKM]);
            }
            w.push(END);
            add(format!("mixed before={before} raw={other:?}"), w);
        }
    }
    let mut w = vec![];
    mov(&mut w, 3, 0);
    copy(&mut w, 2, 3);
    w.extend(buffer(12, 3, 0, false));
    w.extend([VM, END]);
    add("nonconstant base".into(), w);
    out
}
