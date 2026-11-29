// SPDX-License-Identifier: GPL-3.0-or-later
// Original bit-serial oracle from public AMD RDNA2 guide 70648 §§3.9,13.1,13.3.
// SUBREV follows the documented reversed subtraction order. The guide's copied
// CI carry formula conflicts with that order; underflow is derived per bit here.
#![allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub name: &'static str,
    pub opcode: u32,
    pub wide: bool,
    pub ci: bool,
    pub reverse: bool,
    pub add: bool,
}
pub const FORMS: [Form; 7] = [
    Form {
        name: "v_sub_co_ci_u32_e32",
        opcode: 41,
        wide: false,
        ci: true,
        reverse: false,
        add: false,
    },
    Form {
        name: "v_sub_co_ci_u32_e64",
        opcode: 297,
        wide: true,
        ci: true,
        reverse: false,
        add: false,
    },
    Form {
        name: "v_subrev_co_ci_u32_e32",
        opcode: 42,
        wide: false,
        ci: true,
        reverse: true,
        add: false,
    },
    Form {
        name: "v_subrev_co_ci_u32_e64",
        opcode: 298,
        wide: true,
        ci: true,
        reverse: true,
        add: false,
    },
    Form {
        name: "v_add_co_u32",
        opcode: 783,
        wide: true,
        ci: false,
        reverse: false,
        add: true,
    },
    Form {
        name: "v_sub_co_u32",
        opcode: 784,
        wide: true,
        ci: false,
        reverse: false,
        add: false,
    },
    Form {
        name: "v_subrev_co_u32",
        opcode: 793,
        wide: true,
        ci: false,
        reverse: true,
        add: false,
    },
];
pub fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
pub fn encoding(f: Form, d: u32, a: u32, b: u32) -> Vec<u32> {
    if f.wide {
        vec![
            0xd4006a00 | (f.opcode << 16) | d,
            (256 + a) | ((256 + b) << 9) | ((if f.ci { 106 } else { 128 }) << 18),
        ]
    } else {
        vec![(f.opcode << 25) | (d << 17) | (b << 9) | (256 + a)]
    }
}
pub fn mov(w: &mut Vec<u32>, r: u32, v: u32) {
    w.extend([0xbe8003ff | (r << 16), v]);
}
pub fn finish(w: &mut Vec<u32>, r: u32) {
    w.extend([0xe0702000, 0x80010000 | (r << 8), 0xbbfd0000, 0xbf810000]);
}
// Full adder/subtractor truth tables applied one bit at a time, never a widened
// arithmetic expression or a production semantic helper.
pub fn ripple(add: bool, a: u32, b: u32, incoming: bool) -> (u32, bool) {
    let mut out = 0;
    let mut carry = incoming;
    for bit in 0..32 {
        let x = a & (1 << bit) != 0;
        let y = b & (1 << bit) != 0;
        if x ^ y ^ carry {
            out |= 1 << bit;
        }
        carry = if add {
            (x && y) || ((x ^ y) && carry)
        } else {
            (!x && y) || (!(x ^ y) && carry)
        };
    }
    (out, carry)
}
pub fn value(f: Form, a: u32, b: u32, carry: bool) -> (u32, bool) {
    let (a, b) = if f.reverse { (b, a) } else { (a, b) };
    ripple(f.add, a, b, f.ci && carry)
}
pub struct Case {
    pub label: String,
    pub form: usize,
    pub wave64: bool,
    pub partial: bool,
    pub code: Vec<u8>,
    pub input: Vec<u32>,
    pub expected: Vec<u32>,
}
fn one_case(
    form: usize,
    wave64: bool,
    partial: bool,
    profile: usize,
    d: u32,
    output: usize,
) -> Case {
    let f = FORMS[form];
    let lanes = if partial {
        13
    } else if wave64 {
        64
    } else {
        32
    };
    let input: Vec<u32> = (0..lanes)
        .map(|i| [u32::MAX, 0, 1, 0xfffffffe, 0x80000000, 0x7fffffff][i % 6])
        .collect();
    let y = [0, 1, u32::MAX, u32::MAX, 1, 0x80000000][profile];
    let exec = [
        u64::MAX,
        u64::MAX,
        u64::MAX,
        0x80001005_40001003,
        0,
        u64::MAX,
    ][profile];
    let exec = if wave64 { exec } else { exec & 0xffffffff };
    let incoming = [
        0,
        u64::MAX,
        u64::MAX,
        0x40000002_80000001,
        u64::MAX,
        0x80000001_55555555,
    ][profile];
    let flag = profile.is_multiple_of(2);
    let mut mask = 0u64;
    let mut values = vec![];
    for (lane, &x) in input.iter().enumerate() {
        let (result, carry) = value(f, x, y, incoming & (1 << lane) != 0);
        let active = exec & (1 << lane) != 0;
        if carry && active {
            mask |= 1 << lane;
        }
        values.push(if active {
            result
        } else {
            match d {
                1 => x,
                2 => y,
                _ => 0xa55a1234,
            }
        });
    }
    let mut w = vec![
        0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0402ff, y, 0x7e0602ff, 0xa55a1234,
    ];
    // Non-CI overwrites unknown or runtime VCC. In particular no initialization
    // at all in profile zero, and an actual lane-derived mask in profile one.
    if f.ci || profile >= 2 {
        mov(&mut w, 106, incoming as u32);
        mov(&mut w, 107, (incoming >> 32) as u32);
    } else if profile == 1 {
        w.push(0x7d8a0501);
    }
    mov(&mut w, 126, exec as u32);
    mov(
        &mut w,
        127,
        if wave64 {
            (exec >> 32) as u32
        } else {
            0xdeadbeef
        },
    );
    w.push(if flag { 0xbf068080 } else { 0xbf068180 });
    w.extend(encoding(f, d, 1, 2));
    // Snapshot preserved SCC and EXEC, then restore EXEC for output.
    w.extend([
        0xbe980380, 0xbe980581, 0xbe9a037e, 0xbe9b037f, 0xbefe03c1, 0xbeff03c1,
    ]);
    let r = if output == 0 { d } else { 4 };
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
        values
    } else {
        vec![
            match output {
                1 => mask as u32,
                2 => (mask >> 32) as u32,
                3 => u32::from(flag),
                4 => exec as u32,
                _ =>
                    if wave64 {
                        (exec >> 32) as u32
                    } else {
                        0xdeadbeef
                    },
            };
            lanes
        ]
    };
    Case {
        label: format!(
            "{} wave64={wave64} partial={partial} profile={profile} dst={d} out={output}",
            f.name
        ),
        form,
        wave64,
        partial,
        code: bytes(&w),
        input,
        expected,
    }
}
pub fn full_cases() -> Vec<Case> {
    let mut cases = vec![];
    for f in 0..7 {
        for wave64 in [false, true] {
            for profile in 0..6 {
                for d in [1, 2, 3] {
                    for output in 0..6 {
                        if !wave64 && output == 2 {
                            continue;
                        }
                        cases.push(one_case(f, wave64, false, profile, d, output));
                    }
                }
            }
        }
    }
    cases
}
pub fn partial_cases() -> Vec<Case> {
    let mut cases = vec![];
    for f in 0..7 {
        for profile in 0..6 {
            for dst in [1, 2, 3] {
                for output in [0, 1, 3, 4, 5] {
                    cases.push(one_case(f, false, true, profile, dst, output));
                }
            }
        }
    }
    cases
}
pub fn edge_cases() -> Vec<Case> {
    let mut out = vec![];
    for (form, f) in FORMS.into_iter().enumerate() {
        for wave64 in [false, true] {
            for output in [0, 1] {
                let lanes = if wave64 { 64 } else { 32 };
                let input: Vec<u32> = (0..lanes)
                    .map(|i| [0, 1, u32::MAX, 0x80000000][i % 4])
                    .collect();
                let incoming = 0xaaaaaaaa_55555555u64;
                let mut values = vec![];
                let mut mask = 0u64;
                for (lane, &x) in input.iter().enumerate() {
                    let (v, c) = value(f, x, x, incoming & (1 << lane) != 0);
                    values.push(v);
                    if c {
                        mask |= 1 << lane;
                    }
                }
                let mut w = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
                if f.ci {
                    mov(&mut w, 106, incoming as u32);
                    mov(&mut w, 107, (incoming >> 32) as u32);
                }
                w.extend(encoding(f, 1, 1, 1));
                if output == 1 {
                    w.push(0x7e02026a);
                }
                finish(&mut w, 1);
                out.push(Case {
                    label: format!(
                        "{} all sources/destination v1 wave64={wave64} out={output}",
                        f.name
                    ),
                    form,
                    wave64,
                    partial: false,
                    code: bytes(&w),
                    input,
                    expected: if output == 0 {
                        values
                    } else {
                        vec![mask as u32; lanes]
                    },
                });
            }
        }
        for exec in [0, u32::MAX] {
            let mut w = vec![0x7e020281, 0x7e040281, 0x7e060280];
            mov(&mut w, 106, 1);
            mov(&mut w, 107, 0xaaaaaaaa);
            mov(&mut w, 126, exec);
            w.extend(encoding(f, 3, 1, 2));
            w.push(0xbefe03c1);
            mov(&mut w, 107, 0x12345678);
            w.push(0x7e02026b);
            finish(&mut w, 1);
            out.push(Case {
                label: format!(
                    "{} explicit Wave32 VCC_HI reinitialization exec={exec:x}",
                    f.name
                ),
                form,
                wave64: false,
                partial: false,
                code: bytes(&w),
                input: vec![0; 32],
                expected: vec![0x12345678; 32],
            });
        }
    }
    out
}
pub fn negative_cases() -> Vec<(String, bool, Vec<u8>)> {
    let mut cases = vec![];
    for f in FORMS {
        for wave64 in [false, true] {
            for fault in 0..13 {
                if matches!(fault, 0..=2) && !f.ci {
                    continue;
                }
                if fault == 1 && !wave64 {
                    continue;
                }
                if fault == 10 && wave64 {
                    continue;
                }
                let mut w = vec![0x7e020281, 0x7e040281, 0x7e060280];
                if fault != 0 {
                    mov(&mut w, 106, 1);
                }
                if fault != 1 {
                    mov(&mut w, 107, 0xabcdef01);
                }
                let (mut d, mut a, mut b) = (3, 1, 2);
                match fault {
                    2 => w.push(0x7d8a0501), // runtime VCC CI is outside the static contract
                    3 => w.push(0x7dba0501), // runtime EXEC, including no-CI forms
                    4 => w.extend([0xe0302000, 0x80000100]),
                    5 => w.extend([0xe0302000, 0x80000300]),
                    6 => {
                        mov(&mut w, 126, 1);
                        d = 8;
                    }
                    7 => d = 0,
                    8 => a = 8,
                    9 => b = 8,
                    11 => a = 0,
                    12 => b = 0,
                    _ => {}
                }
                w.extend(encoding(f, d, a, b));
                w.extend([0xbefe03c1, 0xbeff03c1]);
                if fault == 10 {
                    w.push(0x7e08026b);
                } else {
                    w.push(0x7e080280);
                }
                finish(&mut w, 4);
                cases.push((
                    format!("{} wave64={wave64} fault={fault}", f.name),
                    wave64,
                    bytes(&w),
                ));
            }
            if f.ci && wave64 {
                for reset in [106, 107] {
                    let mut w = vec![0x7e020281, 0x7e040281, 0x7e060280, 0x7d8a0501];
                    mov(&mut w, reset, 0);
                    w.extend(encoding(f, 3, 1, 2));
                    finish(&mut w, 3);
                    cases.push((
                        format!("{} runtime CI half with reset={reset}", f.name),
                        wave64,
                        bytes(&w),
                    ));
                }
            }
            // Empty EXEC still invalidates Wave32 HI; a partial mask does not
            // permit memory access until explicit restoration.
            for empty in [false, true] {
                if empty && wave64 {
                    continue;
                }
                let mut w = vec![0x7e020281, 0x7e040281, 0x7e060280];
                mov(&mut w, 106, 0);
                mov(&mut w, 107, 123);
                mov(&mut w, 126, if empty { 0 } else { 1 });
                if wave64 {
                    mov(&mut w, 127, 0);
                }
                w.extend(encoding(f, 3, 1, 2));
                if empty {
                    w.extend([0xbefe03c1, 0x7e06026b]);
                }
                finish(&mut w, 3);
                cases.push((
                    format!("{} empty-high-or-partial-memory empty={empty}", f.name),
                    wave64,
                    bytes(&w),
                ));
            }
        }
    }
    cases
}
