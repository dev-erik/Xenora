// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-owned raw RDNA2 encodings (AMD public ISA, Table 61).
//! Host f64 relations and signed i128 ordering; no production predicate helpers.
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute_with_wave_config};
pub const SENTINEL: u32 = 0xa5a55a5a;
pub const VCC: u64 = 0x84210842_92492492;
pub const HIGHS: [u32; 16] = [
    0, 0x80000000, 0x000fffff, 0x800fffff, 0x00100000, 0x80100000, 0x3ff00000, 0xbff00000,
    0x7fefffff, 0xffefffff, 0x7ff00000, 0xfff00000, 0x7ff80000, 0xfff80000, 0x7fffffff, 0xffffffff,
];
pub fn forms() -> Vec<(u32, bool)> {
    (48..=63)
        .chain(176..=184)
        .flat_map(|op| [(op, false), (op, true)])
        .collect()
}
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn cmp(op: u32, wide: bool, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            0xd4000000
                | op << 16
                | if matches!(op,48..=63|176..=184) {
                    126
                } else {
                    106
                },
            (256 + a) | (256 + b) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7c000000 | op << 17 | b << 9 | (256 + a)]
    }
}
pub fn predicate(op: u32, a: u64, b: u64) -> bool {
    if op == 184 {
        let bits = a;
        let exponent = (bits >> 52) & 2047;
        let fraction = bits & 0x000fffffffffffff;
        let negative = bits & (1u64 << 63) != 0;
        let class = match (exponent, fraction, negative) {
            (2047, 1.., _) => usize::from(bits & (1u64 << 51) != 0),
            (2047, 0, true) => 2,
            (2047, 0, false) => 9,
            (0, 0, true) => 5,
            (0, 0, false) => 6,
            (0, _, true) => 4,
            (0, _, false) => 7,
            (_, _, true) => 3,
            (_, _, false) => 8,
        };
        return b & (1 << class) != 0;
    }
    if (176..=183).contains(&op) {
        let (a, b) = (i128::from(a as i64), i128::from(b as i64));
        return [false, a < b, a == b, a <= b, a > b, a != b, a >= b, true][(op - 176) as usize];
    }
    let index = (op - 48) as usize;
    let (a, b) = (f64::from_bits(a), f64::from_bits(b));
    let ordered = !a.is_nan() && !b.is_nan();
    [
        false,
        a < b,
        a == b,
        a <= b,
        a > b,
        ordered && a != b,
        a >= b,
        ordered,
        !ordered,
        !ordered || a < b,
        !ordered || a == b,
        !ordered || a <= b,
        !ordered || a > b,
        a != b,
        !ordered || a >= b,
        true,
    ][index]
}

