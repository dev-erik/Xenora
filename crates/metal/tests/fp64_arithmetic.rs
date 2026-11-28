// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(feature = "gpu-tests")]
fn program(bits: u64, n: i32, dst: u32, high: bool) -> Vec<u8> {
    let words = [
        0x7e0202ff,
        bits as u32, // v1: low word
        0x7e0402ff,
        (bits >> 32) as u32, // v2: high word
        0x7e0602ff,
        n as u32, // v3: exponent
        0xd5680000 | dst,
        257 | 259 << 9 | 128 << 18,
        0xe0702000,
        0x80010000 | (dst + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ];
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}
// Literal binary64 answers derived from powers of two and nearest-even ties.
const CASES: &[(u64, i32, u64)] = &[
    (0x3ff0000000000000, 1, 0x4000000000000000),
    (0x3ff0000000000001, 0, 0x3ff0000000000001),
    (0x0000000000000001, 52, 0x0010000000000000),
    (0x000fffffffffffff, 1, 0x001ffffffffffffe),
    (0x0010000000000000, -1, 0x0008000000000000),
    (0x001fffffffffffff, -1, 0x0010000000000000),
    (0x0010000000000000, -52, 1),
    (0x0010000000000000, -53, 0),
    (0x0010000000000001, -53, 1),
    (1, -1, 0),
    (3, -1, 2),
    (5, -1, 2),
    (0x8000000000000001, -1, 0x8000000000000000),
    (0x7fefffffffffffff, 1, 0x7ff0000000000000),
    (0xffefffffffffffff, 1, 0xfff0000000000000),
    (0x7fefffffffffffff, -2097, 2),
    (0x7fefffffffffffff, -2098, 1),
    (0x7fefffffffffffff, -2099, 0),
    (1, i32::MAX, 0x7ff0000000000000),
    (0xbff0000000000000, i32::MIN, 0x8000000000000000),
    (0, i32::MAX, 0),
    (0x8000000000000000, i32::MIN, 0x8000000000000000),
    (0xfff0000000000000, i32::MIN, 0xfff0000000000000),
    (0x7ff0000000000042, 1, 0x7ff8000000000042),
    (0xfff8000000000042, -1, 0xfff8000000000042),
];

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn ldexp_binary64_exact_readback() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for &(bits, n, expected) in CASES {
        for dst in [1, 2, 3, 4] {
            for high in [false, true] {
                let code = program(bits, n, dst, high);
                let shader =
                    xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).unwrap();
                let actual = gpu
                    .run_words(&shader.msl, xenora_shader::ENTRY_POINT, &[0; 32])
                    .unwrap();
                let word = (expected >> if high { 32 } else { 0 }) as u32;
                assert_eq!(
                    actual,
                    vec![word; 32],
                    "bits={bits:016x} n={n} dst={dst} high={high}"
                );
                assert_eq!(actual, xenora_ref::execute(&code, &[0; 32]).unwrap());
            }
        }
    }
}

