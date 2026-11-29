// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent comparison oracle: host comparisons, never a production helper.
#![cfg(feature = "gpu-tests")]
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
fn forms() -> Vec<(bool, u32)> {
    let mut rows = vec![];
    for wide in [false, true] {
        for op in [136, 143, 168]
            .into_iter()
            .chain(32..=47)
            .chain(160..=167)
            .chain(224..=231)
        {
            rows.push((wide, op));
        }
    }
    rows.extend([207].into_iter().chain(232..=238).map(|op| (true, op)));
    rows
}

fn cmp(wide: bool, op: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            0xd400006a | op << 16,
            (256 + a) | (256 + b) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7c000000 | op << 17 | b << 9 | (256 + a)]
    }
}
fn config(wave64: bool) -> WaveConfig {
    WaveConfig {
        size: if wave64 {
            WaveSize::Wave64
        } else {
            WaveSize::Wave32
        },
        launch: if wave64 {
            WaveLaunch::FullWavesRequired
        } else {
            WaveLaunch::PartialAllowed
        },
    }
}

#[derive(Clone, Copy, Debug)]
struct Case {
    exec: u64,
    alias: bool,
    exec_check: bool,
    high_xor: u32,
    constant_high: bool,
    rhs_high: u32,
}
fn program(wide: bool, op: u32, wave64: bool, case: Case) -> Vec<u8> {
    let mut words = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
    // v1 is low; v2 is either a fixed high word (low-word tie breakers)
    // or input XOR a constant (different high signs, including equal low words).
    words.extend([0x7e0402ff, case.high_xor]);
    if !case.constant_high {
        words.push(0x3a040501);
    }
    // Runtime RHS low word comes from the first lane; its high word is independent.
    words.extend([0x7e100501, 0x7e060208, 0x7e0802ff, case.rhs_high]);
    words.extend([0x7e0a02ff, 0xa5a55a5a]); // output v5
    words.extend(cmp(false, 199, 1, 3)); // overwrite an earlier VCC result
    words.extend([0xbefe03ff, case.exec as u32]);
    if wave64 {
        words.extend([0xbeff03ff, (case.exec >> 32) as u32]);
    }
    words.extend(cmp(wide, op, 1, if case.alias { 1 } else { 3 }));
    if case.exec_check {
        words.push(0x7e0a0289);
    }
    words.push(0xbefe03c1);
    if wave64 {
        words.push(0xbeff03c1);
    }
    if !case.exec_check {
        words.push(0x7e0a026a);
        if wave64 {
            words.extend([0x7e0c026b, 0xbefe0380, 0x7e0a0306, 0xbefe03c1]);
        }
    }
    words.extend([0xe0702000, 0x80010500, 0xbbfd0000, 0xbf810000]);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
// Binary16 conversion uses exact host arithmetic, independent of shader helpers.
fn half(bits: u32) -> f64 {
    let h = bits as u16;
    let sign = if h & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (h >> 10) & 31;
    let fraction = f64::from(h & 1023);
    sign * match exponent {
        0 => fraction * 2f64.powi(-24),
        31 if fraction == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1024.0 + fraction) * 2f64.powi(i32::from(exponent) - 25),
    }
}
fn class(bits: u64, exponent_bits: u32, fraction_bits: u32) -> u32 {
    let fraction = bits & ((1u64 << fraction_bits) - 1);
    let exponent = (bits >> fraction_bits) & ((1u64 << exponent_bits) - 1);
    let negative = bits & (1u64 << (fraction_bits + exponent_bits)) != 0;
    let bit = if exponent == (1u64 << exponent_bits) - 1 {
        if fraction != 0 {
            if fraction & (1u64 << (fraction_bits - 1)) == 0 {
                0
            } else {
                1
            }
        } else if negative {
            2
        } else {
            9
        }
    } else if exponent == 0 {
        match (negative, fraction == 0) {
            (true, true) => 5,
            (false, true) => 6,
            (true, false) => 4,
            (false, false) => 7,
        }
    } else if negative {
        3
    } else {
        8
    };
    1 << bit
}
fn predicate(op: u32, a: u64, b: u64) -> bool {
    if [136, 143, 168].contains(&op) {
        let bit = match op {
            136 => class(a as u32 as u64, 8, 23),
            143 => class(a as u16 as u64, 5, 10),
            168 => class(a, 11, 52),
            _ => unreachable!(),
        };
        return bit & b as u32 & 0x3ff != 0;
    }
    if matches!(op,160..=167 | 224..=231) {
        let (lt, eq, gt) = if op < 200 {
            ((a as i64) < (b as i64), a == b, (a as i64) > (b as i64))
        } else {
            (a < b, a == b, a > b)
        };
        return match op & 7 {
            0 => false,
            1 => lt,
            2 => eq,
            3 => lt || eq,
            4 => gt,
            5 => !eq,
            6 => gt || eq,
            7 => true,
            _ => unreachable!(),
        };
    }
    let (relation, a, b) = if (32..=47).contains(&op) {
        (op - 32, f64::from_bits(a), f64::from_bits(b))
    } else {
        (
            if op == 207 { 7 } else { op - 224 },
            half(a as u32),
            half(b as u32),
        )
    };
    let unordered = a.is_nan() || b.is_nan();
    let (lt, eq, gt) = (a < b, a == b, a > b);
    match relation {
        0 => false,
        1 => a < b,
        2 => a == b,
        3 => a <= b,
        4 => a > b,
        5 => lt || gt,
        6 => a >= b,
        7 => !unordered,
        8 => unordered,
        9 => !(gt || eq),
        10 => !(lt || gt),
        11 => !gt,
        12 => !(lt || eq),
        13 => a != b,
        14 => !lt,
        15 => true,
        _ => unreachable!(),
    }
}
fn value(low: u32, case: Case) -> u64 {
    let high = if case.constant_high {
        case.high_xor
    } else {
        low ^ case.high_xor
    };
    u64::from(low) | (u64::from(high) << 32)
}
fn expected(op: u32, input: &[u32], wave64: bool, case: Case) -> Vec<u32> {
    let width = if wave64 { 64 } else { 32 };
    input
        .iter()
        .enumerate()
        .map(|(i, _)| {
            if case.exec_check {
                return if case.exec & (1u64 << (i % width)) != 0 {
                    9
                } else {
                    0xa5a55a5a
                };
            }
            let base = i / width * width;
            let start = if wave64 && i % 64 >= 32 { 32 } else { 0 };
            let mut mask = 0;
            for lane in start..start + 32 {
                if base + lane < input.len() && case.exec & (1u64 << lane) != 0 {
                    let a = value(input[base + lane], case);
                    let b = if case.alias {
                        a
                    } else {
                        u64::from(input[base]) | (u64::from(case.rhs_high) << 32)
                    };
                    if predicate(op, a, b) {
                        mask |= 1u32 << (lane - start);
                    }
                }
            }
            mask
        })
        .collect()
}
fn inputs(op: u32) -> Vec<u32> {
    let mut values = vec![
        0,
        1,
        2,
        u32::MAX,
        0x80000000,
        0x7fffffff,
        0x7ff00000,
        0xfff00000,
        0x7ff80000,
        0xfff80000,
        0x00100000,
        0x80100000,
        0x3ff00000,
        0xbff00000,
        0x000fffff,
        0x800fffff,
    ];
    if op == 136 {
        values.extend([
            0x7f800000, 0xff800000, 0x7fc00000, 0x7f800001, 0xff800001, 0x00800000, 0x80000001,
            0x3f800000, 0xbf800000,
        ]);
    }
    if op == 143 || op == 207 || op >= 232 {
        values.extend([
            0x8000, 0x8001, 0x3ff, 0x83ff, 0x400, 0x8400, 0x3c00, 0xbc00, 0x7bff, 0xfbff, 0x7c00,
            0xfc00, 0x7e01, 0x7c01, 0xfc01, 0xffff0001,
        ]);
    }
    values.extend((0..10).map(|bit| 1 << bit));
    values.extend([0x3ff, 0xfffffc00, 0xffffffff]);
    values
}
fn scenarios(op: u32) -> Vec<Case> {
    let base = Case {
        exec: u64::MAX,
        alias: false,
        exec_check: false,
        high_xor: 0x80000000,
        constant_high: false,
        rhs_high: 0,
    };
    let mut cases = vec![
        base,
        Case {
            exec: 0x80000001_55555555,
            ..base
        },
        Case { exec: 0, ..base },
        Case {
            alias: true,
            ..base
        },
        Case {
            exec: 0x55555555_80000001,
            exec_check: true,
            ..base
        },
    ];
    // Exact zero/subnormal/normal/infinity/sNaN/qNaN on both signs. Equal
    // high words force all integer and binary64 predicates to inspect low bits.
    for high in [
        0, 0x80000000, 0x00100000, 0x80100000, 0x3ff00000, 0xbff00000, 0x7ff00000, 0xfff00000,
        0x7ff80000, 0xfff80000,
    ] {
        cases.push(Case {
            high_xor: high,
            constant_high: true,
            rhs_high: high,
            ..base
        });
    }
    if !matches!(op,32..=47 | 160..=168 | 224..=231) {
        cases.truncate(5);
    }
    cases
}
#[test]
fn independent_oracle_boundaries() {
    assert_eq!(half(1), 2f64.powi(-24));
    for (bits, bit) in [
        (0x7ff0000000000001, 0),
        (0x7ff8000000000000, 1),
        (0xfff0000000000000, 2),
        (0xbff0000000000000, 3),
        (0x8000000000000001, 4),
        (0x8000000000000000, 5),
        (0, 6),
        (1, 7),
        (0x3ff0000000000000, 8),
        (0x7ff0000000000000, 9),
    ] {
        assert_eq!(class(bits, 11, 52), 1 << bit);
        assert!(predicate(168, bits, 1 << bit));
        assert!(!predicate(168, bits, 0xfffffc00));
    }
    assert!(predicate(161, 0x8000000000000000, 0));
    assert!(!predicate(225, 0x8000000000000000, 0));
    assert!(predicate(225, 0x100000000, 0x100000001));
    assert!(predicate(34, 0, 0x8000000000000000));
    assert!(!predicate(37, 0x7ff0000000000001, 0));
    assert!(predicate(40, 0x7ff0000000000001, 0));
}
#[test]
fn all_seventy_eight_programs_lift_without_gpu_execution() {
    assert_eq!(forms().len(), 78);
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            for case in scenarios(op) {
                let shader = compile_with_wave_config(
                    Gfx1030,
                    &program(wide, op, wave64, case),
                    config(wave64),
                )
                .unwrap_or_else(|e| panic!("wide={wide} op={op} wave64={wave64} {case:?}: {e}"));
                assert!(!shader.msl.contains("double"), "Metal double forbidden");
                assert!(shader.msl.len() < 256 * 1024);
            }
        }
    }
}
#[test]
#[ignore = "requires native Metal"]
fn native_seventy_eight_comparisons_boundary_cross_products() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            let width = if wave64 { 64 } else { 32 };
            for case in scenarios(op) {
                let shader = compile_with_wave_config(
                    Gfx1030,
                    &program(wide, op, wave64, case),
                    config(wave64),
                )
                .unwrap();
                let values = inputs(op);
                let mut input = vec![];
                for &rhs in &values {
                    for chunk in values.chunks(width - 1) {
                        input.push(rhs);
                        input.extend((0..width - 1).map(|i| chunk[i % chunk.len()]));
                    }
                }
                assert_eq!(
                    gpu.run_compiled_words(&shader, &input).unwrap(),
                    expected(op, &input, wave64, case),
                    "wide={wide} op={op} wave64={wave64} {case:?}"
                );
                if !wave64 && !case.constant_high {
                    for rhs in [0, 1, 0x80000000, 0x7ff00000, u32::MAX] {
                        let mut partial = values[..13].to_vec();
                        partial[0] = rhs;
                        assert_eq!(
                            gpu.run_compiled_words(&shader, &partial).unwrap(),
                            expected(op, &partial, false, case),
                            "partial wide={wide} op={op} {case:?}"
                        );
                    }
                }
            }
        }
    }
}
