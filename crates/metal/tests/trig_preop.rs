// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(feature = "gpu-tests")]

// Independent literal answers from LLVM 23.1.6 constant folding:
// opt -passes=instcombine -S -mtriple=amdgcn-amd-amdhsa -mcpu=gfx1030
// intrinsic llvm.amdgcn.trig.preop.f64(double bitcast(E << 52), i32 selector).
// Columns are selectors 0, 1, 2. No production/reference evaluator supplies expectations.
// E <= 1077 uses shift 0; above it shift advances one bit per exponent.
// E = 1968 begins the extra 128-bit scaling, including E = 2047 (Inf/NaN).
const EXPONENT_CASES: &[(u32, [u64; 3])] = &[
    (
        0,
        [0x3fe45f306dc9c882, 0x3c94a7f09d5f47d4, 0x394a6ee06db14acc],
    ),
    (
        1,
        [0x3fe45f306dc9c882, 0x3c94a7f09d5f47d4, 0x394a6ee06db14acc],
    ),
    (
        1023,
        [0x3fe45f306dc9c882, 0x3c94a7f09d5f47d4, 0x394a6ee06db14acc],
    ),
    (
        1076,
        [0x3fe45f306dc9c882, 0x3c94a7f09d5f47d4, 0x394a6ee06db14acc],
    ),
    (
        1077,
        [0x3fe45f306dc9c882, 0x3c94a7f09d5f47d4, 0x394a6ee06db14acc],
    ),
    (
        1078,
        [0x3fc17cc1b727220a, 0x3c729fc2757d1f52, 0x3934ddc0db629599],
    ),
    (
        1079,
        [0x3fc17cc1b727220a, 0x3c729fc2757d1f53, 0x391377036d8a5664],
    ),
    (
        1080,
        [0x3f87cc1b727220a8, 0x3c44fe13abe8fa98, 0x391377036d8a5664],
    ),
    (
        1108,
        [0x3dd391054a7f09d4, 0x3a9f47d4d377036c, 0x3758a5664f10e410],
    ),
    (
        1109,
        [0x3dd391054a7f09d4, 0x3a9f47d4d377036d, 0x37414acc9e21c820],
    ),
    (
        1110,
        [0x3dd391054a7f09d5, 0x3a8e8fa9a6ee06db, 0x3704acc9e21c8208],
    ),
    (
        1129,
        [0x3c94a7f09d5f47d4, 0x394a6ee06db14acc, 0x35f3c439041fe516],
    ),
    (
        1130,
        [0x3c94a7f09d5f47d4, 0x394a6ee06db14acc, 0x35f3c439041fe516],
    ),
    (
        1131,
        [0x3c729fc2757d1f52, 0x3934ddc0db629599, 0x35ce21c820ff28b0],
    ),
    (
        1140,
        [0x3bffc2757d1f534d, 0x38ab81b6c52b3278, 0x3550e4107f9458ea],
    ),
    (
        1141,
        [0x3bef84eafa3ea69b, 0x3897036d8a5664f1, 0x350c820ff28b1d50],
    ),
    (
        1142,
        [0x3bdf09d5f47d4d37, 0x387c0db6295993c4, 0x350c820ff28b1d58],
    ),
    (
        1183,
        [0x394a6ee06db14acc, 0x35f3c439041fe516, 0x328d5ef5de2b0db8],
    ),
    (
        1184,
        [0x3934ddc0db629599, 0x35ce21c820ff28b0, 0x328d5ef5de2b0db8],
    ),
    (
        1900,
        [0x0c71f6d367ecf27c, 0x0926136e9e8c7ecd, 0x05be5fea2d7527b8],
    ),
    (
        1966,
        [0x084ba7a31fb34f2e, 0x050f516ba93dd63f, 0x01a7cbe2f67a0e72],
    ),
    (
        1967,
        [0x084ba7a31fb34f2f, 0x04fea2d7527bac7e, 0x01a7cbe2f67a0e73],
    ),
    (
        1968,
        [0x10374f463f669e5f, 0x0ced45aea4f758fd, 0x098f2f8bd9e839ce],
    ),
    (
        1969,
        [0x101d3d18fd9a797e, 0x0cda8b5d49eeb1fa, 0x098f2f8bd9e839cf],
    ),
    (
        1970,
        [0x101d3d18fd9a797f, 0x0cc516ba93dd63f5, 0x097e5f17b3d0739f],
    ),
    (
        2045,
        [0x0b43dd63f5f2f8bc, 0x0809e839cfbc5294, 0x04b2ea6bfb5fb11e],
    ),
    (
        2046,
        [0x0b43dd63f5f2f8bc, 0x0809e839cfbc5294, 0x04b2ea6bfb5fb11f],
    ),
    (
        2047,
        [0x0b43dd63f5f2f8bd, 0x07f3d0739f78a529, 0x0487535fdafd88fc],
    ),
];

