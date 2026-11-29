// SPDX-License-Identifier: GPL-3.0-or-later
// Independent synthetic programs and bit-by-bit expectations, AMD RDNA2
// guide 70648 §§3.9,12.3,13.1. No production decoding or arithmetic helpers.
#![allow(dead_code)]
pub fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}
pub fn sop(op: u32, d: u32, s: u32) -> u32 {
    0xbe800000 | d << 16 | op << 8 | s
}
pub fn mov(w: &mut Vec<u32>, d: u32, value: u32) {
    w.extend([sop(3, d, 255), value]);
}
pub fn vector(add: bool, wide: bool, d: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            if add { 0xd5286a00 } else { 0xd5010000 } | d,
            (256 + a) | ((256 + b) << 9) | (106 << 18),
        ]
    } else {
        vec![if add { 0x50000000 } else { 0x02000000 } | d << 17 | b << 9 | (256 + a)]
    }
}
pub fn finish(w: &mut Vec<u32>, output: u32) {
    w.extend([
        0xe0702000,
        0x80000000 | output << 8 | 0x10000,
        0xbbfd0000,
        0xbf810000,
    ]);
}
pub struct Case {
    pub label: String,
    pub wave64: bool,
    pub code: Vec<u8>,
    pub input: Vec<u32>,
    pub expected: Vec<u32>,
}
pub fn scalar_cases() -> Vec<Case> {
    let mut cases = vec![];
    for op in [44, 45, 57, 58, 70, 71] {
        let pair = matches!(op, 45 | 57 | 58);
        for wave64 in [false, true] {
            if op > 45 && pair != wave64 {
                continue;
            }
            let width = if wave64 { 64 } else { 32 };
            for (source, old) in [
                (0u64, 0u64),
                (u64::MAX, u64::MAX),
                (0, u64::MAX),
                (u64::MAX, 0),
                (0x80000001_00000018, 0x40000002_80000001),
                (0xaaaa5555_aaaa5555, 0xcccc3333_cccc3333),
            ] {
                let exec = if wave64 { old } else { old & 0xffffffff };
                let mut dest = 0u64;
                for bit in 0..if pair { 64 } else { 32 } {
                    if op <= 45 {
                        if source & (1 << bit) != 0 {
                            dest |= 1 << (bit / 4);
                        }
                    } else {
                        let a = source & (1 << bit) != 0;
                        let e = exec & (1 << bit) != 0;
                        if if matches!(op, 57 | 70) {
                            !a && e
                        } else {
                            a && !e
                        } {
                            dest |= 1 << bit;
                        }
                    }
                }
                let new_exec = if op <= 45 { exec } else { dest };
                for alias in [false, true] {
                    let d = if alias { 16 } else { 20 };
                    for output in 0..7 {
                        let mut w = vec![0x7e020280];
                        mov(&mut w, 16, source as u32);
                        mov(&mut w, 17, (source >> 32) as u32);
                        mov(&mut w, 21, 0x13579bdf);
                        mov(&mut w, 106, 0x12345678);
                        mov(&mut w, 107, 0xabcdef01);
                        mov(&mut w, 126, exec as u32);
                        mov(
                            &mut w,
                            127,
                            if wave64 {
                                (exec >> 32) as u32
                            } else {
                                0x98765432
                            },
                        );
                        w.push(sop(op, d, 16));
                        w.push(0x7e020281);
                        w.extend([sop(3, 24, 128), sop(5, 24, 129)]); // SCC snapshot, preserving flag
                        w.extend([
                            sop(3, 26, 126),
                            sop(3, 27, 127),
                            sop(3, 126, 193),
                            sop(3, 127, 193),
                        ]);
                        let scalar = match output {
                            0 => Some(d),
                            1 => Some(d + 1),
                            2 => Some(24),
                            3 => Some(26),
                            4 => Some(27),
                            5 => Some(106),
                            _ => None,
                        };
                        if let Some(s) = scalar {
                            w.push(0x7e020200 | s);
                        }
                        finish(&mut w, 1);
                        let expected = (0..width)
                            .map(|lane| match output {
                                0 => dest as u32,
                                1 => {
                                    if pair {
                                        (dest >> 32) as u32
                                    } else if alias {
                                        (source >> 32) as u32
                                    } else {
                                        0x13579bdf
                                    }
                                }
                                2 => u32::from(dest != 0),
                                3 => new_exec as u32,
                                4 => {
                                    if wave64 {
                                        (new_exec >> 32) as u32
                                    } else {
                                        0x98765432
                                    }
                                }
                                5 => 0x12345678,
                                _ => ((new_exec >> lane) & 1) as u32,
                            })
                            .collect();
                        cases.push(Case{label:format!("scalar op={op} wave64={wave64} source={source:x} exec={exec:x} alias={alias} out={output}"),wave64,code:bytes(&w),input:vec![0;width],expected});
                    }
                }
            }
        }
    }
    cases
}
pub fn vector_cases() -> Vec<Case> {
    let mut cases = vec![];
    for wave64 in [false, true] {
        let width = if wave64 { 64 } else { 32 };
        for add in [false, true] {
            for wide in [false, true] {
                for (exec, vcc, y) in [
                    (u64::MAX, 0, 0),
                    (u64::MAX, u64::MAX, 1),
                    (0, u64::MAX, u32::MAX),
                    (0x80000001_40000002, 0x40000002_80000001, u32::MAX),
                    (u64::MAX, 0x80000001_80000001, u32::MAX),
                ] {
                    for d in [1, 2, 3] {
                        for flag in [false, true] {
                            let exec = if wave64 { exec } else { exec & 0xffffffff };
                            let input: Vec<u32> = (0..width)
                                .map(|i| [0, 1, u32::MAX, 0xfffffffe, 0x80000000][i % 5])
                                .collect();
                            // Independent per-bit full adder rather than production ulong arithmetic.
                            let mut mask = 0u64;
                            let mut values = vec![];
                            for (lane, &x) in input.iter().enumerate() {
                                let active = exec & (1 << lane) != 0;
                                let incoming = vcc & (1 << lane) != 0;
                                let mut carry = incoming;
                                let mut result = 0u32;
                                for bit in 0..32 {
                                    let a = x & (1 << bit) != 0;
                                    let b = y & (1 << bit) != 0;
                                    if a ^ b ^ carry {
                                        result |= 1 << bit;
                                    }
                                    carry = (a && b) || ((a ^ b) && carry);
                                }
                                if carry && active {
                                    mask |= 1 << lane;
                                }
                                values.push(if !active {
                                    match d {
                                        1 => x,
                                        2 => y,
                                        _ => 0xa55a1234,
                                    }
                                } else if add {
                                    result
                                } else if incoming {
                                    y
                                } else {
                                    x
                                });
                            }
                            if !add {
                                mask = vcc;
                            }
                            for output in 0..6 {
                                if output == 2 && !wave64 && add {
                                    continue;
                                }
                                let mut w = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
                                w.extend([0x7e0402ff, y, 0x7e0602ff, 0xa55a1234]);
                                mov(&mut w, 106, vcc as u32);
                                mov(&mut w, 107, (vcc >> 32) as u32);
                                mov(&mut w, 126, exec as u32);
                                mov(&mut w, 127, (exec >> 32) as u32);
                                w.push(if flag { 0xbf068080 } else { 0xbf068180 });
                                w.extend(vector(add, wide, d, 1, 2));
                                w.extend([
                                    sop(3, 24, 128),
                                    sop(5, 24, 129),
                                    sop(3, 26, 126),
                                    sop(3, 27, 127),
                                    sop(3, 126, 193),
                                    sop(3, 127, 193),
                                ]);
                                let r = match output {
                                    0 => d,
                                    _ => 4,
                                };
                                if output > 0 {
                                    w.push(
                                        0x7e080200
                                            | match output {
                                                1 => 106,
                                                2 => 107,
                                                3 => 24,
                                                4 => 26,
                                                _ => 27,
                                            },
                                    );
                                }
                                finish(&mut w, r);
                                let expected = if output == 0 {
                                    values.clone()
                                } else {
                                    vec![
                                        match output {
                                            1 => mask as u32,
                                            2 => (mask >> 32) as u32,
                                            3 => u32::from(flag),
                                            4 => exec as u32,
                                            _ => (exec >> 32) as u32,
                                        };
                                        width
                                    ]
                                };
                                cases.push(Case{label:format!("vector add={add} wide={wide} wave64={wave64} exec={exec:x} vcc={vcc:x} y={y:x} dst={d} scc={flag} out={output}"),wave64,code:bytes(&w),input:input.clone(),expected});
                            }
                        }
                    }
                }
            }
        }
    }
    cases
}
// Admission failures are data-independent; all use otherwise complete programs.
pub fn negative_cases() -> Vec<(String, bool, Vec<u8>)> {
    let mut out = vec![];
    let tail = |mut w: Vec<u32>| {
        w.extend([sop(3, 126, 193), sop(3, 127, 193), 0x7e080280]);
        finish(&mut w, 4);
        bytes(&w)
    };
    for wave64 in [false, true] {
        for add in [false, true] {
            for wide in [false, true] {
                let base = vec![0x7e020281, 0x7e040281, 0x7e060280];
                for fault in 0..8 {
                    let mut w = base.clone();
                    if fault != 0 {
                        mov(&mut w, 106, 1);
                    }
                    if fault != 1 || !wave64 {
                        mov(&mut w, 107, 1);
                    }
                    if fault == 1 && !wave64 {
                        continue;
                    }
                    match fault {
                        2 => {
                            w.extend([0x7d8a0501]);
                        } // runtime compare into VCC
                        3 => {
                            w.extend([0x7dba0501]);
                        } // runtime CMPX into EXEC
                        4 => {
                            w.extend([0xe0302000, 0x80000100]);
                        } // pending source v1
                        5 => {
                            w.extend([sop(3, 126, 129)]);
                        } // partial EXEC, uninitialized destination
                        6 => {
                            w.extend([0xe0302000, 0x80000300]);
                        } // pending destination v3
                        7 => {
                            w.extend(vector(true, wide, 3, 1, 2));
                        } // runtime carry-in consumer
                        _ => {}
                    }
                    w.extend(vector(add, wide, if fault == 5 { 5 } else { 3 }, 1, 2));
                    out.push((
                        format!("vector {add} {wide} {wave64} fault={fault}"),
                        wave64,
                        tail(w),
                    ));
                }
                for (d, a, b) in [(0, 1, 2), (3, 0, 2), (3, 1, 0), (3, 8, 2), (3, 1, 8)] {
                    let mut w = base.clone();
                    mov(&mut w, 106, 0);
                    mov(&mut w, 107, 0);
                    w.extend(vector(add, wide, d, a, b));
                    out.push((format!("vector unready {d} {a} {b}"), wave64, tail(w)));
                }
            }
        }
        for op in [44, 45, 57, 58, 70, 71] {
            let pair = matches!(op, 45 | 57 | 58);
            if op > 45 && pair != wave64 {
                for skip in [false, true] {
                    let mut w = vec![];
                    mov(&mut w, 16, 0);
                    mov(&mut w, 17, 0);
                    if skip {
                        w.push(0xbf820001);
                    }
                    w.push(sop(op, 20, 16));
                    out.push((format!("width {op} skip={skip}"), wave64, tail(w)));
                }
                continue;
            }
            for fault in 0..if pair { 3 } else { 2 } {
                let mut w = vec![];
                if fault == 1 {
                    w.extend([0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e200501]);
                    mov(&mut w, 17, 0);
                }
                if fault == 2 {
                    mov(&mut w, 16, 0);
                }
                w.push(sop(op, 20, 16));
                out.push((
                    format!("scalar unknown/dynamic {op} fault={fault}"),
                    wave64,
                    tail(w),
                ));
            }
        }
    }
    out
}
pub const NAMES: [&str; 10] = [
    "s_quadmask_b32",
    "s_quadmask_b64",
    "s_andn1_wrexec_b64",
    "s_andn2_wrexec_b64",
    "s_andn1_wrexec_b32",
    "s_andn2_wrexec_b32",
    "v_cndmask_b32_e32",
    "v_cndmask_b32_e64",
    "v_add_co_ci_u32_e32",
    "v_add_co_ci_u32_e64",
];

