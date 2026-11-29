// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-owned raw encodings and byte-array expectations from AMD RDNA2 §§9,12.18.
#![allow(dead_code)]
pub const VM: u32 = 0xbf8c3f70;
pub const VM_ALT: u32 = 0xbc7d0000;
pub const LGKM: u32 = 0xbf8cc07f;
pub const VS: u32 = 0xbbfd0000;
pub const END: u32 = 0xbf810000;
pub const FRAME: usize = 24;
#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub segment: u32,
    pub op: u32,
    pub bytes: usize,
    pub store: bool,
    pub signed: bool,
    pub half: Option<bool>,
}
pub fn forms() -> Vec<Form> {
    // (opcode, bytes, store, sign extend, selected 16-bit half).
    let rows = [
        (8, 1, false, false, None),
        (9, 1, false, true, None),
        (10, 2, false, false, None),
        (11, 2, false, true, None),
        (12, 4, false, false, None),
        (13, 8, false, false, None),
        (14, 16, false, false, None),
        (15, 12, false, false, None),
        (24, 1, true, false, None),
        (25, 1, true, false, Some(true)),
        (26, 2, true, false, None),
        (27, 2, true, false, Some(true)),
        (28, 4, true, false, None),
        (29, 8, true, false, None),
        (30, 16, true, false, None),
        (31, 12, true, false, None),
        (32, 1, false, false, Some(false)),
        (33, 1, false, false, Some(true)),
        (34, 1, false, true, Some(false)),
        (35, 1, false, true, Some(true)),
        (36, 2, false, false, Some(false)),
        (37, 2, false, false, Some(true)),
    ];
    [0, 2, 1]
        .into_iter()
        .flat_map(|segment| {
            rows.into_iter()
                .filter_map(move |(op, bytes, store, signed, half)| {
                    (segment != 1 || (8..=13).contains(&op)).then_some(Form {
                        segment,
                        op,
                        bytes,
                        store,
                        signed,
                        half,
                    })
                })
        })
        .collect()
}
pub fn words_bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
pub fn memory(segment: u32, op: u32, data: u32, offset: i16) -> Vec<u32> {
    let store = (24..=31).contains(&op);
    vec![
        0xdc000000 | segment << 14 | op << 18 | (u32::from(offset as u16) & 4095),
        0x007d0000 | if segment == 1 { 2 } else { 0 } | if store { data << 8 } else { data << 24 },
    ]
}
pub fn mov(w: &mut Vec<u32>, dst: u32, value: u32) {
    w.extend([0x7e0002ff | dst << 17, value]);
}
pub fn copy(w: &mut Vec<u32>, dst: u32, src: u32) {
    w.push(0x7e000300 | dst << 17 | src);
}
pub fn wait(w: &mut Vec<u32>, segment: u32, store: bool) {
    w.push(if store { VS } else { VM });
    if segment == 0 {
        w.push(LGKM);
    }
}
pub fn input(lanes: usize) -> Vec<u32> {
    (0..lanes * FRAME)
        .map(|i| 0x80ff7f81u32.wrapping_add((i as u32).wrapping_mul(0x01030709)))
        .collect()
}
pub struct Case {
    pub label: String,
    pub code: Vec<u8>,
    pub input: Vec<u32>,
    pub expected: Vec<u32>,
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut cases = vec![];
    for f in forms() {
        let window = if f.segment == 1 { 32 } else { 64 };
        for offset in [0, window - f.bytes] {
            let data = 256 - f.bytes.div_ceil(4).max(1);
            let mut w = vec![];
            for i in 0..f.bytes.div_ceil(4).max(1) {
                mov(
                    &mut w,
                    (data + i) as u32,
                    0xa5c381e7u32.wrapping_add(i as u32),
                );
            }
            w.extend(memory(f.segment, f.op, data as u32, offset as i16));
            wait(&mut w, f.segment, f.store);
            if !f.store {
                // Expose every returned word through the shared global window.
                let n = f.bytes.div_ceil(4);
                let store_op = [28, 29, 31, 30][n - 1];
                w.extend(memory(2, store_op, data as u32, 0));
                wait(&mut w, 2, true);
            }
            w.push(END);
            let input = input(lanes);
            let mut expected = input.clone();
            for lane in 0..lanes {
                let start = lane * FRAME;
                let mut raw = words_bytes(&input[start..start + FRAME]);
                let address = offset + if f.segment == 1 { 64 } else { 0 };
                if f.store {
                    let mut source = vec![];
                    for i in 0..f.bytes.div_ceil(4) {
                        source.extend(0xa5c381e7u32.wrapping_add(i as u32).to_le_bytes());
                    }
                    let shift = if f.half == Some(true) { 2 } else { 0 };
                    raw[address..address + f.bytes]
                        .copy_from_slice(&source[shift..shift + f.bytes]);
                } else {
                    let loaded = raw[address..address + f.bytes].to_vec();
                    let values = if f.bytes >= 4 {
                        loaded
                    } else {
                        let mut value = if f.bytes == 1 {
                            u32::from(loaded[0])
                        } else {
                            u32::from(u16::from_le_bytes([loaded[0], loaded[1]]))
                        };
                        if f.signed {
                            value = if f.bytes == 1 {
                                (loaded[0] as i8 as i32) as u32
                            } else {
                                (value as i16 as i32) as u32
                            };
                        }
                        if let Some(high) = f.half {
                            value = if high {
                                (0xa5c381e7 & 65535) | ((value & 65535) << 16)
                            } else {
                                (0xa5c381e7 & 0xffff0000) | (value & 65535)
                            };
                        }
                        value.to_le_bytes().to_vec()
                    };
                    raw[..values.len()].copy_from_slice(&values);
                }
                for (i, b) in raw.as_chunks::<4>().0.iter().enumerate() {
                    expected[start + i] = u32::from_le_bytes(*b);
                }
            }
            cases.push(Case {
                label: format!("{f:?} offset={offset} lanes={lanes}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    cases
}

/// Shared successes; expectations are literal frame edits, not interpreter output.
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut result = Vec::new();
    for segment in [0, 2] {
        let mut w = vec![];
        mov(&mut w, 3, 0x11223344);
        w.extend(memory(segment, 28, 3, 0));
        mov(&mut w, 3, 0xaabbccdd);
        wait(&mut w, segment, true);
        w.extend(memory(2 - segment, 12, 4, 0));
        wait(&mut w, 2 - segment, false);
        w.extend(memory(2, 28, 4, 4));
        w.extend([VS, END]);
        let input = input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<FRAME>().0.iter_mut() {
            f[0] = 0x11223344;
            f[1] = 0x11223344;
        }
        result.push(Case {
            label: format!("source capture and flat/global alias segment={segment}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    let mut w = vec![];
    mov(&mut w, 2, 8);
    copy(&mut w, 5, 2);
    w.extend(memory(1, 9, 3, -7));
    w.push(VM_ALT);
    w.extend(memory(2, 28, 3, 0));
    w.push(VS);
    mov(&mut w, 4, 0x12345678);
    w.extend(memory(0, 35, 4, 0));
    w.extend([LGKM, VM]);
    w.extend(memory(2, 28, 4, 4));
    w.push(VS);
    w.extend(memory(2, 28, 5, 8));
    w.extend([VS, END]);
    let mut input = input(lanes);
    for f in input.as_chunks_mut::<FRAME>().0.iter_mut() {
        f[16] = 0x11228033;
    }
    let mut expected = input.clone();
    for f in expected.as_chunks_mut::<FRAME>().0.iter_mut() {
        f[0] = 0xffffff80;
        f[1] = 0xff805678;
        f[2] = 8;
    }
    result.push(Case {
        label: "constant scratch offset, v2 data copy and signed D16 retention".into(),
        code: words_bytes(&w),
        input,
        expected,
    });
    result
}
/// Rejection cases use the default Wave32/partial launch contract.
/// Consumers must not attempt native dispatch for these programs.
pub struct NegativeCase {
    pub label: String,
    pub code: Vec<u8>,
    pub input: Vec<u32>,
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut result = Vec::new();
    let mut add = |label: String, w: Vec<u32>| {
        result.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: input(1),
        })
    };
    for f in forms() {
        let mut prefix = vec![];
        for d in 3..7 {
            mov(&mut prefix, d, 0x12345678);
        }
        prefix.extend(memory(f.segment, f.op, 3, 0));
        for waits in [vec![], vec![if f.store { VM } else { VS }], vec![LGKM]] {
            let mut w = prefix.clone();
            w.extend(&waits);
            w.push(END);
            add(format!("missing/wrong wait {f:?} {waits:x?}"), w);
        }
        if f.segment == 0 {
            let mut w = prefix.clone();
            w.extend([if f.store { VS } else { VM }, END]);
            add(format!("missing flat LGKM {f:?}"), w);
        }
        let mut w = prefix.clone();
        w.extend(memory(2, 12, 10, 0));
        w.extend([VM, VS, LGKM, END]);
        add(format!("second memory pending {f:?}"), w);
        if !f.store {
            for i in 0..f.bytes.div_ceil(4) {
                for write in [false, true] {
                    let mut w = prefix.clone();
                    if write {
                        mov(&mut w, 3 + i as u32, 1);
                    } else {
                        copy(&mut w, 10, 3 + i as u32);
                    }
                    wait(&mut w, f.segment, false);
                    w.push(END);
                    add(format!("pending word={i} overwrite={write} {f:?}"), w);
                }
            }
        }
        let limit = if f.segment == 1 { 32 } else { 64 };
        for offset in [limit - f.bytes + 1, limit, 4095] {
            let mut w = vec![];
            for d in 3..7 {
                mov(&mut w, d, 0);
            }
            w.extend(memory(f.segment, f.op, 3, offset as i16));
            wait(&mut w, f.segment, f.store);
            w.push(END);
            add(format!("bounds offset={offset} {f:?}"), w);
        }
        if f.bytes > 1 {
            let mut w = vec![];
            for d in 3..7 {
                mov(&mut w, d, 0);
            }
            w.extend(memory(f.segment, f.op, 3, 1));
            wait(&mut w, f.segment, f.store);
            w.push(END);
            add(format!("unaligned {f:?}"), w);
        }
        for d in [0, 1, 2] {
            let mut w = memory(f.segment, f.op, d, 0);
            wait(&mut w, f.segment, f.store);
            w.push(END);
            add(format!("reserved data v{d} {f:?}"), w);
        }
        if f.bytes > 4 {
            let mut w = memory(f.segment, f.op, 255, 0);
            wait(&mut w, f.segment, f.store);
            w.push(END);
            add(format!("register overflow {f:?}"), w);
        }
        if f.segment == 0 {
            let mut w = memory(0, f.op, 3, 0);
            w[0] |= 1 << 11;
            wait(&mut w, 0, f.store);
            w.push(END);
            add(format!("flat reserved bit11 {f:?}"), w);
        }
    }
    for (dst, src) in [(0, 128), (1, 128), (3, 256), (3, 257), (2, 259), (3, 8)] {
        let mut w = vec![];
        mov(&mut w, 3, 7);
        w.push(0x7e000200 | dst << 17 | src);
        w.extend(memory(2, 12, 4, 0));
        w.extend([VM, END]);
        add(format!("reserved/invalid MOV dst={dst} src={src}"), w);
    }
    let mut aliases = vec![("e64 MOV".to_string(), vec![0xd5810003, 0x02010104])];
    for op in [66, 67, 68, 72, 101, 104] {
        aliases.push((
            format!("relative e32 op={op}"),
            vec![0x7e000000 | 3 << 17 | op << 9 | 260],
        ));
    }
    for op in [450, 451, 452, 456] {
        aliases.push((
            format!("relative e64 op={op}"),
            vec![0xd4000000 | op << 16 | 3, 0x02010104],
        ));
    }
    for (label, alias) in aliases {
        let mut w = vec![];
        mov(&mut w, 4, 7);
        w.extend(alias);
        w.extend(memory(2, 12, 5, 0));
        w.extend([VM, END]);
        add(label, w);
    }
    let mut w = vec![];
    mov(&mut w, 2, u32::MAX);
    w.extend(memory(1, 8, 3, 1));
    w.extend([VM, END]);
    add("scratch address overflow".into(), w);
    let mut good = memory(2, 12, 3, 0);
    good.extend([VM, END]);
    for n in [0, 1, 23, 25, 4096, 4104] {
        result.push(NegativeCase {
            label: format!("bad frame words={n}"),
            code: words_bytes(&good),
            input: vec![0; n],
        });
    }
    result
}
