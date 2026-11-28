// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../independent_ref.rs"]
mod independent_ref;
use xenora_shader::{Architecture::Gfx1030, compile};
fn encoding(byte: u32, wide: bool, dst: u32, src: u32) -> Vec<u32> {
    if wide {
        vec![0xd4000000 | (384 + byte) << 16 | dst, 0x02010000 | src]
    } else {
        vec![0x7e000000 | dst << 17 | byte << 9 | src]
    }
}
fn program(byte: u32, wide: bool, dst: u32, mask: u32) -> Vec<u8> {
    let mut words = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
    if dst != 1 {
        words.extend([0x7e0002ff | dst << 17, 0x13579bdf]);
    }
    words.extend([0xbefe03ff, mask]);
    words.extend(encoding(byte, wide, dst, 257));
    words.extend([
        0xbefe03c1,
        0xe0702000,
        0x80010000 | dst << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[path = "../../../fixtures/rdna2/float-convert-cases.rs"]
mod cases;
fn check(gpu: Option<&xenora_metal::NativeCompute>) {
    for op in cases::OPS {
        for wide in [false, true] {
            for dst in [1, 3, 255] {
                for mask in [u32::MAX, 0x80000005, 0] {
                    let input: Vec<u32> = cases::ROWS.iter().map(|r| r.0).collect();
                    let expected: Vec<u32> = input
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let old = if dst == 1 { v } else { 0x13579bdf };
                            if mask & (1 << (i % 32)) == 0 {
                                old
                            } else {
                                (if matches!(op, 10 | 80 | 81) {
                                    old & 0xffff0000
                                } else {
                                    0
                                }) | cases::ROWS[i].1
                                    [cases::OPS.iter().position(|&x| x == op).unwrap()]
                            }
                        })
                        .collect();
                    let code = program(op, wide, dst, mask);
                    assert_eq!(
                        xenora_ref::execute(&code, &input).unwrap(),
                        expected,
                        "op={op}"
                    );
                    assert_eq!(
                        independent_ref::execute(&code, &input).unwrap(),
                        expected,
                        "op={op}"
                    );
                    let shader = compile(Gfx1030, &code).unwrap();
                    if let Some(gpu) = gpu {
                        assert_eq!(
                            gpu.run_compiled_words(&shader, &input).unwrap(),
                            expected,
                            "op={op} wide={wide} dst={dst}"
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn float_convert_known_answers_aliases_masks() {
    check(None);
}
fn sweep(gpu: Option<&xenora_metal::NativeCompute>) {
    for op in cases::OPS {
        for wide in [false, true] {
            let code = program(op, wide, 1, u32::MAX);
            let shader = compile(Gfx1030, &code).unwrap();
            let input: Vec<u32> = if matches!(op, 11 | 80 | 81) {
                (0..65536).map(|x| ((65535 - x) << 16) | x).collect()
            } else {
                let mut values: Vec<u32> = (0..256)
                    .flat_map(|e| {
                        [
                            0, 1, 0xfff, 0x1000, 0x1001, 0x1fff, 0x2000, 0x3fffff, 0x400000,
                            0x400001, 0x7ffffe, 0x7fffff,
                        ]
                        .into_iter()
                        .flat_map(move |m| [0, 0x80000000].map(|s| s | (e << 23) | m))
                    })
                    .collect();
                if op == 10 {
                    // Test inputs only: midpoints between adjacent positive finite halves,
                    // their neighboring FP32 words, and the corresponding negative values.
                    let value = |h: u32| {
                        let exponent = h / 1024;
                        let fraction = h % 1024;
                        if exponent == 0 {
                            f64::from(fraction) * 2f64.powi(-24)
                        } else {
                            f64::from(1024 + fraction) * 2f64.powi(exponent as i32 - 25)
                        }
                    };
                    for h in 0..0x7bff {
                        let midpoint = ((value(h) + value(h + 1)) / 2.0) as f32;
                        let bits = midpoint.to_bits();
                        for word in [bits - 1, bits, bits + 1] {
                            values.extend([word, word | 0x80000000]);
                        }
                    }
                }
                let mut state = 0x13579bdfu32;
                for _ in 0..16384 {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    values.push(state);
                }
                values
            };
            for input in input.chunks(4096) {
                let expected = xenora_ref::execute(&code, input).unwrap();
                assert_eq!(
                    independent_ref::execute(&code, input).unwrap(),
                    expected,
                    "op={op}"
                );
                if let Some(gpu) = gpu {
                    assert_eq!(
                        gpu.run_compiled_words(&shader, input).unwrap(),
                        expected,
                        "op={op} wide={wide}"
                    );
                }
            }
        }
    }
}
#[test]
fn exhaustive_half_inputs_and_full_word_boundaries() {
    sweep(None);
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_float_convert() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    check(Some(&gpu));
    sweep(Some(&gpu));
}
#[test]
fn rejects_uninitialized_retained_half() {
    for op in cases::OPS {
        for wide in [false, true] {
            let mut code = program(op, wide, 3, u32::MAX);
            code.drain(12..20);
            assert_eq!(compile(Gfx1030, &code).is_err(), matches!(op, 10 | 80 | 81));
            assert_eq!(
                xenora_ref::execute(&code, &[0]).is_err(),
                matches!(op, 10 | 80 | 81)
            );
            assert_eq!(
                independent_ref::execute(&code, &[0]).is_err(),
                matches!(op, 10 | 80 | 81)
            );
        }
    }
}
#[test]
fn all_decoders_reject_modifiers() {
    for op in cases::OPS {
        for bit in (8..16).chain(41..64) {
            let mut code = program(op, true, 1, u32::MAX);
            code[20 + bit / 8] ^= 1 << (bit % 8);
            assert!(compile(Gfx1030, &code).is_err());
            assert!(xenora_ref::execute(&code, &[0]).is_err());
            assert!(independent_ref::execute(&code, &[0]).is_err());
        }
    }
}
#[test]
fn rejects_guest_mode_changes() {
    for instruction in [0xbfa40000u32, 0xbfa50000, 0xbfa5000f] {
        let mut code = instruction.to_le_bytes().to_vec();
        code.extend(program(10, false, 1, u32::MAX));
        assert!(compile(Gfx1030, &code).is_err());
        assert!(xenora_ref::execute(&code, &[1]).is_err());
        assert!(independent_ref::execute(&code, &[1]).is_err());
    }
}