fn program(bits: u64, selector: u32, dst: u32, high: bool, mask: u32) -> Vec<u8> {
    let mut words = vec![
        0x7e0202ff,
        bits as u32,
        0x7e0402ff,
        (bits >> 32) as u32,
        0x7e0602ff,
        selector,
        0x7e0802ff,
        0xdeadbeef,
        0x7e0a02ff,
        0xcafebabe,
        0xbefe03ff,
        mask,
        0xd5740000 | dst,
        257 | 259 << 9 | 128 << 18,
        0xbefe03c1,
    ];
    words.extend([
        0xe0702000,
        0x80010000 | (dst + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn literal_answers_survive_source_and_selector_aliases_and_exec_masks() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for &(exponent, answers) in EXPONENT_CASES {
        // Nonzero payload and negative sign must not affect the answer.
        let bits = (u64::from(exponent) << 52) | 0x800abcde12345678;
        for selector in [0, 1, 2, 32, 33, 34] {
            let expected = answers[(selector & 31) as usize];
            for dst in 1..=4 {
                for high in [false, true] {
                    // Partial/empty EXEC at the scaling discontinuity; full elsewhere.
                    let masks: &[u32] = if exponent == 1968 {
                        &[u32::MAX, 0, 1, 0x80000000, 0x55555555]
                    } else {
                        &[u32::MAX]
                    };
                    for &mask in masks {
                        let code = program(bits, selector, dst, high, mask);
                        let shader =
                            xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code)
                                .unwrap();
                        let old = [
                            0,
                            bits as u32,
                            (bits >> 32) as u32,
                            selector,
                            0xdeadbeef,
                            0xcafebabe,
                        ];
                        let word = (expected >> if high { 32 } else { 0 }) as u32;
                        let wanted: Vec<u32> = (0..64)
                            .map(|lane| {
                                if (mask >> (lane % 32)) & 1 != 0 {
                                    word
                                } else {
                                    old[(dst + u32::from(high)) as usize]
                                }
                            })
                            .collect();
                        assert_eq!(xenora_ref::execute(&code, &[0; 64]).unwrap(), wanted);
                        assert_eq!(
                            gpu.run_words(&shader.msl, xenora_shader::ENTRY_POINT, &[0; 64])
                                .unwrap(),
                            wanted,
                            "E={exponent} selector={selector} dst={dst} high={high} EXEC={mask:08x}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn runtime_inputs_sweep_exponents_signs_payloads_and_masked_selectors() {
    let oracle_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../artifacts/trig-preop-oracle.bin");
    let oracle = std::fs::read(&oracle_path).unwrap_or_else(|error| {
        panic!("cannot read {}: {error}; generate it with python3 scripts/qa/trig_preop_oracle.py before running this ignored native test", oracle_path.display())
    });
    assert_eq!(
        oracle.len(),
        2048 * 3 * 8,
        "LLVM oracle must contain 6144 little-endian u64 answers"
    );
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let seed = xenora_shader::compile(
        xenora_shader::Architecture::Gfx1030,
        &program(0, 0, 4, false, u32::MAX),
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
    kernel void trig_runtime(device const uint *input [[buffer(0)]],
        device uint *output [[buffer(1)]], uint index [[thread_position_in_grid]]) {
        uint base = (index / 3u) * 3u;
        ulong a = ulong(input[base]) | (ulong(input[base + 1u]) << 32u);
        ulong result = xenora_wide_math(372u, a, ulong(input[base + 2u]));
        uint part = index % 3u;
        output[index] = part == 0u ? uint(result) : (part == 1u ? uint(result >> 32u) : 0u);
    }
    "#
    );
    let mut input = Vec::new();
    let mut expected = Vec::new();
    for exponent in 0..2048u32 {
        let answers: [u64; 3] = std::array::from_fn(|selector| {
            let offset = (exponent as usize * 3 + selector) * 8;
            u64::from_le_bytes(oracle[offset..offset + 8].try_into().unwrap())
        });
        for payload in [0, 1, 0x0008000000000000, 0x000fffffffffffff] {
            for sign in [0, 1u64 << 63] {
                let bits = (u64::from(exponent) << 52) | payload | sign;
                for selector in [0u32, 1, 2, 32, 33, 34] {
                    let result = answers[(selector & 31) as usize];
                    input.extend([bits as u32, (bits >> 32) as u32, selector]);
                    expected.extend([result as u32, (result >> 32) as u32, 0]);
                }
            }
        }
    }
    for (batch, wanted) in input.chunks(4095).zip(expected.chunks(4095)) {
        let actual = gpu.run_words(&source, "trig_runtime", batch).unwrap();
        assert_eq!(actual.len(), wanted.len());
        for (i, (got, want)) in actual
            .as_chunks::<3>()
            .0
            .iter()
            .zip(wanted.as_chunks::<3>().0)
            .enumerate()
        {
            assert_eq!(got, want, "runtime input={:08x?}", &batch[i * 3..i * 3 + 3]);
        }
    }
}
