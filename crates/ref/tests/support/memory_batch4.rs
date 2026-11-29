// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-owned encodings and literal answers from AMD RDNA2 §§10.4.3,12.13.
//! Equal dual offsets are excluded: the guide collapses the access without
//! specifying the second returned value. No shared-memory claim is made.
#![allow(dead_code)]
#[path = "memory_batch3.rs"]
mod third;
pub use third::{
    Case, END, FRAME, LGKM, NegativeCase, VM, VS, copy, ds, input, memory, mov, wait, words_bytes,
};
pub const DS_OPS: [u32; 50] = [
    14, 16, 30, 31, 45, 46, 48, 55, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 80,
    96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 112, 118, 119, 160, 161,
    162, 163, 164, 165, 166, 167,
];
pub fn dual(op: u32) -> bool {
    matches!(op, 14 | 46 | 55 | 78 | 110 | 119)
}
pub fn reading(op: u32) -> bool {
    matches!(op, 55 | 118 | 119 | 162..=167)
}
pub fn returning(op: u32) -> bool {
    matches!(op,45|46|48|55|96..=110|112|118|119|162..=167)
}
pub fn two_sources(op: u32) -> bool {
    matches!(op, 14 | 16 | 46 | 48 | 76 | 78 | 80 | 108 | 110 | 112)
}
pub fn width(op: u32) -> usize {
    match op {
        30 | 160 | 162..=165 => 1,
        31 | 161 | 166 | 167 => 2,
        64..=119 => 8,
        _ => 4,
    }
}
pub fn result_words(op: u32) -> usize {
    if returning(op) {
        width(op).div_ceil(4) * if dual(op) { 2 } else { 1 }
    } else {
        0
    }
}
struct Answer {
    old: [u64; 2],
    data: [u64; 2],
    new: [u64; 2],
    result: Vec<u32>,
}
fn answer(op: u32, old: u64, data: u64, data1: u64, new: u64) -> Answer {
    let result = if returning(op) {
        if width(op) == 8 {
            vec![old as u32, (old >> 32) as u32]
        } else {
            vec![old as u32]
        }
    } else {
        vec![]
    };
    Answer {
        old: [old, 0],
        data: [data, data1],
        new: [new, 0],
        result,
    }
}
fn answers(op: u32) -> Vec<Answer> {
    if dual(op) {
        let old = [0x1234567887654321, 0xfedcba9876543210];
        let data = [0xaaaaaaaa55555555, 0x13579bdf2468ace0];
        let mut result = vec![];
        if returning(op) {
            for x in old {
                result.push(x as u32);
                if width(op) == 8 {
                    result.push((x >> 32) as u32);
                }
            }
        }
        return vec![Answer {
            old,
            data,
            new: if reading(op) { old } else { data },
            result,
        }];
    }
    if op >= 162 {
        // The old destination is 0xa5c381e7. Signed bytes extend only to 16 bits.
        return match op {
            162 => vec![(0x81, 0xa5c30081), (0x7f, 0xa5c3007f)],
            163 => vec![(0x81, 0x008181e7), (0x7f, 0x007f81e7)],
            164 => vec![(0x81, 0xa5c3ff81), (0x7f, 0xa5c3007f)],
            165 => vec![(0x81, 0xff8181e7), (0x7f, 0x007f81e7)],
            166 => vec![(0x8001, 0xa5c38001), (0x7fff, 0xa5c37fff)],
            167 => vec![(0x8001, 0x800181e7), (0x7fff, 0x7fff81e7)],
            _ => unreachable!(),
        }
        .into_iter()
        .map(|(old, result)| Answer {
            old: [old, 0],
            data: [0, 0],
            new: [old, 0],
            result: vec![result],
        })
        .collect();
    }
    let rows = match op {
        16 | 48 => vec![
            (0x87654321, 0x87654321, 0x12345678, 0x12345678),
            (0x87654321, 0x87654320, 0x12345678, 0x87654321),
        ],
        80 | 112 => vec![
            (
                0x1234567887654321,
                0x1234567887654321,
                0xfedcba9876543210,
                0xfedcba9876543210,
            ),
            (
                0x1234567887654321,
                0x1234567987654321,
                0xfedcba9876543210,
                0x1234567887654321,
            ),
            (
                0x1234567887654321,
                0x1234567887654320,
                0xfedcba9876543210,
                0x1234567887654321,
            ),
        ],
        30 => vec![(0x11, 0xa5c381e7, 0, 0xe7)],
        31 => vec![(0x2211, 0xa5c381e7, 0, 0x81e7)],
        160 => vec![(0x11, 0xa5c381e7, 0, 0xc3)],
        161 => vec![(0x2211, 0xa5c381e7, 0, 0xa5c3)],
        45 => vec![(0x87654321, 0x12345678, 0, 0x12345678)],
        77 | 109 => vec![(
            0x1234567887654321,
            0xfedcba9876543210,
            0,
            0xfedcba9876543210,
        )],
        118 => vec![(0xfedcba9876543210, 0, 0, 0xfedcba9876543210)],
        _ => match op % 32 {
            0 => vec![(u64::MAX, 1, 0, 0), (0xffffffff, 1, 0, 0x100000000)],
            1 => vec![(0, 1, 0, u64::MAX), (0x100000000, 1, 0, 0xffffffff)],
            2 => vec![
                (0x100000000, 1, 0, 0xffffffff00000001),
                (1, 0x100000000, 0, 0xffffffff),
            ],
            3 => vec![
                (0xffffffff, 0x100000001, 0, 0x100000000),
                (0x100000001, 0x100000001, 0, 0),
                (0x200000000, 0x100000001, 0, 0),
                (u64::MAX, u64::MAX, 0, 0),
            ],
            4 => vec![
                (0, 0x100000001, 0, 0x100000001),
                (0x200000000, 0x100000001, 0, 0x100000001),
                (0x100000001, 0x100000001, 0, 0x100000000),
                (0x100000000, 0x100000001, 0, 0xffffffff),
            ],
            5 => vec![
                (
                    0x8000000000000001,
                    0x7fffffffffffffff,
                    0,
                    0x8000000000000001,
                ),
                (
                    0x7fffffffffffffff,
                    0x8000000000000001,
                    0,
                    0x8000000000000001,
                ),
                (
                    0xffffffff00000000,
                    0xffffffff00000001,
                    0,
                    0xffffffff00000000,
                ),
            ],
            6 => vec![
                (
                    0x8000000000000001,
                    0x7fffffffffffffff,
                    0,
                    0x7fffffffffffffff,
                ),
                (
                    0x7fffffffffffffff,
                    0x8000000000000001,
                    0,
                    0x7fffffffffffffff,
                ),
                (
                    0xffffffff00000000,
                    0xffffffff00000001,
                    0,
                    0xffffffff00000001,
                ),
            ],
            7 => vec![
                (
                    0x8000000000000001,
                    0x7fffffffffffffff,
                    0,
                    0x7fffffffffffffff,
                ),
                (0x100000000, 0xffffffff, 0, 0xffffffff),
            ],
            8 => vec![
                (
                    0x8000000000000001,
                    0x7fffffffffffffff,
                    0,
                    0x8000000000000001,
                ),
                (0x100000000, 0xffffffff, 0, 0x100000000),
            ],
            9 => vec![(
                0xa5a5ffff12345678,
                0x5a5a0ff0ffff0000,
                0,
                0x00000ff012340000,
            )],
            10 => vec![(
                0xa5a5000012345678,
                0x5a5a0ff0ffff0000,
                0,
                0xffff0ff0ffff5678,
            )],
            11 => vec![(
                0xa5a5ffff12345678,
                0x5a5a0ff0ffff0000,
                0,
                0xfffff00fedcb5678,
            )],
            12 => vec![
                (
                    0xa5a5ffff12345678,
                    0x00ff00ff0000ffff,
                    0x5a005a0080000001,
                    0xff00ff0092340001,
                ),
                (0, 0, 0x8000000000000001, 0x8000000000000001),
                (u64::MAX, u64::MAX, 0, 0),
            ],
            _ => unreachable!("op={op}"),
        },
    };
    rows.into_iter()
        .map(|(old, data, data1, new)| answer(op, old, data, data1, new))
        .collect()
}
fn put(raw: &mut [u8], position: usize, value: u64, n: usize) {
    raw[position..position + n].copy_from_slice(&value.to_le_bytes()[..n]);
}
fn build(
    lanes: usize,
    op: u32,
    scenario: usize,
    (base, off0, off1): (u32, u32, u32),
    (data, data1, dst): (u32, u32, u32),
) -> Case {
    let a = answers(op).remove(scenario);
    let n = width(op);
    let words = n.div_ceil(4);
    let ret = result_words(op);
    let mut w = vec![];
    mov(&mut w, 2, base);
    if !reading(op) {
        for i in 0..words {
            mov(&mut w, data + i as u32, (a.data[0] >> (i * 32)) as u32);
        }
        if two_sources(op) {
            for i in 0..words {
                mov(&mut w, data1 + i as u32, (a.data[1] >> (i * 32)) as u32);
            }
        }
    }
    if op >= 162 {
        mov(&mut w, dst, 0xa5c381e7);
    }
    w.extend(ds(
        op,
        2,
        if reading(op) { 0 } else { data },
        if two_sources(op) { data1 } else { 0 },
        returning(op).then_some(dst),
        off0 | off1 << 8,
    ));
    // Rewrite the address and every nonpending source word after issue.
    mov(&mut w, 2, 48);
    if !reading(op) {
        for r in (data..data + words as u32).chain(if two_sources(op) {
            data1..data1 + words as u32
        } else {
            0..0
        }) {
            if !(dst..dst + ret as u32).contains(&r) {
                mov(&mut w, r, 0xdeadbeef);
            }
        }
    }
    w.push(LGKM);
    if returning(op) {
        mov(&mut w, 2, 0);
        for i in 0..ret {
            w.extend(ds(13, 2, dst + i as u32, 0, None, 32 + i as u32 * 4));
            w.push(LGKM);
        }
    }
    w.push(END);
    let scale = if dual(op) { n } else { 1 };
    let positions = [
        base as usize + off0 as usize * scale,
        base as usize + off1 as usize * scale,
    ];
    let count = if dual(op) { 2 } else { 1 };
    let mut input = input(lanes);
    for f in input.as_chunks_mut::<FRAME>().0 {
        let mut raw = words_bytes(f);
        for (i, &pos) in positions[..count].iter().enumerate() {
            put(&mut raw, pos, a.old[i], n);
        }
        for (d, b) in f.iter_mut().zip(raw.as_chunks::<4>().0) {
            *d = u32::from_le_bytes(*b);
        }
    }
    let mut expected = input.clone();
    for f in expected.as_chunks_mut::<FRAME>().0 {
        let mut raw = words_bytes(f);
        if !reading(op) {
            for (i, &pos) in positions[..count].iter().enumerate() {
                put(&mut raw, pos, a.new[i], n);
            }
        }
        for (d, b) in f.iter_mut().zip(raw.as_chunks::<4>().0) {
            *d = u32::from_le_bytes(*b);
        }
        if returning(op) {
            f[8..8 + ret].copy_from_slice(&a.result);
        }
    }
    Case {
        label: format!(
            "DS4 op={op} case={scenario} base={base} offsets={off0}/{off1} regs={data}/{data1}/{dst}"
        ),
        code: words_bytes(&w),
        input,
        expected,
    }
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut cases = vec![];
    for op in DS_OPS {
        let n = width(op) as u32;
        let last = 64 / n - 1;
        let locations = if dual(op) {
            vec![(0, 0, last), (0, last, 0), (n, 0, last - 1)]
        } else {
            vec![(0, 0, 0), (0, 64 - n, 0), (64 - n, 0, 0)]
        };
        for scenario in 0..answers(op).len() {
            for &location in &locations {
                cases.push(build(lanes, op, scenario, location, (254, 250, 252)));
            }
        }
    }
    cases
}
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut cases = vec![];
    for op in DS_OPS {
        let location = if dual(op) {
            (0, 1, 0)
        } else {
            (1, width(op) as u32 - 1, 0)
        };
        for dst in [3, 4, 7, 8] {
            cases.push(build(lanes, op, 0, location, (3, 7, dst)));
        }
    }
    cases
}
fn operands(op: u32) -> (u32, u32, Option<u32>) {
    (
        if reading(op) { 0 } else { 3 },
        if two_sources(op) { 7 } else { 0 },
        returning(op).then_some(12),
    )
}
fn prefix(op: u32) -> Vec<u32> {
    let mut w = vec![];
    for r in [3, 4, 7, 8] {
        mov(&mut w, r, 0x87654321);
    }
    if op >= 162 {
        mov(&mut w, 12, 0xa5c381e7);
    }
    w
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
        let (data, data1, dst) = operands(op);
        let good = ds(op, 2, data, data1, dst, if dual(op) { 256 } else { 0 });
        let prefix = prefix(op);
        let n = width(op);
        let words = n.div_ceil(4);
        let ret = result_words(op);
        for waits in [vec![], vec![VM], vec![VS], vec![VM, VS]] {
            let mut w = prefix.clone();
            w.extend(&good);
            w.extend(&waits);
            w.push(END);
            add(format!("DS4 waits op={op} {waits:x?}"), w);
        }
        for bit in [16, 17] {
            let mut w = prefix.clone();
            let mut bad = good.clone();
            bad[0] |= 1 << bit;
            w.extend(bad);
            w.extend([LGKM, END]);
            add(format!("DS4 reserved/GDS op={op} bit={bit}"), w);
        }
        if !dual(op) {
            let mut w = prefix.clone();
            let mut bad = good.clone();
            bad[0] |= 256;
            w.extend(bad);
            w.extend([LGKM, END]);
            add(format!("DS4 single offset1 op={op}"), w);
        }
        for field in [8, 16, 24] {
            if (field == 8 && reading(op))
                || (field == 16 && !two_sources(op))
                || (field == 24 && !returning(op))
            {
                let mut w = prefix.clone();
                let mut bad = good.clone();
                bad[1] |= 1 << field;
                w.extend(bad);
                w.extend([LGKM, END]);
                add(format!("DS4 unused field op={op} field={field}"), w);
            }
        }
        for address in [0, 1, 3, 255] {
            let mut w = prefix.clone();
            let mut bad = good.clone();
            bad[1] = (bad[1] & !255) | address;
            w.extend(bad);
            w.extend([LGKM, END]);
            add(format!("DS4 address register op={op} r={address}"), w);
        }
        let locations = if dual(op) {
            vec![
                (0, 0, 0),
                (0, 1, 1),
                (0, 0, 64 / n as u32),
                (0, 64 / n as u32, 0),
                (0, 255, 0),
                (0, 0, 255),
                (1, 0, 1),
                (64, 0, 1),
                (u32::MAX, 0, 1),
            ]
        } else {
            let mut v = vec![(64, 0, 0), (u32::MAX, 1, 0), (0, 64, 0), (63, 1, 0)];
            if n > 1 {
                v.extend([(0, 1, 0), (0, 64 - n as u32 + 1, 0)]);
            }
            v
        };
        for (base, a, b) in locations {
            let mut w = prefix.clone();
            mov(&mut w, 2, base);
            w.extend(ds(op, 2, data, data1, dst, a | b << 8));
            w.extend([LGKM, END]);
            add(
                format!("DS4 bounds/alignment/equal op={op} base={base} offsets={a}/{b}"),
                w,
            );
        }
        for field in [8, 16, 24] {
            if (field == 8 && reading(op))
                || (field == 16 && !two_sources(op))
                || (field == 24 && !returning(op))
            {
                continue;
            }
            let span = if field == 24 { ret } else { words };
            let mut registers = vec![0, 1, 2];
            if span > 1 {
                registers.push(257 - span as u32);
            }
            for r in registers {
                let mut w = prefix.clone();
                let mut bad = good.clone();
                bad[1] = (bad[1] & !(255 << field)) | r << field;
                w.extend(bad);
                w.extend([LGKM, END]);
                add(format!("DS4 register span op={op} field={field} r={r}"), w);
            }
        }
        for missing in if reading(op) {
            if op >= 162 { vec![12] } else { vec![] }
        } else {
            (3..3 + words as u32)
                .chain(if two_sources(op) {
                    7..7 + words as u32
                } else {
                    0..0
                })
                .collect()
        } {
            let mut w = vec![];
            for r in [3, 4, 7, 8, 12] {
                if r != missing {
                    mov(&mut w, r, 1);
                }
            }
            w.extend(&good);
            w.extend([LGKM, END]);
            add(
                format!("DS4 unready source/retained op={op} r={missing}"),
                w,
            );
        }
        for r in 12..12 + ret as u32 {
            for write in [false, true] {
                let mut w = prefix.clone();
                w.extend(&good);
                if write {
                    mov(&mut w, r, 0);
                } else {
                    copy(&mut w, 20, r);
                }
                w.extend([LGKM, END]);
                add(format!("DS4 pending result op={op} r={r} write={write}"), w);
            }
        }
        for next in [ds(13, 2, 3, 0, None, 0), ds(54, 2, 0, 0, Some(20), 0)] {
            let mut w = prefix.clone();
            w.extend(&good);
            w.extend(next);
            w.extend([LGKM, END]);
            add(format!("DS4 serialize op={op}"), w);
        }
        let mut w = prefix.clone();
        copy(&mut w, 2, 3);
        w.extend(&good);
        w.extend([LGKM, END]);
        add(format!("DS4 dynamic address op={op}"), w);
        for segment in [0, 1, 2] {
            for before in [false, true] {
                let mut w = prefix.clone();
                if before {
                    w.extend(memory(segment, 12, 20, 0));
                    wait(&mut w, segment, false);
                }
                w.extend(&good);
                w.push(LGKM);
                if !before {
                    w.extend(memory(segment, 12, 20, 0));
                    wait(&mut w, segment, false);
                }
                w.push(END);
                add(
                    format!("DS4 mixed op={op} segment={segment} before={before}"),
                    w,
                );
            }
        }
    }
    cases
}
