// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent comparison oracle: host comparisons, never a production helper.
#![cfg(feature = "gpu-tests")]
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
fn forms() -> Vec<(bool, u32)> {
    [0].into_iter()
        .chain(7..=15)
        .chain(200..=207)
        .chain(232..=239)
        .map(|op| (false, op))
        .chain((0..=15).chain(200..=206).chain([239]).map(|op| (true, op)))
        .collect()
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
    rhs: u32,
    exec: u64,
    alias: bool,
    repeat: bool,
}
fn program(wide: bool, op: u32, wave64: bool, case: Case, high: bool, exec_check: bool) -> Vec<u8> {
    let mut words = vec![
        0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0402ff, case.rhs, 0x7e0602ff, 0xa5a55a5a,
    ];
    // A previous, different comparison ensures replacement rather than ORing VCC.
    if case.repeat {
        words.extend(cmp(false, 199, 1, 2));
    }
    words.extend([0xbefe03ff, case.exec as u32]);
    if wave64 {
        words.extend([0xbeff03ff, (case.exec >> 32) as u32]);
    }
    words.extend(cmp(wide, op, 1, if case.alias { 1 } else { 2 }));
    // This masked write observes EXEC immediately after the comparison.
    if exec_check {
        words.push(0x7e060289);
    }
    words.push(0xbefe03c1);
    if wave64 {
        words.push(0xbeff03c1);
    }
    if !exec_check {
        words.push(if high { 0x7e06026b } else { 0x7e06026a });
    }
    words.extend([0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000]);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
// Decode binary16 into f64 arithmetically, independently of production helpers.
// Every finite half, including subnormals, is exactly representable in f64.
fn half_to_f64(word: u32) -> f64 {
    let h = word as u16;
    let sign = if h & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (h >> 10) & 31;
    let fraction = (h & 1023) as f64;
    sign * match exponent {
        0 => fraction * 2f64.powi(-24),
        31 if fraction == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1024.0 + fraction) * 2f64.powi(i32::from(exponent) - 25),
    }
}
fn predicate(op: u32, a: u32, b: u32) -> bool {
    let relation = if op < 16 {
        op
    } else if op < 208 {
        op - 200
    } else {
        op - 224
    };
    let (lt, eq, gt, unordered) = if op < 16 {
        let (a, b) = (f32::from_bits(a), f32::from_bits(b));
        (a < b, a == b, a > b, a.is_nan() || b.is_nan())
    } else {
        let (a, b) = (half_to_f64(a), half_to_f64(b));
        (a < b, a == b, a > b, a.is_nan() || b.is_nan())
    };
    match relation {
        0 => false,
        1 => lt,
        2 => eq,
        3 => lt || eq,
        4 => gt,
        5 => lt || gt,
        6 => gt || eq,
        7 => !unordered,
        8 => unordered,
        9 => !(gt || eq),
        10 => !(lt || gt),
        11 => !gt,
        12 => !(lt || eq),
        13 => !eq,
        14 => !lt,
        15 => true,
        _ => unreachable!(),
    }
}
const FLOAT_INPUTS: [u32; 24] = [
    0, 0x80000000, 1, 0x80000001, 0x007fffff, 0x807fffff, 0x00800000, 0x80800000, 0x3f800000,
    0xbf800000, 0x7f7fffff, 0xff7fffff, 0x7f800000, 0xff800000, 0x7fc12345, 0xffc12345, 0x7f800001,
    0xff800001, 0x3f7fffff, 0x3f800001, 0xbf7fffff, 0xbf800001, 2, 0x80000002,
];
const HALF_INPUTS: [u32; 24] = [
    0, 0x8000, 1, 0x8001, 0x03ff, 0x83ff, 0x0400, 0x8400, 0x3c00, 0xbc00, 0x7bff, 0xfbff, 0x7c00,
    0xfc00, 0x7e35, 0xfe35, 0x7c01, 0xfc01, 0x3bff, 0x3c01, 0xbbff, 0xbc01, 0xffff0001, 0x7fff3c00,
];
fn inputs(op: u32) -> &'static [u32] {
    if op < 16 { &FLOAT_INPUTS } else { &HALF_INPUTS }
}
fn expected(
    op: u32,
    input: &[u32],
    wave64: bool,
    case: Case,
    high: bool,
    exec_check: bool,
) -> Vec<u32> {
    let width = if wave64 { 64 } else { 32 };
    input
        .iter()
        .enumerate()
        .map(|(index, _)| {
            if exec_check {
                return if case.exec & (1u64 << (index % width)) != 0 {
                    9
                } else {
                    0xa5a55a5a
                };
            }
            let base = index / width * width;
            let start = if high { 32 } else { 0 };
            let mut mask = 0;
            for lane in start..start + 32 {
                if base + lane < input.len() && case.exec & (1u64 << lane) != 0 {
                    let a = input[base + lane];
                    let b = if case.alias { a } else { case.rhs };
                    if predicate(op, a, b) {
                        mask |= 1u32 << (lane - start);
                    }
                }
            }
            mask
        })
        .collect()
}
#[test]
fn independent_oracle_literal_boundaries() {
    assert_eq!(half_to_f64(1), 2f64.powi(-24));
    assert_eq!(half_to_f64(0x03ff), 1023.0 * 2f64.powi(-24));
    assert_eq!(half_to_f64(0x0400), 2f64.powi(-14));
    assert_eq!(half_to_f64(0x7bff), 65504.0);
    assert_eq!(half_to_f64(0xffff3c00), 1.0);
    assert!(half_to_f64(0x8000).is_sign_negative());
    for base in [0, 200] {
        let (one, negative, nan) = if base == 0 {
            (1, 0x80000001, 0x7f800001)
        } else {
            (1, 0x8001, 0x7c01)
        };
        assert!(predicate(base + 1, negative, 0));
        assert!(predicate(base + 4, one, 0));
        for relation in 0..16 {
            let op = if base == 0 {
                relation
            } else if relation < 8 {
                200 + relation
            } else {
                224 + relation
            };
            for (a, b) in [(nan, 0), (0, nan), (nan, nan)] {
                assert_eq!(predicate(op, a, b), relation >= 8, "op={op}");
            }
        }
    }
}
// Export the low VCC mask to low-half lanes and high VCC to high-half lanes.
// Values are checked separately, avoiding a lossy XOR/hash of the two halves.
fn both_halves(mut code: Vec<u8>, wave64: bool) -> Vec<u8> {
    if wave64 {
        code.truncate(code.len() - 16);
        for word in [
            0x7e08026bu32,
            0xbefe0380,
            0x7e060304,
            0xbefe03c1,
            0xe0702000,
            0x80010300,
            0xbbfd0000,
            0xbf810000,
        ] {
            code.extend(word.to_le_bytes());
        }
    }
    code
}
fn projected_expected(op: u32, input: &[u32], wave64: bool, case: Case) -> Vec<u32> {
    let low = expected(op, input, wave64, case, false, false);
    let high = if wave64 {
        expected(op, input, true, case, true, false)
    } else {
        vec![0; input.len()]
    };
    low.into_iter()
        .enumerate()
        .map(|(i, value)| {
            if wave64 && i % 64 >= 32 {
                high[i]
            } else {
                value
            }
        })
        .collect()
}
fn cross_product_program(
    wide: bool,
    op: u32,
    wave64: bool,
    exec: u64,
    alias: bool,
    exec_check: bool,
) -> Vec<u8> {
    let case = Case {
        rhs: 0,
        exec,
        alias,
        repeat: true,
    };
    let code = program(wide, op, wave64, case, false, exec_check);
    let mut code = if exec_check {
        code
    } else {
        both_halves(code, wave64)
    };
    // READFIRSTLANE captures raw input bits at the start of this guest wave;
    // move s8 to v2 before any comparison or overwrite.
    code[12..20].copy_from_slice(
        &[0x7e100501u32, 0x7e040208]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    code
}
#[test]
fn all_fifty_runtime_rhs_programs_lift_without_gpu_execution() {
    assert_eq!(forms().len(), 50);
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            for (exec, alias, exec_check) in scenarios() {
                let shader = compile_with_wave_config(
                    Gfx1030,
                    &cross_product_program(wide, op, wave64, exec, alias, exec_check),
                    config(wave64),
                )
                .unwrap_or_else(|e| panic!("wide={wide} op={op} wave64={wave64}: {e}"));
                assert!(
                    shader.msl.len() < 128 * 1024,
                    "source grew to {} bytes",
                    shader.msl.len()
                );
                assert!(shader.msl.matches("for (uint lane").count() <= 8);
            }
        }
    }
}
fn scenarios() -> [(u64, bool, bool); 5] {
    [
        (u64::MAX, false, false),
        (0x80000001_55555555, false, false),
        (0, false, false),
        (u64::MAX, true, false),
        (0x55555555_80000001, false, true),
    ]
}
#[test]
#[ignore = "requires native Metal"]
fn native_fifty_float_forms_runtime_rhs_cross_product_masks_and_exec() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            let width = if wave64 { 64 } else { 32 };
            // Every form executes with full masks in both wave sizes. Extra state
            // cases sample each encoding/domain plus ordered/unordered predicates.
            let state_cases = scenarios();
            let count = if [
                (false, 7),
                (false, 8),
                (false, 201),
                (false, 237),
                (true, 10),
                (true, 205),
            ]
            .contains(&(wide, op))
            {
                state_cases.len()
            } else {
                1
            };
            for &(exec, alias, exec_check) in &state_cases[..count] {
                let shader = compile_with_wave_config(
                    Gfx1030,
                    &cross_product_program(wide, op, wave64, exec, alias, exec_check),
                    config(wave64),
                )
                .unwrap();
                // A 13-lane launch must exclude absent lanes from constant-true,
                // unordered and negated masks as well as ordinary comparisons.
                // Reuse the runtime-RHS shader, including for both e32/e64 forms.
                if !wave64 && exec == u64::MAX && !alias && !exec_check {
                    let partial_rhs = if op < 16 {
                        [0, 0x7f800001, 0x80000001, 0x7fc12345]
                    } else {
                        [0xffff0000, 0xabcd7c01, 0x12348001, 0xffff0001]
                    };
                    for rhs in partial_rhs {
                        for rotation in [0, 12] {
                            let mut input: Vec<_> = (0..13)
                                .map(|i| inputs(op)[(i + rotation) % inputs(op).len()])
                                .collect();
                            input[0] = rhs;
                            let case = Case {
                                rhs,
                                exec,
                                alias,
                                repeat: true,
                            };
                            let want = projected_expected(op, &input, false, case);
                            assert!(want.iter().all(|mask| mask & !0x1fff == 0));
                            assert_eq!(
                                gpu.run_compiled_words(&shader, &input).unwrap(),
                                want,
                                "partial13 wide={wide} op={op} rhs={rhs:08x} rotation={rotation}"
                            );
                        }
                    }
                }
                // All RHS values are separate guest waves in one dispatch, not separate pipelines.
                for rotation in [0, 7] {
                    let mut input = Vec::new();
                    let mut want = Vec::new();
                    for &rhs in inputs(op) {
                        let mut wave: Vec<_> = (0..width)
                            .map(|i| inputs(op)[(i + rotation) % inputs(op).len()])
                            .collect();
                        wave[0] = rhs;
                        let case = Case {
                            rhs,
                            exec,
                            alias,
                            repeat: true,
                        };
                        want.extend(if exec_check {
                            expected(op, &wave, wave64, case, false, true)
                        } else {
                            projected_expected(op, &wave, wave64, case)
                        });
                        input.extend(wave);
                    }
                    assert_eq!(
                        gpu.run_compiled_words(&shader, &input).unwrap(),
                        want,
                        "wide={wide} op={op} wave64={wave64} exec={exec:016x} alias={alias} exec_check={exec_check} rotation={rotation}"
                    );
                }
            }
        }
    }
}
