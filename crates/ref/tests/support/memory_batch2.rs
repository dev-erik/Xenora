// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent literal atomic answers from AMD RDNA2 §§4.4,9.2,12.18.
#![allow(dead_code)]
#[path = "memory_batch.rs"]
mod first;
pub use first::{
    Case, END, FRAME, LGKM, NegativeCase, VM, VS, copy, input, memory, mov, wait, words_bytes,
};
pub const SCRATCH_OPS: [u32; 16] = [
    14, 15, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
];
pub const ATOMICS: [u32; 17] = [
    48, 49, 50, 51, 53, 54, 55, 56, 57, 58, 59, 60, 61, 80, 81, 82, 83,
];
pub fn atomic(segment: u32, opcode: u32, data: u32, dst: Option<u32>, offset: i16) -> Vec<u32> {
    vec![
        0xdc000000
            | segment << 14
            | opcode << 18
            | u32::from(dst.is_some()) << 16
            | (u32::from(offset as u16) & 4095),
        0x007d0000 | data << 8 | dst.unwrap_or(0) << 24,
    ]
}
// (old memory, replacement/operand, comparison, expected new memory).
// Literal results deliberately avoid reimplementing the interpreter arithmetic.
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
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut result = Vec::new();
    for op in [
        14, 15, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
    ] {
        let bytes: usize = match op {
            14 | 30 => 16,
            15 | 31 => 12,
            29 => 8,
            24 | 25 | 32..=35 => 1,
            26 | 27 | 36 | 37 => 2,
            _ => 4,
        };
        for offset in [0, 32 - bytes] {
            let words = bytes.div_ceil(4);
            let data = 256 - words;
            let mut w = vec![];
            for i in 0..words {
                mov(&mut w, (data + i) as u32, 0xa5c381e7 + i as u32);
            }
            w.extend(memory(1, op, data as u32, offset as i16));
            let store = (24..=31).contains(&op);
            wait(&mut w, 1, store);
            if !store {
                w.extend(memory(2, [28, 29, 31, 30][words - 1], data as u32, 0));
                w.push(VS);
            }
            w.push(END);
            let mut input = input(lanes);
            for f in input.as_chunks_mut::<FRAME>().0 {
                for x in &mut f[16..] {
                    *x = 0x80ff7f81;
                }
            }
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<FRAME>().0 {
                if store {
                    let mut raw = words_bytes(f);
                    let src: Vec<u8> = (0..words)
                        .flat_map(|i| (0xa5c381e7 + i as u32).to_le_bytes())
                        .collect();
                    let shift = if matches!(op, 25 | 27) { 2 } else { 0 };
                    raw[64 + offset..64 + offset + bytes]
                        .copy_from_slice(&src[shift..shift + bytes]);
                    for (d, b) in f.iter_mut().zip(raw.as_chunks::<4>().0.iter()) {
                        *d = u32::from_le_bytes(*b);
                    }
                } else {
                    let raw = words_bytes(f);
                    let b = &raw[64 + offset..64 + offset + bytes];
                    if bytes >= 4 {
                        for (d, b) in f.iter_mut().zip(b.as_chunks::<4>().0.iter()) {
                            *d = u32::from_le_bytes(*b);
                        }
                    } else {
                        let low = if bytes == 1 {
                            u32::from(b[0])
                        } else {
                            u32::from(u16::from_le_bytes([b[0], b[1]]))
                        };
                        let half = if matches!(op, 34 | 35) {
                            (b[0] as i8 as i16 as u16) as u32
                        } else {
                            low
                        };
                        f[0] = if op % 2 == 0 {
                            0xa5c30000 | half
                        } else {
                            0x81e7 | (half << 16)
                        };
                    }
                }
            }
            result.push(Case {
                label: format!("scratch op={op} offset={offset}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    for segment in [0, 2] {
        for op in ATOMICS {
            let words = if op >= 80 { 2 } else { 1 };
            let count = words * if matches!(op, 49 | 81) { 2 } else { 1 };
            for (scenario, (old, src, cmp, new)) in answers(op).into_iter().enumerate() {
                for returning in [false, true] {
                    for offset in [0, 4, 64 - words * 4] {
                        for alias in [false, true] {
                            let data = 256 - count;
                            let dst =
                                returning.then_some(if alias { data + count - words } else { 8 });
                            let mut w = vec![];
                            for i in 0..count {
                                let value = if i < words { src } else { cmp };
                                mov(
                                    &mut w,
                                    (data + i) as u32,
                                    (value >> ((i % words) * 32)) as u32,
                                );
                            }
                            w.extend(atomic(
                                segment,
                                op,
                                data as u32,
                                dst.map(|d| d as u32),
                                offset as i16,
                            ));
                            // Modify every nonpending source after issue to test captured values.
                            for i in 0..count {
                                if !dst.is_some_and(|d| (d..d + words).contains(&(data + i))) {
                                    mov(&mut w, (data + i) as u32, 0xdeadbeef);
                                }
                            }
                            if segment == 0 && alias {
                                w.push(LGKM);
                            }
                            w.push(if returning { VM } else { VS });
                            if segment == 0 && !alias {
                                w.push(LGKM);
                            }
                            if let Some(d) = dst {
                                w.extend(memory(2, if words == 1 { 28 } else { 29 }, d as u32, 16));
                                w.push(VS);
                            }
                            w.push(END);
                            let mut input = input(lanes);
                            for f in input.as_chunks_mut::<FRAME>().0 {
                                for i in 0..words {
                                    f[offset / 4 + i] = (old >> (i * 32)) as u32;
                                }
                            }
                            let mut expected = input.clone();
                            for f in expected.as_chunks_mut::<FRAME>().0 {
                                for i in 0..words {
                                    f[offset / 4 + i] = (new >> (i * 32)) as u32;
                                    if returning {
                                        f[4 + i] = (old >> (i * 32)) as u32;
                                    }
                                }
                            }
                            result.push(Case{label:format!("atomic seg={segment} op={op} case={scenario} glc={returning} offset={offset} alias={alias}"),code:words_bytes(&w),input,expected});
                        }
                    }
                }
            }
        }
    }
    result
}
/// Additional alias coverage, kept separate to preserve the 848-case matrix.
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut result = Vec::new();
    for segment in [0, 2] {
        for words in [1usize, 2] {
            for matched in [false, true] {
                let destinations: &[u32] = if words == 1 { &[3, 4] } else { &[3, 4, 5] };
                for &dst in destinations {
                    let old = if words == 1 {
                        0x87654321u64
                    } else {
                        0x1234567887654321
                    };
                    let replacement = if words == 1 {
                        0x76543210u64
                    } else {
                        0xfedcba9876543210
                    };
                    let comparison = if matched { old } else { old ^ 1 };
                    let mut w = vec![];
                    for i in 0..words * 2 {
                        let value = if i < words { replacement } else { comparison };
                        mov(&mut w, 3 + i as u32, (value >> ((i % words) * 32)) as u32);
                    }
                    w.extend(atomic(
                        segment,
                        if words == 1 { 49 } else { 81 },
                        3,
                        Some(dst),
                        4,
                    ));
                    // Overwrite only nonpending source words after issue.
                    for r in 3..3 + (words * 2) as u32 {
                        if !(dst..dst + words as u32).contains(&r) {
                            mov(&mut w, r, 0);
                        }
                    }
                    wait(&mut w, segment, false);
                    w.extend(memory(2, if words == 1 { 28 } else { 29 }, dst, 16));
                    w.extend([VS, END]);
                    let mut input = input(lanes);
                    for f in input.as_chunks_mut::<FRAME>().0 {
                        for i in 0..words {
                            f[1 + i] = (old >> (i * 32)) as u32;
                        }
                    }
                    let mut expected = input.clone();
                    for f in expected.as_chunks_mut::<FRAME>().0 {
                        for i in 0..words {
                            f[1 + i] =
                                ((if matched { replacement } else { old }) >> (i * 32)) as u32;
                            f[4 + i] = (old >> (i * 32)) as u32;
                        }
                    }
                    result.push(Case{label:format!("CMPSWAP alias segment={segment} words={words} dst={dst} matched={matched}"),code:words_bytes(&w),input,expected});
                }
            }
        }
    }
    result
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut cases = Vec::new();
    let mut add = |label: String, w: Vec<u32>| {
        cases.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: input(1),
        })
    };
    for segment in [0, 2] {
        for op in ATOMICS {
            for returning in [false, true] {
                let words = if op >= 80 { 2 } else { 1 };
                let count = words * if matches!(op, 49 | 81) { 2 } else { 1 };
                let mut prefix = vec![];
                for r in 3..3 + count {
                    mov(&mut prefix, r, 1);
                }
                let instr = atomic(segment, op, 3, returning.then_some(8), 0);
                for waits in [vec![], vec![if returning { VS } else { VM }], vec![LGKM]] {
                    let mut w = prefix.clone();
                    w.extend(&instr);
                    w.extend(&waits);
                    w.push(END);
                    add(
                        format!("atomic wrong/missing wait {segment}/{op}/{returning}/{waits:x?}"),
                        w,
                    );
                }
                if segment == 0 {
                    let mut w = prefix.clone();
                    w.extend(&instr);
                    w.extend([if returning { VM } else { VS }, END]);
                    add(format!("atomic missing LGKM {op}/{returning}"), w);
                }
                if returning {
                    for r in 8..8 + words {
                        for overwrite in [false, true] {
                            let mut w = prefix.clone();
                            w.extend(&instr);
                            if overwrite {
                                mov(&mut w, r, 2);
                            } else {
                                copy(&mut w, 20, r);
                            }
                            wait(&mut w, segment, false);
                            w.push(END);
                            add(
                                format!("atomic pending r={r} write={overwrite} {segment}/{op}"),
                                w,
                            );
                        }
                    }
                }
                let mut w = prefix.clone();
                w.extend(&instr);
                w.extend(memory(2, 12, 20, 0));
                w.extend([VM, VS, LGKM, END]);
                add(
                    format!("atomic serialization {segment}/{op}/{returning}"),
                    w,
                );
                for offset in [-4, 1, 64, 64 - words as i16 * 4 + 4] {
                    let mut w = prefix.clone();
                    w.extend(atomic(segment, op, 3, returning.then_some(8), offset));
                    wait(&mut w, segment, !returning);
                    w.push(END);
                    add(
                        format!("atomic address offset={offset} {segment}/{op}/{returning}"),
                        w,
                    );
                }
                for d in [0, 1, 2] {
                    let mut w = prefix.clone();
                    w.extend(atomic(segment, op, d, returning.then_some(8), 0));
                    wait(&mut w, segment, !returning);
                    w.push(END);
                    add(
                        format!("atomic reserved source {d} {segment}/{op}/{returning}"),
                        w,
                    );
                }
                if returning {
                    for d in [0, 1, 2] {
                        let mut w = prefix.clone();
                        w.extend(atomic(segment, op, 3, Some(d), 0));
                        wait(&mut w, segment, false);
                        w.push(END);
                        add(format!("atomic reserved dst {d} {segment}/{op}"), w);
                    }
                }
                let mut w = instr.clone();
                wait(&mut w, segment, !returning);
                w.push(END);
                add(
                    format!("atomic unknown source {segment}/{op}/{returning}"),
                    w,
                );
                for bit in [12, 13, 17, 25] {
                    let mut w = prefix.clone();
                    let mut bad = instr.clone();
                    bad[0] |= 1 << bit;
                    w.extend(bad);
                    wait(&mut w, segment, !returning);
                    w.push(END);
                    add(
                        format!("atomic modifier {bit} {segment}/{op}/{returning}"),
                        w,
                    );
                }
            }
        }
    }
    for op in [
        14, 15, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
    ] {
        let bytes: usize = match op {
            14 | 30 => 16,
            15 | 31 => 12,
            29 => 8,
            24 | 25 | 32..=35 => 1,
            26 | 27 | 36 | 37 => 2,
            _ => 4,
        };
        let store = (24..=31).contains(&op);
        let mut prefix = vec![];
        for r in 3..7 {
            mov(&mut prefix, r, 0x12345678);
        }
        for offset in [-1, 32, (32 - bytes + 1) as i16] {
            let mut w = prefix.clone();
            w.extend(memory(1, op, 3, offset));
            wait(&mut w, 1, store);
            w.push(END);
            add(format!("scratch bounds op={op} offset={offset}"), w);
        }
        if bytes > 1 {
            let mut w = prefix.clone();
            w.extend(memory(1, op, 3, 1));
            wait(&mut w, 1, store);
            w.push(END);
            add(format!("scratch unaligned op={op}"), w);
        }
        for waits in [vec![], vec![if store { VM } else { VS }], vec![LGKM]] {
            let mut w = prefix.clone();
            w.extend(memory(1, op, 3, 0));
            w.extend(&waits);
            w.push(END);
            add(format!("scratch wait op={op} {waits:x?}"), w);
        }
        for d in [0, 1, 2] {
            let mut w = prefix.clone();
            w.extend(memory(1, op, d, 0));
            wait(&mut w, 1, store);
            w.push(END);
            add(format!("scratch reserved op={op} data={d}"), w);
        }
        if bytes > 4 {
            let mut w = prefix.clone();
            w.extend(memory(1, op, 255, 0));
            wait(&mut w, 1, store);
            w.push(END);
            add(format!("scratch span overflow op={op}"), w);
        }
        if store || op >= 32 {
            let mut w = memory(1, op, 3, 0);
            wait(&mut w, 1, store);
            w.push(END);
            add(format!("scratch unknown data/retained half op={op}"), w);
        }
        if !store {
            for r in 3..3 + bytes.div_ceil(4) as u32 {
                for write in [false, true] {
                    let mut w = prefix.clone();
                    w.extend(memory(1, op, 3, 0));
                    if write {
                        mov(&mut w, r, 1);
                    } else {
                        copy(&mut w, 20, r);
                    }
                    wait(&mut w, 1, false);
                    w.push(END);
                    add(format!("scratch pending op={op} r={r} write={write}"), w);
                }
            }
        }
    }
    cases
}
