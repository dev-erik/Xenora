// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
const OPS: [u32; 8] = [258, 1014, 1019, 1032, 1033, 1034, 351, 863];
fn code(op: u32, d: u32, b: u32, c: u32, mask: u32) -> Vec<u8> {
    let mut w = vec![
        0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0402ff, b, 0x7e0602ff, c,
    ];
    if d == 255 {
        w.extend([0x7ffe02ff, 0xabcd1234]);
    }
    w.extend([0xbefe03ff, mask]);
    if op == 258 {
        w.push(2 << 25 | d << 17 | 2 << 9 | 257);
    } else if op >= 1000 {
        w.extend([
            0xcc000000 | (op - 1000) << 16 | d | if op < 1032 { 0x4000 } else { 0 },
            257 | 258 << 9 | 259 << 18 | if op < 1032 { 0x18000000 } else { 0 },
        ]);
    } else {
        w.extend([0xd4000000 | op << 16 | d, 257 | 258 << 9 | 259 << 18]);
    }
    w.extend([
        0xbefe03c1,
        0xe0702000,
        0x80010000 | d << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}
// Hand-derived literal answers. F16 destinations retain the untouched half.
const ANSWERS: &[(u32, u32, u32, u32, u32)] = &[
    (258, 0x3c003c00, 0x40004000, 0x3f800000, 0x40a00000),
    (1019, 0x3c003c00, 0x40004000, 0xbf800000, 0x40400000),
    (1019, 0xbc003c00, 0x3c003c00, 0x3f800000, 0x3f800000),
    (1014, 0x3c003c00, 0x40004000, 0xbc003c00, 0x3c004200),
    (1014, 0xbe003e00, 0x39563956, 0x80010001, 0xbc013c01),
    (1032, 0x3f800001, 0x3f7ffffe, 0xbf800000, 0xa8800000),
    (1033, 0x3f801000, 0x3f800000, 0x33800000, 0x33803c01),
    (1034, 0x3f801000, 0x3f800000, 0x33800000, 0x3c010000),
    (1033, 0x3f801000, 0x3f800000, 0, 0x00003c00),
    (1034, 0x3f801000, 0x3f800000, 0, 0x3c000000),
    (351, 0x3f000000, 0xc0000000, 0x3f800000, 0xbf000000),
    (351, 0x12345678, 0, 0, 0xffc00000),
    (351, 0, 0x80000000, 0x3f800000, 0xff800000),
    (351, 0, 0x7f800000, 0x3f800000, 0),
    (351, 0, 0x7f800001, 0xff800123, 0xffc00123),
    (863, 0xdead3800, 0xc000, 0x12343c00, 0x1234b800),
    (863, 0, 0, 0xabcd0000, 0xabcdfe00),
    (863, 0, 0x7c01, 0x1234fc03, 0x1234fe03),
];
fn compare(got: &[u32], want: &[u32]) {
    assert_eq!(got, want);
}
fn literals(gpu: Option<&xenora_metal::NativeCompute>) {
    for &(op, a, b, c, want) in ANSWERS {
        let bytes = code(op, 3, b, c, u32::MAX);
        assert_eq!(
            xenora_ref::execute(&bytes, &[a]).unwrap(),
            [want],
            "op={op}"
        );
        let shader = compile(Gfx1030, &bytes).unwrap();
        if let Some(gpu) = gpu {
            compare(
                &gpu.run_compiled_words(&shader, &[a; 35]).unwrap(),
                &[want; 35],
            );
        }
    }
}
#[test]
fn literal_answers_and_single_rounding() {
    literals(None);
}
fn aliases(gpu: Option<&xenora_metal::NativeCompute>) {
    let values = [
        0, 0x80000000, 1, 0x00010001, 0x3f801000, 0x3c003c00, 0xbc003e00, 0x7c007e01, 0x7f800000,
        0x7f800001, 0xffc00123,
    ];
    for op in OPS {
        for (b, c) in [
            (0x3f800000, 0x33800000),
            (0x39563956, 0x80010001),
            (0x7f800001, 0xff800123),
        ] {
            for d in [1, 2, 3, 255] {
                for mask in [u32::MAX, 0x80000005, 0] {
                    let bytes = code(op, d, b, c, mask);
                    let input: Vec<_> = (0..35).map(|i| values[i % values.len()]).collect();
                    let expected = xenora_ref::execute(&bytes, &input).unwrap();
                    let shader = compile(Gfx1030, &bytes).unwrap();
                    if mask == 0 {
                        let old = match d {
                            1 => input.clone(),
                            2 => vec![b; 35],
                            3 => vec![c; 35],
                            _ => vec![0xabcd1234; 35],
                        };
                        assert_eq!(expected, old);
                    }
                    if let Some(gpu) = gpu {
                        compare(&gpu.run_compiled_words(&shader, &input).unwrap(), &expected);
                    }
                }
            }
        }
    }
}
#[test]
fn captures_aliases_preserves_halves_and_inactive_lanes() {
    aliases(None);
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_final_packed() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    literals(Some(&gpu));
    aliases(Some(&gpu));
    let halves: Vec<_> = (0..65536u32).map(|h| h | ((65535 - h) << 16)).collect();
    let mut floats: Vec<_> = (0..256u32)
        .flat_map(|e| {
            [0, 1, 0x3fffff, 0x400000, 0x7fffff]
                .into_iter()
                .flat_map(move |m| [e << 23 | m, 0x80000000 | e << 23 | m])
        })
        .collect();
    let mut seed = 0x81249adeu32;
    for _ in 0..4096 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        floats.push(seed);
    }
    for op in OPS {
        for (b, c) in [
            (0x3f800000, 0x33800000),
            (0x39563956, 0x80010001),
            (0x7f800001, 0xff800123),
        ] {
            let bytes = code(op, 3, b, c, u32::MAX);
            let shader = compile(Gfx1030, &bytes).unwrap();
            for input in (if matches!(op, 258 | 1014 | 1019 | 863) {
                &halves
            } else {
                &floats
            })
            .chunks(4096)
            {
                let want = xenora_ref::execute(&bytes, input).unwrap();
                compare(&gpu.run_compiled_words(&shader, input).unwrap(), &want);
            }
        }
    }
}

fn reciprocal(gpu: Option<&xenora_metal::NativeCompute>) {
    let input = [
        0, 0x80000000, 1, 0x80000001, 0x3f800000, 0xc0000000, 0x7f800000, 0xff800000,
    ];
    let want = [
        0x7f800000, 0xff800000, 0x7f800000, 0xff800000, 0x3f800000, 0xbf000000, 0, 0x80000000,
    ];
    for wide in [false, true] {
        for d in [1, 255] {
            for mask in [u32::MAX, 0x55555555, 0] {
                let mut words = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
                if d == 255 {
                    words.extend([0x7ffe02ff, 0xabcd1234]);
                }
                words.extend([0xbefe03ff, mask]);
                if wide {
                    words.extend([0xd5ab0000 | d, 257 | 128 << 9 | 128 << 18]);
                } else {
                    words.push(0x7e005600 | d << 17 | 257);
                }
                words.extend([
                    0xbefe03c1,
                    0xe0702000,
                    0x80010000 | d << 8,
                    0xbbfd0000,
                    0xbf810000,
                ]);
                let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
                let expected: Vec<_> = want
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| {
                        if mask & (1 << i) != 0 {
                            v
                        } else if d == 1 {
                            input[i]
                        } else {
                            0xabcd1234
                        }
                    })
                    .collect();
                assert_eq!(xenora_ref::execute(&bytes, &input).unwrap(), expected);
                let shader = compile(Gfx1030, &bytes).unwrap();
                if let Some(gpu) = gpu {
                    assert_eq!(gpu.run_compiled_words(&shader, &input).unwrap(), expected);
                }
            }
        }
    }
}
#[test]
fn reciprocal_numeric_contract() {
    reciprocal(None);
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_reciprocal_numeric_contract() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    reciprocal(Some(&xenora_metal::NativeCompute::new().unwrap()));
}