pub fn partial_cases() -> Vec<Case> {
    let mut cases = vec![];
    for n in 0..10 {
        let add = n >= 4;
        let wide = if n < 8 { (n / 2) % 2 != 0 } else { n == 9 };
        let output = if n < 8 { n % 2 } else { 1 };
        let exec = match n {
            8 => 0x80001005u32,
            9 => 0,
            _ => u32::MAX,
        };
        let vcc = 0xfffff555u32;
        let input: Vec<u32> = (0..13)
            .map(|i| [0, 1, u32::MAX, 0xfffffffe][i % 4])
            .collect();
        let mut mask = 0u32;
        let mut values = vec![];
        for (lane, &a) in input.iter().enumerate() {
            let active = exec & (1 << lane) != 0;
            let mut carry = vcc & (1 << lane) != 0;
            let select = carry;
            let mut sum = 0u32;
            // Full adder with B=all ones; evaluates only the thirteen present lanes.
            for bit in 0..32 {
                let x = a & (1 << bit) != 0;
                if x ^ true ^ carry {
                    sum |= 1 << bit;
                }
                carry = x || carry;
            }
            if active && carry {
                mask |= 1 << lane;
            }
            values.push(if !active {
                0xa55a1234
            } else if add {
                sum
            } else if select {
                u32::MAX
            } else {
                a
            });
        }
        if !add {
            mask = vcc;
        }
        let mut w = vec![
            0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0402c1, 0x7e0602ff, 0xa55a1234,
        ];
        mov(&mut w, 106, vcc);
        mov(&mut w, 126, exec);
        w.extend(vector(add, wide, 3, 1, 2));
        w.push(sop(3, 126, 193));
        if output == 1 {
            w.push(0x7e06026a);
        }
        finish(&mut w, 3);
        cases.push(Case {
            label: format!("partial13 add={add} wide={wide} exec={exec:x} output={output}"),
            wave64: false,
            code: bytes(&w),
            input,
            expected: if output == 0 { values } else { vec![mask; 13] },
        });
    }
    cases
}
