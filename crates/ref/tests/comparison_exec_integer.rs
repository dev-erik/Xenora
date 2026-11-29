// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-owned raw RDNA2 encodings (AMD public ISA, Table 61).
//! Host signed/unsigned integer comparisons; no production predicate helpers.
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute_with_wave_config};
pub const SENTINEL: u32 = 0xa5a55a5a;
pub const VCC: u64 = 0x84210842_92492492;
pub const HIGHS: [u32; 16] = [
    0, 1, 2, 0xffff, 0x10000, 0x7ffffffe, 0x7fffffff, 0x80000000, 0x80000001, 0xfffffffe,
    0xffffffff, 0xa5a5a5a5, 0x55555555, 0xdeadbeef, 0x00008000, 0x8000ffff,
];
pub fn forms() -> Vec<(u32, bool)> {
    (153..=158)
        .chain(185..=190)
        .chain(240..=247)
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
                | if matches!(op,153..=158|185..=190|240..=247|180|183) {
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
    if matches!(op, 180 | 183) {
        return if op == 183 {
            true
        } else {
            (a as i64) > (b as i64)
        };
    }
    let (a, b, index) = if op < 160 {
        (
            i128::from(a as u16 as i16),
            i128::from(b as u16 as i16),
            op - 152,
        )
    } else if op < 200 {
        (i128::from(a as u16), i128::from(b as u16), op - 184)
    } else {
        (i128::from(a), i128::from(b), op - 240)
    };
    [false, a < b, a == b, a <= b, a > b, a != b, a >= b, true][index as usize]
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
    literal(&mut w, 3, c.rhs);
    literal(&mut w, 4, c.high_xor);
    w.push(0x3a080902); // v4 = captured high v2 XOR v4
    literal(&mut w, 5, SENTINEL);
    literal(&mut w, 6, 0);
    literal(&mut w, 7, 0);
    let a = if c.overlap || (c.wide && !c.alias) {
        1
    } else if c.edge {
        254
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
                    u64::from(wave[0]) | (u64::from(c.rhs) << 32)
                } else if c.alias {
                    value(low)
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
                        Observe::Xor => low ^ c.rhs,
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
fn forty_forms_all_masks_observations_and_pair_aliases() {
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
    assert_eq!(count, 8160);
}
#[test]
fn boundaries_high_low_words_and_ignored_upper_halves() {
    let mut count = 0;
    assert_eq!(forms().len(), 40);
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
    assert_eq!(count, 3840);
}
#[test]
fn independent_known_answers() {
    for op in [153, 185, 241] {
        assert!(predicate(op, 1, 2));
        assert!(!predicate(op, 2, 1));
    }
    assert!(predicate(153, 0xdead8000, 0xabcd7fff));
    assert!(!predicate(185, 0xdead8000, 0xabcd7fff));
    assert!(predicate(154, 0xabcdffff, 0x1234ffff));
    assert!(predicate(241, 0x7fffffffffffffff, 0x8000000000000000));
    assert!(predicate(244, 0xffffffffffffffff, 0xfffffffffffffffe));
    assert!(predicate(242, 0xffffffffffffffff, 0xffffffffffffffff));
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
    assert_eq!(count, 720);
}

#[test]
fn exhaustive_low_halfwords_with_upper_noise() {
    for (op, wide) in forms().into_iter().filter(|(op, _)| *op < 240) {
        for rhs in [0, 1, 0x7fff, 0x8000, 0xffff, 0xabcd8001] {
            for noise in [0, 0xa5a50000] {
                let c = Case {
                    rhs,
                    ..base(op, wide, false)
                };
                for start in (0..65536u32).step_by(1024) {
                    let data: Vec<_> = (start..start + 1024).map(|x| x | noise).collect();
                    assert_eq!(
                        run(c, &data),
                        expected(c, &data),
                        "{c:?} start={start} noise={noise:08x}"
                    );
                }
            }
        }
    }
}
