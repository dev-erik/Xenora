// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(dead_code)]
#[path = "../../../fixtures/rdna2/float-math-cases.rs"]
mod cases;
#[path = "../independent_ref.rs"]
mod independent_ref;
use xenora_shader::{Architecture::Gfx1030, compile};
fn encoding(op: u32, wide: bool, dst: u32) -> Vec<u32> {
    let n = cases::arity(op);
    if wide {
        vec![
            0xd4000000 | op << 16 | dst,
            257 | (if n >= 2 { 258 } else { 128 }) << 9 | (if n == 3 { 259 } else { 128 }) << 18,
        ]
    } else if n == 1 {
        vec![0x7e000000 | dst << 17 | (op - 384) << 9 | 257]
    } else {
        vec![(op - 256) << 25 | dst << 17 | 2 << 9 | 257]
    }
}
fn program(op: u32, wide: bool, dst: u32, mask: u32, b: u32, c: u32) -> (Vec<u8>, usize) {
    let mut words = vec![
        0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0402ff, b, 0x7e0602ff, c,
    ];
    if dst == 255 {
        words.extend([0x7ffe02ff, 0x13579bdf]);
    }
    words.extend([0xbefe03ff, mask]);
    let offset = words.len() * 4;
    words.extend(encoding(op, wide, dst));
    words.extend([
        0xbefe03c1,
        0xe0702000,
        0x80010000 | dst << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    (
        words.into_iter().flat_map(u32::to_le_bytes).collect(),
        offset,
    )
}
fn check(gpu: Option<&xenora_metal::NativeCompute>) {
    for &(op, wide) in cases::FORMS {
        let index = cases::OPS.iter().position(|&x| x == op).unwrap();
        for (row, &(a, b, c, answers)) in cases::ROWS.iter().enumerate() {
            for dst in [1, 2, 3, 255] {
                for &mask in if row == 0 {
                    &[u32::MAX, 0x80000005, 0][..]
                } else {
                    &[u32::MAX][..]
                } {
                    let old = match dst {
                        1 => a,
                        2 => b,
                        3 => c,
                        _ => 0x13579bdf,
                    };
                    let result = answers[index]
                        | if cases::retains(op) {
                            old & 0xffff0000
                        } else {
                            0
                        };
                    let input = vec![a; 35];
                    let expected: Vec<u32> = (0..35)
                        .map(|i| {
                            if mask & (1 << (i % 32)) != 0 {
                                result
                            } else {
                                old
                            }
                        })
                        .collect();
                    let (code, _) = program(op, wide, dst, mask, b, c);
                    let assert_words = |actual: Vec<u32>| {
                        assert_eq!(actual.len(), expected.len());
                        for (lane, (&got, &want)) in actual.iter().zip(&expected).enumerate() {
                            if mask & (1 << (lane % 32)) == 0 {
                                assert_eq!(got, want, "inactive lane retention");
                            }
                            assert!(
                                cases::equivalent(op, got, want),
                                "known op={op} wide={wide} dst={dst} row={row} got={got:08x} want={want:08x}"
                            );
                        }
                    };
                    assert_words(xenora_ref::execute(&code, &input).unwrap());
                    assert_words(independent_ref::execute(&code, &input).unwrap());
                    let shader = compile(Gfx1030, &code).unwrap();
                    if let Some(gpu) = gpu {
                        let actual = gpu.run_compiled_words(&shader, &input).unwrap();
                        for (&got, &want) in actual.iter().zip(&expected) {
                            assert!(
                                cases::numerical_match(op, a, got, want),
                                "native known op={op} a={a:08x} got={got:08x} want={want:08x}"
                            );
                        }
                    }
                }
            }
        }
    }
}
fn sweep(gpu: Option<&xenora_metal::NativeCompute>) {
    let full: Vec<u32> = (0..256)
        .flat_map(|e| {
            [0, 1, 0x3fffff, 0x400000, 0x400001, 0x7ffffe, 0x7fffff]
                .into_iter()
                .flat_map(move |m| [0, 0x80000000].map(|s| s | e << 23 | m))
        })
        .collect();
    let half: Vec<u32> = (0..65536).map(|h| ((65535 - h) << 16) | h).collect();
    for &(op, wide) in cases::FORMS {
        let h = cases::retains(op);
        let patterns: &[(u32, u32)] = if cases::arity(op) == 1 {
            &[(0, 0)]
        } else if matches!(op, 315 | 866) {
            &[(1, 0), (u32::MAX, 0), (0, 0)]
        } else if h {
            &[(0x3800, 0x4000), (0x7c01, 0xbc00), (0x7e45, 0xfc01)]
        } else {
            &[
                (0x3f000000, 0x40000000),
                (0x7f800001, 0xbf800000),
                (0x7fc12345, 0xff800001),
            ]
        };
        for &(b, c) in patterns {
            let (code, _) = program(op, wide, 1, u32::MAX, b, c);
            let shader = compile(Gfx1030, &code).unwrap();
            for input in (if h { &half } else { &full }).chunks(4096) {
                let expected = xenora_ref::execute(&code, input).unwrap();
                let assert_words = |actual: Vec<u32>| {
                    for ((&got, &want), &a) in actual.iter().zip(&expected).zip(input) {
                        assert!(
                            cases::equivalent(op, got, want),
                            "sweep op={op} wide={wide} input={a:08x} b={b:08x} c={c:08x} got={got:08x} want={want:08x}"
                        );
                    }
                };
                assert_words(independent_ref::execute(&code, input).unwrap());
                if let Some(gpu) = gpu {
                    let actual = gpu.run_compiled_words(&shader, input).unwrap();
                    for ((&got, &want), &a) in actual.iter().zip(&expected).zip(input) {
                        assert!(
                            cases::numerical_match(op, a, got, want),
                            "native sweep op={op} a={a:08x} b={b:08x} c={c:08x} got={got:08x} want={want:08x}"
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn known_answers_aliases_masks() {
    check(None);
}
#[test]
fn exhaustive_half_and_exponent_sweeps() {
    sweep(None);
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_float_math() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    check(Some(&gpu));
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_float_math_sweeps() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    sweep(Some(&gpu));
}
#[test]
fn rejects_modifiers_and_requires_initialized_retained_halves() {
    for &(op, wide) in cases::FORMS {
        let (mut code, _) = program(op, wide, 255, u32::MAX, 0, 0);
        code.drain(28..36);
        assert_eq!(compile(Gfx1030, &code).is_err(), cases::retains(op));
        assert_eq!(
            xenora_ref::execute(&code, &[0]).is_err(),
            cases::retains(op)
        );
        assert_eq!(
            independent_ref::execute(&code, &[0]).is_err(),
            cases::retains(op)
        );
        if wide {
            for bit in (8..16).chain(59..64) {
                let (mut code, offset) = program(op, wide, 1, u32::MAX, 0, 0);
                code[offset + bit / 8] ^= 1 << (bit % 8);
                assert!(compile(Gfx1030, &code).is_err());
                assert!(xenora_ref::execute(&code, &[0]).is_err());
                assert!(independent_ref::execute(&code, &[0]).is_err());
            }
        }
    }
}
#[test]
fn rejects_guest_mode_changes() {
    for &(op, wide) in cases::FORMS {
        for mode in [0xbfa40000u32, 0xbfa50000, 0xbfa5000f] {
            let mut code = mode.to_le_bytes().to_vec();
            code.extend(program(op, wide, 1, u32::MAX, 0, 0).0);
            assert!(compile(Gfx1030, &code).is_err());
            assert!(xenora_ref::execute(&code, &[0]).is_err());
            assert!(independent_ref::execute(&code, &[0]).is_err());
        }
    }
}

fn dense_transcendentals(gpu: Option<&xenora_metal::NativeCompute>) {
    let mut seed = 0x93a2f517u32;
    let random: Vec<u32> = (0..8192)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        })
        .collect();
    for op in [421, 423, 426, 430, 435] {
        let mut input = random.clone();
        if op == 421 {
            for i in -19200..=16384 {
                let bits = (i as f32 / 128.0).to_bits();
                input.extend([bits.wrapping_sub(1), bits, bits.wrapping_add(1)]);
            }
        }
        if op == 423 {
            input.extend((-16384..=16384).map(|i| (1.0 + i as f32 / 131072.0).to_bits()));
        }
        for wide in [false, true] {
            let (code, _) = program(op, wide, 1, u32::MAX, 0, 0);
            let shader = compile(Gfx1030, &code).unwrap();
            for words in input.chunks(4096) {
                let primary = xenora_ref::execute(&code, words).unwrap();
                let secondary = independent_ref::execute(&code, words).unwrap();
                for ((&a, &expected), &other) in words.iter().zip(&primary).zip(&secondary) {
                    assert!(
                        cases::numerical_match(op, a, other, expected),
                        "dense CPU op={op} a={a:08x}"
                    );
                }
                if let Some(gpu) = gpu {
                    let actual = gpu.run_compiled_words(&shader, words).unwrap();
                    for ((&a, &expected), &got) in words.iter().zip(&primary).zip(&actual) {
                        assert!(
                            cases::numerical_match(op, a, got, expected),
                            "dense native op={op} a={a:08x} got={got:08x} want={expected:08x}"
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn dense_transcendental_reference_boundaries() {
    dense_transcendentals(None);
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_float_math_dense() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    dense_transcendentals(Some(&xenora_metal::NativeCompute::new().unwrap()));
}