fn arithmetic_program(op: u32, args: [u64; 3], dst: u32, high: bool) -> Vec<u8> {
    let mut words = Vec::new();
    for (i, bits) in args.into_iter().enumerate() {
        for part in 0..2 {
            let reg = 1 + i as u32 * 2 + part;
            words.extend([0x7e0002ff | reg << 17, (bits >> (part * 32)) as u32]);
        }
    }
    words.extend([
        0xd4000000 | op << 16 | dst,
        257 | 259 << 9 | (if matches!(op, 332 | 352) { 261 } else { 128 }) << 18,
        0xe0702000,
        0x80010000 | (dst + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

// Exact literal answers; these do not use the host reference to generate expected bits.
const ARITHMETIC: &[(u32, [u64; 3], u64)] = &[
    (
        352,
        [0x3ff0000000000042, 0xbff0000000000000, 0x3ff0000000000000],
        0xbff0000000000042,
    ),
    (
        352,
        [0, 0x7ff0000000000041, 0xfff0000000000042],
        0xfff8000000000042,
    ),
    (
        352,
        [0, 0x7ff0000000000041, 0x3ff0000000000000],
        0x7ff8000000000041,
    ),
    (352, [0, 0x8000000000000000, 0], 0xfff8000000000000),
    (
        352,
        [0, 0xfff0000000000000, 0x7ff0000000000000],
        0xfff8000000000000,
    ),
    (
        352,
        [0, 0x8000000000000000, 0x3ff0000000000000],
        0xfff0000000000000,
    ),
    (
        352,
        [0, 0xbff0000000000000, 0x7ff0000000000000],
        0xfff0000000000000,
    ),
    (
        352,
        [1, 0xfff0000000000000, 0x3ff0000000000000],
        0x8000000000000000,
    ),
    (352, [1, 0xbff0000000000000, 0], 0x8000000000000000),
    // Effective normalized exponents: minsub / 2 is threshold, / 4 is below.
    (352, [1, 0x4000000000000000, 1], 1),
    (352, [1, 0x4010000000000000, 1], 0),
    (352, [1, 0xc010000000000000, 1], 0x8000000000000000),
    (352, [7, 0x000fffffffffffff, 1], 7),
    (
        352,
        [0x7ff0000000000042, 0xbff0000000000000, 0x3ff0000000000000],
        0xfff0000000000042,
    ),
    (
        356,
        [0x3ff0000000000000, 0x3ca0000000000000, 0],
        0x3ff0000000000000,
    ), // half ULP, even
    (
        356,
        [0x3ff0000000000001, 0x3ca0000000000000, 0],
        0x3ff0000000000002,
    ), // half ULP, odd
    (356, [0x3ff0000000000000, 0xbff0000000000000, 0], 0),
    (
        356,
        [0x8000000000000000, 0x8000000000000000, 0],
        0x8000000000000000,
    ),
    (356, [0x8000000000000000, 0, 0], 0),
    (356, [1, 1, 0], 2),
    (
        356,
        [0x0010000000000000, 0x8000000000000001, 0],
        0x000fffffffffffff,
    ),
    (
        356,
        [0x7fefffffffffffff, 0x7c90000000000000, 0],
        0x7ff0000000000000,
    ),
    (
        356,
        [0x7ff0000000000000, 0xfff0000000000000, 0],
        0x7ff8000000000000,
    ),
    (
        357,
        [0x3ff0000000000001, 0x3ff0000000000001, 0],
        0x3ff0000000000002,
    ),
    (357, [1, 0x3fe0000000000000, 0], 0),
    (357, [3, 0x3fe0000000000000, 0], 2),
    (357, [5, 0x3fe0000000000000, 0], 2),
    (
        357,
        [0x8000000000000001, 0x3fe0000000000000, 0],
        0x8000000000000000,
    ),
    (
        357,
        [0x0010000000000000, 0x3fefffffffffffff, 0],
        0x0010000000000000,
    ),
    (
        357,
        [0x8000000000000000, 0x3ff0000000000000, 0],
        0x8000000000000000,
    ),
    (357, [0x8000000000000000, 0xbff0000000000000, 0], 0),
    (
        357,
        [0x7fefffffffffffff, 0x4000000000000000, 0],
        0x7ff0000000000000,
    ),
    (357, [0, 0x7ff0000000000000, 0], 0x7ff8000000000000),
    // FMA retains the low product bits and avoids intermediate overflow.
    (
        332,
        [0x3ff0000000000001, 0x3feffffffffffffe, 0xbff0000000000000],
        0xb970000000000000,
    ),
    (
        332,
        [0x7fefffffffffffff, 0x4000000000000000, 0xffefffffffffffff],
        0x7fefffffffffffff,
    ),
    (332, [1, 0x3fe0000000000000, 1], 2),
    (332, [1, 1, 0x3ff0000000000000], 0x3ff0000000000000),
    (
        332,
        [0x8000000000000000, 0x3ff0000000000000, 0x8000000000000000],
        0x8000000000000000,
    ),
    (332, [0x8000000000000000, 0x3ff0000000000000, 0], 0),
    (
        332,
        [0x3ff0000000000000, 0x3ff0000000000000, 0xbff0000000000000],
        0,
    ),
    (
        332,
        [0x7ff0000000000000, 0x3ff0000000000000, 0xfff0000000000000],
        0x7ff8000000000000,
    ),
    (
        332,
        [0, 0x7ff0000000000000, 0x3ff0000000000000],
        0x7ff8000000000000,
    ),
    (
        332,
        [0x7ff0000000000001, 0x3ff0000000000000, 0],
        0x7ff8000000000000,
    ),
    (358, [0, 0x8000000000000000, 0], 0x8000000000000000),
    (359, [0x8000000000000000, 0, 0], 0),
    (
        358,
        [0xbff0000000000000, 0xc000000000000000, 0],
        0xc000000000000000,
    ),
    (
        359,
        [0xbff0000000000000, 0xc000000000000000, 0],
        0xbff0000000000000,
    ),
    (358, [1, 2, 0], 1),
    (359, [1, 2, 0], 2),
    (
        358,
        [0xfff0000000000000, 0x7ff0000000000000, 0],
        0xfff0000000000000,
    ),
    (
        359,
        [0xfff0000000000000, 0x7ff0000000000000, 0],
        0x7ff0000000000000,
    ),
    (
        358,
        [0x7ff8000000000042, 0x3ff0000000000000, 0],
        0x3ff0000000000000,
    ),
    (
        359,
        [0x3ff0000000000000, 0xfff8000000000042, 0],
        0x3ff0000000000000,
    ),
    (
        358,
        [0x7ff8000000000042, 0xfff8000000000043, 0],
        0xfff8000000000043,
    ),
    (
        359,
        [0x7ff0000000000042, 0xfff0000000000043, 0],
        0x7ff8000000000042,
    ),
    (
        358,
        [0x7ff8000000000042, 0xfff0000000000043, 0],
        0xfff8000000000043,
    ),
];

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn arithmetic_binary64_exact_readback() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for &(op, args, expected) in ARITHMETIC {
        for dst in [2, 4, 6, 7] {
            for high in [false, true] {
                let code = arithmetic_program(op, args, dst, high);
                let shader =
                    xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).unwrap();
                let actual = gpu
                    .run_words(&shader.msl, xenora_shader::ENTRY_POINT, &[0; 32])
                    .unwrap();
                let word = (expected >> if high { 32 } else { 0 }) as u32;
                assert_eq!(
                    actual,
                    vec![word; 32],
                    "op={op} args={args:x?} dst={dst} high={high}"
                );
                assert_eq!(actual, xenora_ref::execute(&code, &[0; 32]).unwrap());
            }
        }
    }
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn arithmetic_runtime_inputs_against_independent_reference() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let seed_shader = xenora_shader::compile(
        xenora_shader::Architecture::Gfx1030,
        &arithmetic_program(332, [1; 3], 7, false),
    )
    .unwrap();
    let helpers = seed_shader
        .msl
        .split_once("kernel void xenora_compute(")
        .unwrap()
        .0;
    let source = format!(
        "{helpers}\n{}",
        r#"
    kernel void fp64_runtime(device const uint *input [[buffer(0)]],
        device uint *output [[buffer(1)]], uint index [[thread_position_in_grid]]) {
        uint base = (index / 6u) * 6u;
        ulong a = ulong(input[base]) | (ulong(input[base + 1u]) << 32u);
        ulong b = ulong(input[base + 2u]) | (ulong(input[base + 3u]) << 32u);
        ulong c = ulong(input[base + 4u]) | (ulong(input[base + 5u]) << 32u);
        uint ops[6] = {332u, 352u, 356u, 357u, 358u, 359u};
        ulong result = xenora_fp64_arithmetic(ops[(index / 6u) % 6u], a, b, c);
        uint part = index % 6u;
        output[index] = part == 0u ? uint(result) : (part == 1u ? uint(result >> 32u) : 0u);
    }
    "#
    );
    let mut state = 0x9e3779b97f4a7c15u64;
    let mut input = Vec::new();
    let mut expected = Vec::new();
    for i in 0..256 {
        let args = std::array::from_fn(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        });
        for bits in args {
            input.extend([bits as u32, (bits >> 32) as u32]);
        }
        let op = [332, 352, 356, 357, 358, 359][i % 6];
        for high in [false, true] {
            expected.push(
                xenora_ref::execute(&arithmetic_program(op, args, 7, high), &[0]).unwrap()[0],
            );
        }
        expected.extend([0; 4]);
    }
    assert_eq!(
        gpu.run_words(&source, "fp64_runtime", &input).unwrap(),
        expected
    );
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn ldexp_runtime_exponent_sweep() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let seed = xenora_shader::compile(
        xenora_shader::Architecture::Gfx1030,
        &program(1, 0, 4, false),
    )
    .unwrap();
    let helpers = seed
        .msl
        .split_once("kernel void xenora_compute(")
        .unwrap()
        .0;
    let source = format!(
        "{helpers}\n{}",
        r#"
    kernel void ldexp_runtime(device const uint *input [[buffer(0)]],
        device uint *output [[buffer(1)]], uint index [[thread_position_in_grid]]) {
        uint base = (index / 3u) * 3u;
        ulong a = ulong(input[base]) | (ulong(input[base + 1u]) << 32u);
        ulong result = xenora_wide_math(360u, a, ulong(input[base + 2u]));
        uint part = index % 3u;
        output[index] = part == 0u ? uint(result) : (part == 1u ? uint(result >> 32u) : 0u);
    }
    "#
    );
    let mut input = Vec::new();
    let mut expected = Vec::new();
    for bits in [
        1u64,
        3,
        0x000fffffffffffff,
        0x0010000000000000,
        0x001fffffffffffff,
        0x3ff0000000000001,
        0x7fefffffffffffff,
        0x8000000000000001,
    ] {
        for exponent in [
            i32::MIN,
            -2099,
            -2098,
            -1075,
            -1074,
            -1023,
            -1022,
            -54,
            -53,
            -52,
            -1,
            0,
            1,
            52,
            1023,
            1074,
            i32::MAX,
        ] {
            input.extend([bits as u32, (bits >> 32) as u32, exponent as u32]);
            for high in [false, true] {
                expected
                    .push(xenora_ref::execute(&program(bits, exponent, 4, high), &[0]).unwrap()[0]);
            }
            expected.push(0);
        }
    }
    assert_eq!(
        gpu.run_words(&source, "ldexp_runtime", &input).unwrap(),
        expected
    );
}
