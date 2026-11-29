// SPDX-License-Identifier: GPL-3.0-or-later
// Independent raw encodings: AMD RDNA2 Table 61 and pinned opcode metadata.
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, decode, execute_with_wave_config};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn cmp(op: u32, e64: bool, a: u32, b: u32) -> Vec<u32> {
    if e64 {
        vec![0xd400006a | op << 16, a | (256 + b) << 9 | 128 << 18]
    } else {
        vec![0x7c000000 | op << 17 | b << 9 | a]
    }
}
fn forms() -> Vec<(u32, bool)> {
    [207]
        .into_iter()
        .chain(232..=238)
        .map(|op| (op, true))
        .chain(
            [136, 143, 168]
                .into_iter()
                .chain(160..=167)
                .chain(224..=231)
                .chain(32..=47)
                .flat_map(|op| [(op, false), (op, true)]),
        )
        .collect()
}
fn run(op: u32, e64: bool, a: u64, b: u64, wave64: bool, high: bool) -> u32 {
    let mut w = Vec::new();
    // Odd starting registers deliberately exercise unaligned pairs.
    for (r, x) in [
        (1, a as u32),
        (2, (a >> 32) as u32),
        (3, b as u32),
        (4, (b >> 32) as u32),
    ] {
        w.extend([0x7e0002ff | r << 17, x]);
    }
    w.extend(cmp(op, e64, 257, 3));
    w.extend([
        0x7e0a026a + u32::from(high),
        0xe0702000,
        0x80010500,
        0xbbfd0000,
        0xbf810000,
    ]);
    let config = WaveConfig {
        size: if wave64 {
            WaveSize::Wave64
        } else {
            WaveSize::Wave32
        },
        launch: WaveLaunch::FullWavesRequired,
    };
    let out = execute_with_wave_config(&bytes(&w), &vec![0; if wave64 { 64 } else { 32 }], config)
        .unwrap();
    assert!(out.iter().all(|x| *x == out[0]));
    out[0]
}
#[test]
fn all_78_forms_and_operand_bounds() {
    assert_eq!(forms().len(), 78);
    for (op, e64) in forms() {
        let pair = matches!(op,32..=47|160..=168|224..=231);
        let rhs_pair = pair && op != 168;
        for a in [256, 257, 510, 511] {
            for b in [0, 1, 254, 255] {
                assert_eq!(
                    decode(&bytes(&cmp(op, e64, a, b))).is_ok(),
                    !(pair && a == 511 || rhs_pair && b == 255),
                    "{op} {e64} {a} {b}"
                );
            }
        }
        for a in 0..256 {
            assert!(decode(&bytes(&cmp(op, e64, a, 3))).is_err());
        }
        let valid = cmp(op, e64, 257, 3);
        for n in 1..valid.len() * 4 {
            assert!(decode(&bytes(&valid)[..n]).is_err());
        }
        if e64 {
            for bit in 0..16 {
                let mut bad = valid.clone();
                bad[0] ^= 1 << bit;
                assert!(decode(&bytes(&bad)).is_err());
            }
            for bit in 18..32 {
                let mut bad = valid.clone();
                bad[1] ^= 1 << bit;
                assert!(decode(&bytes(&bad)).is_err());
            }
            for b in 0..256 {
                assert!(decode(&bytes(&[valid[0], 257 | b << 9 | 128 << 18])).is_err());
            }
        }
    }
}
#[test]
fn integer_entire_bits_both_waves() {
    let values = [
        0,
        1,
        u32::MAX as u64,
        1 << 32,
        1 << 63,
        (1 << 63) - 1,
        u64::MAX,
    ];
    for wave in [false, true] {
        for e64 in [false, true] {
            for base in [160, 224] {
                for a in values {
                    for b in values {
                        let ord = if base == 160 {
                            (a as i64).cmp(&(b as i64))
                        } else {
                            a.cmp(&b)
                        };
                        let expected = [
                            false,
                            ord.is_lt(),
                            ord.is_eq(),
                            !ord.is_gt(),
                            ord.is_gt(),
                            !ord.is_eq(),
                            !ord.is_lt(),
                            true,
                        ];
                        for p in 0..8 {
                            assert_eq!(
                                run(base + p, e64, a, b, wave, wave),
                                if expected[p as usize] { u32::MAX } else { 0 }
                            );
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn binary64_all_predicates_raw_bits_both_waves() {
    // Ordered IEEE values; distinct low words prevent accidental f32 narrowing.
    let values = [
        0xfff0000000000000,
        0xbff0000000000001,
        0x8000000000000001,
        0,
        1,
        0x0010000000000000,
        0x3ff0000000000001,
        0x7ff0000000000000,
    ];
    for wave in [false, true] {
        for e64 in [false, true] {
            for (i, a) in values.iter().enumerate() {
                for (j, b) in values.iter().enumerate() {
                    let expected = [
                        false,
                        i < j,
                        i == j,
                        i <= j,
                        i > j,
                        i != j,
                        i >= j,
                        true,
                        false,
                        i < j,
                        i == j,
                        i <= j,
                        i > j,
                        i != j,
                        i >= j,
                        true,
                    ];
                    for p in 0..16 {
                        assert_eq!(
                            run(32 + p, e64, *a, *b, wave, wave),
                            if expected[p as usize] { u32::MAX } else { 0 }
                        );
                    }
                }
            }
            for nan in [
                0x7ff0000000000001,
                0x7ff8000000000001,
                0xfff0000000000001,
                0xfff8000000000001,
            ] {
                for p in 0..16 {
                    for (a, b) in [(nan, 0), (0, nan)] {
                        assert_eq!(
                            run(32 + p, e64, a, b, wave, wave),
                            if p >= 8 { u32::MAX } else { 0 }
                        );
                    }
                }
            }
            assert_eq!(run(34, e64, 0, 1 << 63, wave, wave), u32::MAX);
        }
    }
}
#[test]
fn class_masks_all_ten_classes_both_waves() {
    let f64s = [
        0x7ff0000000000001,
        0xfff8000000000001,
        0xfff0000000000000,
        0xbff0000000000000,
        0x8000000000000001,
        0x8000000000000000,
        0,
        1,
        0x3ff0000000000000,
        0x7ff0000000000000,
    ];
    let f32s = [
        0x7f800001, 0xffc00001, 0xff800000, 0xbf800000, 0x80000001, 0x80000000, 0, 1, 0x3f800000,
        0x7f800000,
    ];
    let f16s = [
        0x7c01, 0xfe01, 0xfc00, 0xbc00, 0x8001, 0x8000, 0, 1, 0x3c00, 0x7c00,
    ];
    for wave in [false, true] {
        for e64 in [false, true] {
            for (op, values) in [
                (168, f64s),
                (136, f32s),
                (143, f16s.map(|x| x | 0xdead0000)),
            ] {
                for (class, a) in values.into_iter().enumerate() {
                    for bit in 0..10 {
                        assert_eq!(
                            run(op, e64, a, (1 << bit) | 0xfffffc00, wave, wave),
                            if class == bit { u32::MAX } else { 0 }
                        );
                    }
                    assert_eq!(run(op, e64, a, 0xfffffc00, wave, wave), 0);
                }
            }
        }
    }
}
#[test]
fn upper_pair_words_require_ready_sources_even_constant_predicates() {
    for e64 in [false, true] {
        for op in [160, 167, 224, 231, 32, 47, 168] {
            for missing in [2, 4] {
                if op == 168 && missing == 4 {
                    continue;
                }
                let mut w = Vec::new();
                for r in [1, 2, 3, 4] {
                    if r != missing {
                        w.extend([0x7e000280 | r << 17]);
                    }
                }
                w.extend(cmp(op, e64, 257, 3));
                w.push(0xbf810000);
                assert!(
                    xenora_ref::execute(&bytes(&w), &[0; 32])
                        .unwrap_err()
                        .to_string()
                        .contains("uninitialized VGPR")
                );
                // A pending load to the upper source must also be rejected.
                let mut pending = vec![0xe0302000, 0x80000000 | missing << 8];
                pending.extend(w);
                assert!(
                    xenora_ref::execute(&bytes(&pending), &[0; 32])
                        .unwrap_err()
                        .to_string()
                        .contains("before load wait")
                );
            }
        }
    }
}

#[test]
fn remaining_half_predicates_and_class64_single_word_mask() {
    for wave in [false, true] {
        for op in [207, 232, 233, 234, 235, 236, 237, 238] {
            let p = if op == 207 { 7 } else { op - 224 };
            for (a, b, expected) in [
                (
                    0xdead0000,
                    0xbeef8000,
                    [
                        false, false, true, true, false, false, true, true, false, false, true,
                        true, false, false, true, true,
                    ],
                ),
                (
                    0xdead7c01,
                    0xbeef3c00,
                    [
                        false, false, false, false, false, false, false, false, true, true, true,
                        true, true, true, true, true,
                    ],
                ),
            ] {
                assert_eq!(
                    run(op, true, a, b, wave, wave),
                    if expected[p as usize] { u32::MAX } else { 0 }
                );
            }
        }
        for e64 in [false, true] {
            // v4 is deliberately absent: CLASS_F64 consumes v1:v2 and mask v3 only.
            let mut w = vec![0x7e020280, 0x7e040280, 0x7e0602c0];
            w.extend(cmp(168, e64, 257, 3));
            w.extend([0x7e0a026a, 0xe0702000, 0x80010500, 0xbbfd0000, 0xbf810000]);
            let out = execute_with_wave_config(
                &bytes(&w),
                &vec![0; if wave { 64 } else { 32 }],
                WaveConfig {
                    size: if wave {
                        WaveSize::Wave64
                    } else {
                        WaveSize::Wave32
                    },
                    launch: WaveLaunch::FullWavesRequired,
                },
            )
            .unwrap();
            assert!(out.iter().all(|x| *x == u32::MAX));
        }
    }
}
