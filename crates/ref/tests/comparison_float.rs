// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_ref::{CompareSource, Op, VectorComparison, decode, execute};

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn instruction(op: u32, wide: bool, src: u32) -> Vec<u32> {
    if wide {
        vec![0xd400006a | op << 16, src | 259 << 9 | 128 << 18]
    } else {
        vec![0x7c000600 | op << 17 | src]
    }
}
fn mask(op: u32, wide: bool, input: &[u32], rhs: u32) -> u32 {
    let mut words = vec![0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0602ff, rhs];
    words.extend(instruction(op, wide, 257));
    words.extend([0x7e04026a, 0xe0702000, 0x80010200, 0xbbfd0000, 0xbf810000]);
    let result = execute(&bytes(&words), input).unwrap();
    assert!(result.iter().all(|v| *v == result[0]));
    result[0]
}
fn forms() -> Vec<(u32, bool)> {
    (0..=15)
        .map(|op| (op, true))
        .chain([0].into_iter().chain(7..=15).map(|op| (op, false)))
        .chain((200..=207).chain(232..=239).map(|op| (op, false)))
        .chain((200..=206).chain([239]).map(|op| (op, true)))
        .collect()
}
fn predicate(op: u32) -> usize {
    (if op >= 232 {
        op - 224
    } else if op >= 200 {
        op - 200
    } else {
        op
    }) as usize
}
#[test]
fn exactly_fifty_new_forms_decode_independently() {
    assert_eq!(forms().len(), 50);
    for (op, wide) in forms() {
        let decoded = decode(&bytes(&instruction(op, wide, 257))).unwrap();
        let kind = if op >= 200 {
            VectorComparison::Float16(predicate(op) as u8)
        } else {
            VectorComparison::Float32(op as u8)
        };
        assert_eq!(
            decoded[0].op,
            Op::VectorCompare(kind, CompareSource::Vector(1), 3)
        );
        assert_eq!(decoded[0].byte_len, if wide { 8 } else { 4 });
    }
}
#[test]
fn ieee_predicates_nan_signs_zeros_and_preserved_subnormals() {
    // Explicit truth masks for [equal, equal, greater, less, unordered x4].
    let expected = [
        0, 8, 3, 11, 4, 12, 7, 15, 240, 248, 243, 251, 244, 252, 247, 255,
    ];
    for (op, wide) in forms() {
        let half = op >= 200;
        let input = if half {
            [
                0x12340000, 0x56788000, 0xabcd0001, 0x7fff8001, 0x7e01, 0x7c01, 0xfe01, 0xfc01,
            ]
        } else {
            [
                0, 0x80000000, 1, 0x80000001, 0x7fc00001, 0x7f800001, 0xffc00001, 0xff800001,
            ]
        };
        let p = predicate(op);
        for zero in if half {
            [0xffff0000, 0x12348000]
        } else {
            [0, 0x80000000]
        } {
            assert_eq!(
                mask(op, wide, &input, zero),
                expected[p],
                "{op} wide={wide}"
            );
        }
        for nan in &input[4..] {
            assert_eq!(mask(op, wide, &input, *nan), if p >= 8 { 255 } else { 0 });
        }
    }
}
#[test]
fn numeric_ordering_infinities_normals_and_half_high_bits() {
    for (op, wide) in forms() {
        // Ascending numerical values, including both signs and subnormal boundaries.
        let input: Vec<u32> = if op >= 200 {
            vec![
                0xfc00, 0xfbff, 0xbc00, 0x8400, 0x83ff, 0x8001, 0, 1, 0x3ff, 0x400, 0x3c00, 0x7bff,
                0x7c00,
            ]
            .into_iter()
            .map(|v| v | 0xdead0000)
            .collect()
        } else {
            vec![
                0xff800000, 0xff7fffff, 0xbf800000, 0x80800000, 0x807fffff, 0x80000001, 0, 1,
                0x7fffff, 0x800000, 0x3f800000, 0x7f7fffff, 0x7f800000,
            ]
        };
        for (j, rhs) in input.iter().enumerate() {
            let expected = (0..input.len()).fold(0, |m, i| {
                let yes = [
                    false,
                    i < j,
                    i == j,
                    i <= j,
                    i > j,
                    i != j,
                    i >= j,
                    true,
                    false,
                    i < j,
                    i == j,
                    i <= j,
                    i > j,
                    i != j,
                    i >= j,
                    true,
                ][predicate(op)];
                m | u32::from(yes) << i
            });
            assert_eq!(
                mask(op, wide, &input, *rhs),
                expected,
                "{op} wide={wide} rhs={rhs:x}"
            );
        }
    }
}
#[test]
fn bounded_sources_modifiers_lengths_and_unadmitted_half_forms() {
    for (op, wide) in forms() {
        let valid = instruction(op, wide, 511);
        for length in 1..if wide { 8 } else { 4 } {
            assert!(decode(&bytes(&valid)[..length]).is_err());
        }
        if wide {
            for bit in 0..16 {
                let mut bad = valid.clone();
                bad[0] ^= 1 << bit;
                assert!(decode(&bytes(&bad)).is_err());
            }
            for bit in 18..32 {
                let mut bad = valid.clone();
                bad[1] ^= 1 << bit;
                assert!(decode(&bytes(&bad)).is_err());
            }
        }
        for src in 0..256 {
            if wide || op >= 200 {
                assert!(decode(&bytes(&instruction(op, wide, src))).is_err());
            }
            if wide {
                assert!(decode(&bytes(&[valid[0], 257 | src << 9 | 128 << 18])).is_err());
            }
        }
        for src in [256, 511] {
            assert!(decode(&bytes(&instruction(op, wide, src))).is_ok());
        }
    }
    for op in (207..=238).filter(|op| !(208..=231).contains(op)) {
        assert!(decode(&bytes(&instruction(op, true, 257))).is_err());
    }
}
