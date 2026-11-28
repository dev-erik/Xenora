#![cfg(feature = "gpu-tests")]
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
#[ignore = "requires parent-coordinated native Metal validation"]
fn division_four_forms_exact_readback() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for &(op, args, numerator, input_flag, expected, output_flag) in CASES {
        let mask = if input_flag { u32::MAX } else { 0 };
        for part in [0, 1, 2] {
            if part == 1 && matches!(op, 365 | 367) {
                continue;
            }
            let code = program(op, args, numerator, Some(mask), 4, part);
            let compiled =
                xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).unwrap();
            let got = gpu
                .run_words(&compiled.msl, xenora_shader::ENTRY_POINT, &[0; 32])
                .unwrap();
            let word = if part == 2 {
                if op <= 366 {
                    if output_flag { u32::MAX } else { 0 }
                } else {
                    mask
                }
            } else {
                (expected >> (32 * part)) as u32
            };
            assert_eq!(got, vec![word; 32], "op={op} args={args:x?} part={part}");
            assert_eq!(got, xenora_ref::execute(&code, &[0; 32]).unwrap());
        }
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
#[ignore = "requires parent-coordinated native Metal validation"]
fn translated_nonuniform_scale_to_fmas_mask() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for single in [false, true] {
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
            let code = linked(single, part);
            let shader =
                xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).unwrap();
            let expected = xenora_ref::execute(&code, &input).unwrap();
            assert_eq!(
                gpu.run_words(&shader.msl, xenora_shader::ENTRY_POINT, &input)
                    .unwrap(),
                expected
            );
        }
    }
}

#[test]
#[ignore = "requires parent-coordinated native Metal validation"]
fn runtime_division_classification_and_fused_rounding_sweep() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let shader = xenora_shader::compile(
        xenora_shader::Architecture::Gfx1030,
        &program(367, [1; 3], false, Some(0), 10, 0),
    )
    .unwrap();
    let helpers = shader
        .msl
        .split_once("kernel void xenora_compute(")
        .unwrap()
        .0;
    let source = format!(
        "{helpers}\n{}",
        r#"
    kernel void division_runtime(device const uint *input [[buffer(0)]],
        device uint *output [[buffer(1)]], uint index [[thread_position_in_grid]]) {
        uint base = (index / 8u) * 8u, part = index % 8u;
        uint op = input[base];
        ulong a = ulong(input[base + 1u]) | (ulong(input[base + 2u]) << 32u);
        ulong b = ulong(input[base + 3u]) | (ulong(input[base + 4u]) << 32u);
        ulong c = ulong(input[base + 5u]) | (ulong(input[base + 6u]) << 32u);
        ulong2 result = xenora_division(op, a, b, c, input[base + 7u] != 0u);
        output[index] = part == 0u ? uint(result.x) : part == 1u ? uint(result.x >> 32u) :
            part == 2u ? uint(result.y) : 0u;
    }
    "#
    );
    let mut state = 0x243f6a8885a308d3u64;
    let mut input = Vec::new();
    let mut expected = Vec::new();
    for i in 0..256usize {
        let op = 365 + (i % 4) as u32;
        let single = matches!(op, 365 | 367);
        let mut args = std::array::from_fn(|j| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let exponents = if single {
                [0u64, 1, 22, 23, 24, 126, 127, 128, 254, 255]
            } else {
                [0, 1, 52, 53, 54, 1022, 1023, 1024, 2046, 2047]
            };
            let ex = exponents[(i / 4 + j * 3) % exponents.len()];
            if single {
                (state & 0x807fffff) | ex << 23
            } else {
                (state & 0x800fffffffffffff) | ex << 52
            }
        });
        let numerator = i % 3 == 0;
        if op <= 366 {
            args[0] = args[if numerator { 2 } else { 1 }];
        }
        let flag = (i / 4) % 2 != 0;
        input.push(op);
        for bits in args {
            input.extend([bits as u32, (bits >> 32) as u32]);
        }
        input.push(u32::from(flag));
        for part in 0..2 {
            expected.push(if part == 1 && single {
                0
            } else {
                xenora_ref::execute(
                    &program(op, args, numerator, Some(u32::from(flag)), 10, part),
                    &[0],
                )
                .unwrap()[0]
            });
        }
        expected.push(if op <= 366 {
            xenora_ref::execute(&program(op, args, numerator, Some(0), 10, 2), &[0]).unwrap()[0]
        } else {
            0
        });
        expected.extend([0; 5]);
    }
    assert_eq!(
        gpu.run_words(&source, "division_runtime", &input).unwrap(),
        expected
    );
}