#[derive(Clone, Copy, Debug)]
pub enum Observe {
    Move,
    Normal,
    NormalHigh,
    Chain,
    ExecLow,
    ExecHigh,
    VccLow,
    VccHigh,
    Scc,
    Xor,
}
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub op: u32,
    pub wide: bool,
    pub wave64: bool,
    pub exec: u64,
    pub rhs: u32,
    pub class_mask: Option<u32>,
    pub high_xor: u32,
    pub observe: Observe,
    pub scc: bool,
    pub alias: bool,
    pub overlap: bool,
    pub edge: bool,
}
pub fn base(op: u32, wide: bool, wave64: bool) -> Case {
    Case {
        op,
        wide,
        wave64,
        exec: u64::MAX,
        rhs: 0,
        class_mask: None,
        high_xor: 0,
        observe: Observe::Move,
        scc: true,
        alias: false,
        overlap: false,
        edge: false,
    }
}
fn mov(w: &mut Vec<u32>, dst: u32, src: u32) {
    w.push(0x7e000200 | dst << 17 | src);
}
fn literal(w: &mut Vec<u32>, dst: u32, value: u32) {
    mov(w, dst, 255);
    w.push(value);
}
pub fn program(c: Case) -> Vec<u8> {
    // Exactly one word per invocation. Lane zero is a shared high-word header,
    // also tested as a low word itself. Capture before changing EXEC.
    let mut w = vec![0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e100501];
    mov(&mut w, 2, 8);
    literal(&mut w, 3, c.class_mask.unwrap_or(c.rhs));
    if c.op == 184 && c.class_mask.is_none() {
        mov(&mut w, 3, 257);
    } // CLASS mask is a single runtime word.
    literal(&mut w, 4, c.high_xor);
    w.push(0x3a080902); // v4 = captured high v2 XOR v4
    literal(&mut w, 5, SENTINEL);
    literal(&mut w, 6, 0);
    literal(&mut w, 7, 0);
    let a = if c.overlap || (c.wide && !c.alias && c.op != 184) {
        1
    } else if c.edge {
        if c.op == 184 && !c.alias { 251 } else { 254 }
    } else {
        1
    };
    if c.edge {
        mov(&mut w, a, 257);
        mov(&mut w, a + 1, 258);
    }
    let b = if c.overlap {
        2
    } else if c.alias {
        a
    } else if c.op == 184 && c.edge {
        // A lone CLASS SRC1 may use v255 without a nonexistent v256.
        mov(&mut w, 255, 259);
        255
    } else if c.edge && c.wide {
        mov(&mut w, 254, 259);
        mov(&mut w, 255, 260);
        254
    } else {
        3
    };
    w.extend([
        0xbeea03ff,
        VCC as u32,
        0xbeeb03ff,
        (VCC >> 32) as u32,
        if c.scc { 0xbf068080 } else { 0xbf068180 },
        0xbefe03ff,
        c.exec as u32,
    ]);
    if c.wave64 {
        w.extend([0xbeff03ff, (c.exec >> 32) as u32]);
    }
    w.extend(cmp(c.op, c.wide, a, b));
    match c.observe {
        Observe::Move => mov(&mut w, 5, 137),
        Observe::Xor => w.push(0x3a0a0701),
        Observe::ExecLow => mov(&mut w, 5, 126),
        Observe::ExecHigh => mov(&mut w, 5, 127),
        Observe::Chain => {
            w.extend(cmp(180, !c.wide, a, 6));
            mov(&mut w, 5, 137);
        }
        Observe::Normal | Observe::NormalHigh => {
            w.extend(cmp(199, !c.wide, 1, 1));
            mov(&mut w, 5, 137);
        }
        _ => {}
    }
    w.push(0xbefe03c1);
    if c.wave64 {
        w.push(0xbeff03c1);
    }
    match c.observe {
        Observe::VccLow => mov(&mut w, 5, 106),
        Observe::VccHigh => mov(&mut w, 5, 107),
        Observe::Scc => {
            w.push(0x85088081);
            mov(&mut w, 5, 8);
        }
        Observe::Normal | Observe::NormalHigh => {
            // Observe each VCC half separately, retaining the masked move.
            w.push(if matches!(c.observe, Observe::NormalHigh) {
                0x3a0a0a6b
            } else {
                0x3a0a0a6a
            });
        }
        _ => {}
    }
    w.extend([0xe0702000, 0x80010500, 0xbbfd0000, 0xbf810000]);
    bytes(&w)
}
pub fn expected(c: Case, input: &[u32]) -> Vec<u32> {
    input
        .chunks(if c.wave64 { 64 } else { 32 })
        .flat_map(|wave| {
            let high = u64::from(wave[0]) << 32;
            let value = |low| high | u64::from(low);
            let rhs = |low| {
                if c.overlap {
                    if c.op == 184 {
                        u64::from(wave[0])
                    } else {
                        u64::from(wave[0]) | (u64::from(c.rhs) << 32)
                    }
                } else if c.alias {
                    value(low)
                } else if c.op == 184 {
                    u64::from(c.class_mask.unwrap_or(low))
                } else {
                    u64::from(c.rhs) | (u64::from(wave[0] ^ c.high_xor) << 32)
                }
            };
            let mask = wave.iter().enumerate().fold(0u64, |m, (lane, &low)| {
                m | (u64::from(
                    c.exec & (1u64 << lane) != 0 && predicate(c.op, value(low), rhs(low)),
                ) << lane)
            });
            wave.iter()
                .enumerate()
                .map(move |(lane, &low)| {
                    let active = mask & (1u64 << lane) != 0;
                    match c.observe {
                        Observe::VccLow => VCC as u32,
                        Observe::VccHigh => (VCC >> 32) as u32,
                        Observe::Scc => u32::from(c.scc),
                        Observe::Normal | Observe::NormalHigh => {
                            (if active { 9 } else { SENTINEL })
                                ^ if matches!(c.observe, Observe::NormalHigh) {
                                    (mask >> 32) as u32
                                } else {
                                    mask as u32
                                }
                        }
                        Observe::Chain => {
                            if active && (value(low) as i64) > 0 {
                                9
                            } else {
                                SENTINEL
                            }
                        }
                        _ if !active => SENTINEL,
                        Observe::Move => 9,
                        Observe::Xor => {
                            low ^ if c.op == 184 {
                                c.class_mask.unwrap_or(low)
                            } else {
                                c.rhs
                            }
                        }
                        Observe::ExecLow => mask as u32,
                        Observe::ExecHigh => (mask >> 32) as u32,
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
pub fn input(width: usize, high: u32, shift: usize) -> Vec<u32> {
    let lows: Vec<_> = [
        0,
        1,
        2,
        u32::MAX,
        0xfffffffe,
        0x80000000,
        0x7fffffff,
        0xfffffc00,
        1023,
    ]
    .into_iter()
    .chain((0..32).map(|i| 1 << i))
    .collect();
    let mut data: Vec<_> = (0..width).map(|i| lows[(i + shift) % lows.len()]).collect();
    data[0] = high;
    data
}
pub fn run(c: Case, input: &[u32]) -> Vec<u32> {
    execute_with_wave_config(
        &program(c),
        input,
        WaveConfig {
            size: if c.wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if c.wave64 {
                WaveLaunch::FullWavesRequired
            } else {
                WaveLaunch::PartialAllowed
            },
        },
    )
    .unwrap_or_else(|e| panic!("{c:?}: {e}"))
}
#[test]
fn fifty_forms_all_masks_observations_and_pair_aliases() {
    let mut count = 0;
    for (op, wide) in forms() {
        for wave64 in [false, true] {
            for exec in [u64::MAX, 0x80000001_55555555, 0] {
                for observe in [
                    Observe::Move,
                    Observe::Normal,
                    Observe::Chain,
                    Observe::ExecLow,
                    Observe::ExecHigh,
                    Observe::VccLow,
                    Observe::VccHigh,
                    Observe::Scc,
                    Observe::Xor,
                ] {
                    if !wave64 && matches!(observe, Observe::ExecHigh) {
                        continue;
                    }
                    for scc in [false, true] {
                        for alias in [false, true] {
                            let c = Case {
                                exec,
                                observe,
                                scc,
                                alias,
                                edge: true,
                                rhs: 1,
                                ..base(op, wide, wave64)
                            };
                            let data = input(if wave64 { 64 } else { 13 }, 0x80000000, 0);
                            assert_eq!(run(c, &data), expected(c, &data), "{c:?}");
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, 10200);
}
#[test]
fn boundaries_high_low_words_and_class_masks() {
    let mut count = 0;
    assert_eq!(forms().len(), 50);
    for (op, wide) in forms() {
        for high in HIGHS {
            for rhs in [0, 1, u32::MAX] {
                for high_xor in [0, 0x80000000] {
                    let c = Case {
                        rhs,
                        high_xor,
                        ..base(op, wide, true)
                    };
                    let data = input(64, high, 0);
                    assert_eq!(run(c, &data), expected(c, &data), "{c:?} high={high:08x}");
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 4800);
}
#[test]
fn independent_known_answers() {
    let truth = [
        0, 8, 3, 11, 4, 12, 7, 15, 240, 248, 243, 251, 244, 252, 247, 255,
    ];
    let values = [
        0,
        1u64 << 63,
        1,
        (1u64 << 63) | 1,
        0x7ff8000000000000,
        0x7ff0000000000001,
        0xfff8000000000000,
        0xfff0000000000001,
    ];
    for (i, want) in truth.into_iter().enumerate() {
        let got = values.iter().enumerate().fold(0, |m, (j, &a)| {
            m | (u32::from(predicate(48 + i as u32, a, 0)) << j)
        });
        assert_eq!(got, want);
    }
    let classes = [
        0x7ff0000000000001,
        0xfff8000000000000,
        0xfff0000000000000,
        0xbff0000000000000,
        0x8000000000000001,
        0x8000000000000000,
        0,
        1,
        0x3ff0000000000000,
        0x7ff0000000000000,
    ];
    for (class, a) in classes.into_iter().enumerate() {
        for bit in 0..32 {
            assert_eq!(predicate(184, a, 1 << bit), bit == class);
        }
    }
    assert!(predicate(177, i64::MIN as u64, i64::MAX as u64));
    assert!(predicate(177, 0x100000000, 0x100000001));
    assert!(predicate(180, u64::MAX, 0xfffffffffffffffe));
    assert!(!predicate(177, u64::MAX, i64::MIN as u64));
}

#[test]
fn overlapping_pairs_and_same_sign_high_word_ordering() {
    let mut count = 0;
    for (op, wide) in forms() {
        for wave64 in [false, true] {
            for (overlap, high_xor) in [(true, 0), (false, 1), (false, 0x00100000)] {
                for high in [0x3ff00000, 0xbff00000, 0x7fffffff] {
                    let c = Case {
                        overlap,
                        high_xor,
                        rhs: 0x3ff00001,
                        edge: true,
                        observe: Observe::Normal,
                        ..base(op, wide, wave64)
                    };
                    let data = input(if wave64 { 64 } else { 13 }, high, 0);
                    assert_eq!(run(c, &data), expected(c, &data), "{c:?} high={high:08x}");
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 900);
}

#[test]
fn independent_class_masks_and_positive_chain_survivors() {
    for wide in [false, true] {
        for wave64 in [false, true] {
            for bit in 0..10 {
                let c = Case {
                    class_mask: Some(1 << bit),
                    ..base(184, wide, wave64)
                };
                for high in HIGHS {
                    let data = input(if wave64 { 64 } else { 32 }, high, 0);
                    assert_eq!(run(c, &data), expected(c, &data), "{c:?} high={high:08x}");
                }
            }
            for exec in [u64::MAX, 0x80000001_55555555, 0] {
                let c = Case {
                    exec,
                    observe: Observe::Chain,
                    ..base(183, wide, wave64)
                };
                let data = input(if wave64 { 64 } else { 32 }, 0, 0);
                let want = expected(c, &data);
                if exec != 0 {
                    assert!(want.contains(&9));
                    assert!(want.contains(&SENTINEL));
                }
                assert_eq!(run(c, &data), want);
            }
        }
    }
}
