// SPDX-License-Identifier: GPL-3.0-or-later
fn program(
    op: u32,
    args: [u64; 3],
    numerator: bool,
    mask: Option<u32>,
    dst: u32,
    output: u32,
) -> Vec<u8> {
    let mut words = Vec::new();
    for (i, bits) in args.into_iter().enumerate() {
        for part in 0..2 {
            words.extend([
                0x7e0002ff | (1 + i as u32 * 2 + part) << 17,
                (bits >> (part * 32)) as u32,
            ]);
        }
    }
    if let Some(mask) = mask {
        words.extend([0xbeea03ff, mask]);
    }
    let scale = op <= 366;
    let a = if scale {
        if numerator { 261 } else { 259 }
    } else {
        257
    };
    words.extend([
        0xd4000000 | op << 16 | if scale { 106 << 8 } else { 0 } | dst,
        a | 259 << 9 | 261 << 18,
    ]);
    let store = if output == 2 {
        words.push(0x7e12026a);
        9
    } else {
        dst + output
    };
    words.extend([0xe0702000, 0x80010000 | store << 8, 0xbbfd0000, 0xbf810000]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

// (opcode, quotient/a, denominator/b, numerator/c, choose numerator, VCC bit, bits, SCALE flag).
type DivisionCase = (u32, [u64; 3], bool, bool, u64, bool);
const CASES: &[DivisionCase] = &[
    (
        365,
        [0, 0x3f800000, 0x3f800000],
        false,
        false,
        0x3f800000,
        false,
    ),
    (365, [0, 0, 0x3f800000], false, false, 0x7fc00000, false),
    (
        365,
        [0, 0x3f800000, 0x6f800000],
        false,
        false,
        0x5f800000,
        true,
    ),
    (
        365,
        [0, 0x3f800000, 0x6f800000],
        true,
        false,
        0x6f800000,
        true,
    ),
    (365, [0, 1, 1], false, false, 0x15000000, false),
    (
        365,
        [0, 0x7f000000, 0x3f800000],
        false,
        false,
        0x7f800000,
        true,
    ),
    (
        365,
        [0, 0x7f000000, 0x7f000000],
        false,
        false,
        0x5f000000,
        false,
    ),
    (
        365,
        [0, 0x40000000, 0x00800000],
        true,
        false,
        0x20800000,
        true,
    ),
    (
        365,
        [0, 0x3f800000, 0x0b800000],
        true,
        false,
        0x2b800000,
        false,
    ),
    (
        365,
        [0, 0x7f800001, 0x3f800000],
        false,
        false,
        0x7fc00000,
        false,
    ),
    (
        365,
        [0, 0x7f800000, 0x7f800000],
        true,
        false,
        0x7f800000,
        false,
    ),
    (365, [0, 0x40000000, 1], true, false, 0x15000000, false), // quotient rounds to zero
    (
        365,
        [0, 0x40000000, 0x00ffffff],
        true,
        false,
        0x20ffffff,
        false,
    ), // quotient rounds normal
    (
        366,
        [0, 0x3ff0000000000000, 0x3ff0000000000000],
        false,
        false,
        0x3ff0000000000000,
        false,
    ),
    (
        366,
        [0, 0, 0x3ff0000000000000],
        false,
        false,
        0x7ff8000000000000,
        false,
    ),
    (
        366,
        [0, 0x3ff0000000000000, 0x6ff0000000000000],
        false,
        false,
        0x47f0000000000000,
        true,
    ),
    (366, [0, 1, 1], true, false, 0x04d0000000000000, false),
    (
        366,
        [0, 0x4000000000000000, 0x0010000000000000],
        true,
        false,
        0x0810000000000000,
        true,
    ),
    (
        366,
        [0, 0x3ff0000000000000, 0x0350000000000000],
        true,
        false,
        0x0b50000000000000,
        false,
    ),
    (
        366,
        [0, 0x7ff0000000000000, 0x7ff0000000000000],
        true,
        false,
        0x7ff0000000000000,
        false,
    ),
    (
        366,
        [0, 0x4000000000000000, 1],
        true,
        false,
        0x04d0000000000000,
        false,
    ),
    (
        366,
        [0, 0x4000000000000000, 0x001fffffffffffff],
        true,
        false,
        0x081fffffffffffff,
        false,
    ),
    (
        367,
        [0x3f800000, 0x3f800000, 0],
        false,
        false,
        0x3f800000,
        false,
    ),
    (
        367,
        [0x3f800000, 0x3f800000, 0],
        false,
        true,
        0x4f800000,
        false,
    ),
    (367, [1, 0x3f000000, 0], false, true, 0x04800000, false), // scale before underflow rounding
    (
        367,
        [0x3f800001, 0x3f7ffffe, 0xbf800000],
        false,
        true,
        0xb8800000,
        false,
    ),
    (
        367,
        [0x80000000, 0x3f800000, 0x80000000],
        false,
        true,
        0x80000000,
        false,
    ),
    (367, [0, 0x7f800000, 0], false, true, 0x7fc00000, false),
    (
        368,
        [0x3ff0000000000000, 0x3ff0000000000000, 0],
        false,
        true,
        0x43f0000000000000,
        false,
    ),
    (
        368,
        [1, 0x3fe0000000000000, 0],
        false,
        true,
        0x00c0000000000000,
        false,
    ),
    (
        368,
        [0x3ff0000000000001, 0x3feffffffffffffe, 0xbff0000000000000],
        false,
        true,
        0xbd70000000000000,
        false,
    ),
    (
        368,
        [0x8000000000000000, 0x3ff0000000000000, 0x8000000000000000],
        false,
        true,
        0x8000000000000000,
        false,
    ),
    (
        368,
        [0, 0x7ff0000000000000, 0],
        false,
        true,
        0x7ff8000000000000,
        false,
    ),
];

#[test]
fn exact_results_masks_and_source_overlap() {
    for &(op, args, numerator, input_flag, expected, output_flag) in CASES {
        for dst in [3, 4, 5, 10] {
            let mask = if input_flag { u32::MAX } else { 0 };
            for part in 0..if matches!(op, 366 | 368) { 2 } else { 1 } {
                let code = program(op, args, numerator, Some(mask), dst, part);
                assert_eq!(
                    xenora_ref::execute(&code, &[0; 32]).unwrap(),
                    vec![(expected >> (32 * part)) as u32; 32],
                    "op={op} args={args:x?} dst={dst} part={part}"
                );
            }
            let code = program(op, args, numerator, Some(mask), dst, 2);
            let expected_mask = if op <= 366 {
                if output_flag { u32::MAX } else { 0 }
            } else {
                mask
            };
            assert_eq!(
                xenora_ref::execute(&code, &[0; 32]).unwrap(),
                vec![expected_mask; 32]
            );
        }
    }
}

#[test]
fn fmas_captures_each_vcc_lane_and_requires_initialization() {
    for (op, one, scaled) in [
        (367, 0x3f800000u64, 0x4f800000u64),
        (368, 0x3ff0000000000000, 0x43f0000000000000),
    ] {
        for part in 0..if op == 368 { 2 } else { 1 } {
            let code = program(op, [one, one, 0], false, Some(0xaaaaaaaa), 3, part);
            let expected: Vec<u32> = (0..32)
                .map(|lane| ((if lane % 2 == 0 { one } else { scaled }) >> (32 * part)) as u32)
                .collect();
            assert_eq!(xenora_ref::execute(&code, &[0; 32]).unwrap(), expected);
        }
        assert!(
            xenora_ref::execute(&program(op, [one, one, 0], false, None, 10, 0), &[0; 32]).is_err()
        );
    }
}

// Runtime numerator is one input word (the high word for FP64). SCALE produces
// a nonuniform VCC mask consumed by FMAS without any scalar reinitialization.
fn linked(single: bool, output: u32) -> Vec<u8> {
    let mut w = Vec::new();
    let one = if single {
        0x3f800000u64
    } else {
        0x3ff0000000000000
    };
    for (r, bits) in [
        (1u32, one as u32),
        (2, (one >> 32) as u32),
        (3, one as u32),
        (4, (one >> 32) as u32),
        (5, 0),
        (6, 0),
        (9, 0),
    ] {
        w.extend([0x7e0002ff | r << 17, bits]);
    }
    w.extend([
        0xe0302000,
        0x80000000 | (if single { 5 } else { 6 }) << 8,
        0xbf8c3f70,
    ]);
    w.extend([
        0xd4006a07 | (if single { 365 } else { 366 }) << 16,
        259 | 259 << 9 | 261 << 18,
        0xd400000a | (if single { 367 } else { 368 }) << 16,
        257 | 257 << 9 | 265 << 18,
    ]);
    // c is v9 for FP32; FP64 needs initialized v9:v10 before the FMAS.
    if !single {
        // Insert v10=0 before SCALE/FMAs; FMAS aliases this old addend high word.
        w.splice(17..17, [0x7e140280]);
    }
    let store = if output == 2 {
        w.push(0x7e18026a);
        12
    } else {
        10 + output
    };
    w.extend([0xe0702000, 0x80010000 | store << 8, 0xbbfd0000, 0xbf810000]);
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
fn runtime_scale_mask_flows_to_fmas() {
    for single in [false, true] {
        let one = if single {
            0x3f800000u64
        } else {
            0x3ff0000000000000
        };
        let scaled = if single {
            0x4f800000u64
        } else {
            0x43f0000000000000
        };
        let input: Vec<u32> = (0..32)
            .map(|i| {
                if single {
                    if i % 2 == 0 { 0x3f800000 } else { 0x6f800000 }
                } else if i % 2 == 0 {
                    0x3ff00000
                } else {
                    0x6ff00000
                }
            })
            .collect();
        for part in 0..3 {
            if single && part == 1 {
                continue;
            }
            let expected: Vec<u32> = (0..32)
                .map(|i| {
                    if part == 2 {
                        0xaaaaaaaa
                    } else {
                        ((if i % 2 == 0 { one } else { scaled }) >> (part * 32)) as u32
                    }
                })
                .collect();
            assert_eq!(
                xenora_ref::execute(&linked(single, part), &input).unwrap(),
                expected
            );
        }
    }
}

#[test]
fn scale_partial_and_empty_exec_publish_only_active_flags() {
    for &(op, args, numerator, _, _, _) in CASES.iter().filter(|c| c.0 <= 366 && c.5) {
        let mut code = program(op, args, numerator, Some(u32::MAX), 3, 2);
        code.splice(56..56, 0xbefe0381u32.to_le_bytes());
        code.splice(68..68, 0xbefe03c1u32.to_le_bytes());
        assert_eq!(xenora_ref::execute(&code, &[0; 32]).unwrap(), vec![1; 32]);
        code[56..60].copy_from_slice(&0xbefe0380u32.to_le_bytes());
        assert_eq!(xenora_ref::execute(&code, &[0; 32]).unwrap(), vec![0; 32]);
    }
}

#[test]
fn scale_to_fmas_wave64_high_mask_is_independent() {
    let config = xenora_ref::WaveConfig {
        size: xenora_ref::WaveSize::Wave64,
        launch: xenora_ref::WaveLaunch::FullWavesRequired,
    };
    for single in [false, true] {
        let input: Vec<u32> = (0..64)
            .map(|lane| {
                if single {
                    if lane < 32 { 0x6f800000 } else { 0x3f800000 }
                } else if lane < 32 {
                    0x6ff00000
                } else {
                    0x3ff00000
                }
            })
            .collect();
        let part = if single { 0 } else { 1 };
        let result =
            xenora_ref::execute_with_wave_config(&linked(single, part), &input, config).unwrap();
        let ordinary = if single { 0x3f800000 } else { 0x3ff00000 };
        let scaled = if single { 0x4f800000 } else { 0x43f00000 };
        assert_eq!(&result[..32], &[scaled; 32]);
        assert_eq!(&result[32..], &[ordinary; 32]);
    }
}

#[test]
fn independent_decode_rejects_modifiers_sdst_and_bad_pairs() {
    for op in 365..=368 {
        let good = program(op, [1; 3], false, Some(0), 10, 0);
        for bit in (8..16).chain(59..64) {
            let mut bad = good.clone();
            bad[56 + bit / 8] ^= 1 << (bit % 8);
            assert!(xenora_ref::decode(&bad).is_err());
        }
        for position in 0..3 {
            for selector in [0, 106, 128, 255] {
                let mut bad = good.clone();
                let mut t = u32::from_le_bytes(bad[60..64].try_into().unwrap());
                t = (t & !(511 << (position * 9))) | selector << (position * 9);
                bad[60..64].copy_from_slice(&t.to_le_bytes());
                assert!(xenora_ref::decode(&bad).is_err());
            }
        }
    }
}
