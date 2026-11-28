// SPDX-License-Identifier: GPL-3.0-or-later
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
fn ldexp_exact_boundaries_and_overlapping_sources() {
    for &(bits, n, expected) in CASES {
        // d=1 aliases the input pair, d=2 overlaps input high and exponent,
        // d=3 replaces the exponent; d=4 is disjoint.
        for dst in 1..=4 {
            for high in [false, true] {
                let word = (expected >> if high { 32 } else { 0 }) as u32;
                assert_eq!(
                    xenora_ref::execute(&program(bits, n, dst, high), &[0; 32]).unwrap(),
                    vec![word; 32],
                    "bits={bits:016x} n={n} dst={dst} high={high}"
                );
            }
        }
    }
}

#[test]
fn rejects_non_vgpr_exponent_and_missing_source_high() {
    let mut code = program(1, 0, 4, false);
    code[28..32].copy_from_slice(&(257u32 | 128 << 9 | 128 << 18).to_le_bytes());
    assert!(xenora_ref::decode(&code).is_err());
    let mut code = program(1, 0, 4, false);
    // Source v10:v11 was never initialized.
    code[28..32].copy_from_slice(&(266u32 | 259 << 9 | 128 << 18).to_le_bytes());
    assert!(xenora_ref::execute(&code, &[0; 32]).is_err());
}

#[test]
fn inactive_lanes_retain_both_words() {
    let bits = 0x001fffffffffffffu64;
    let expected = 0x0010000000000000u64;
    for high in [false, true] {
        let mut code = program(bits, -1, 1, high);
        code.splice(24..24, 0xbefe0381u32.to_le_bytes());
        code.splice(36..36, 0xbefe03c1u32.to_le_bytes());
        let shift = if high { 32 } else { 0 };
        let mut words = vec![(bits >> shift) as u32; 32];
        words[0] = (expected >> shift) as u32;
        assert_eq!(xenora_ref::execute(&code, &[0; 32]).unwrap(), words);
    }
}

#[test]
fn independent_decoder_checks_source_domains() {
    for selector in 0..512u32 {
        for exponent in [false, true] {
            let mut code = program(1, 0, 4, false);
            let tail = if exponent {
                257 | selector << 9 | 128 << 18
            } else {
                selector | 259 << 9 | 128 << 18
            };
            code[28..32].copy_from_slice(&tail.to_le_bytes());
            assert_eq!(
                xenora_ref::decode(&code).is_ok(),
                selector >= 256 && (exponent || selector < 511)
            );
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
fn arithmetic_exact_boundaries_all_overlaps() {
    for &(op, args, expected) in ARITHMETIC {
        // Includes odd pairs overlapping the high half of every source.
        for dst in 1..=7 {
            for high in [false, true] {
                let code = arithmetic_program(op, args, dst, high);
                let word = (expected >> if high { 32 } else { 0 }) as u32;
                assert_eq!(
                    xenora_ref::execute(&code, &[0; 32]).unwrap(),
                    vec![word; 32],
                    "op={op} args={args:x?} dst={dst} high={high}"
                );
            }
        }
    }
}

#[test]
fn arithmetic_partial_exec_preserves_pair() {
    for op in [332, 352, 356, 357, 358, 359] {
        for high in [false, true] {
            let args = [0x3ff0000000000000, 0x4000000000000000, 0x4008000000000000];
            let mut code = arithmetic_program(op, args, 2, high);
            let full = xenora_ref::execute(&code, &[0; 32]).unwrap()[0];
            code.splice(48..48, 0xbefe0381u32.to_le_bytes());
            code.splice(60..60, 0xbefe03c1u32.to_le_bytes());
            let old = if high {
                args[1] as u32
            } else {
                (args[0] >> 32) as u32
            };
            let mut expected = vec![old; 32];
            expected[0] = full;
            assert_eq!(xenora_ref::execute(&code, &[0; 32]).unwrap(), expected);
        }
    }
}

#[test]
fn arithmetic_independent_decode_pair_rejections() {
    for op in [332u32, 352, 356, 357, 358, 359] {
        for pos in 0..if matches!(op, 332 | 352) { 3 } else { 2 } {
            for selector in 0..512u32 {
                let mut code = arithmetic_program(op, [1; 3], 7, false);
                let mut tail = u32::from_le_bytes(code[52..56].try_into().unwrap());
                tail = (tail & !(511 << (pos * 9))) | selector << (pos * 9);
                code[52..56].copy_from_slice(&tail.to_le_bytes());
                assert_eq!(
                    xenora_ref::decode(&code).is_ok(),
                    (256..511).contains(&selector)
                );
            }
        }
        let mut code = arithmetic_program(op, [1; 3], 7, false);
        code[48] = 255;
        assert!(xenora_ref::decode(&code).is_err());
    }
}
