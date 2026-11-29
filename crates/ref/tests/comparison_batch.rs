// SPDX-License-Identifier: GPL-3.0-or-later
// Raw encodings derived from AMD RDNA2 §12.9 and the pinned AMD XML inventory.
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, decode, execute, execute_with_wave_config};

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn compare(op: u32, wide: bool, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![0xd400006a | op << 16, a | (256 + b) << 9 | 128 << 18]
    } else {
        vec![0x7c000000 | op << 17 | b << 9 | a]
    }
}
fn program(body: &[u32]) -> Vec<u8> {
    let mut w = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
    w.extend(body);
    w.extend([0xe0702000, 0x80010200, 0xbbfd0000, 0xbf810000]);
    bytes(&w)
}
fn mask(op: u32, wide: bool, input: &[u32], rhs: u32) -> u32 {
    let mut b = vec![0x7e0602ff, rhs]; // v3 = literal
    b.extend(compare(op, wide, 257, 3));
    b.push(0x7e04026a); // v2 = VCC_LO
    let out = execute(&program(&b), input).unwrap();
    assert!(out.iter().all(|x| *x == out[0]));
    out[0]
}
#[test]
fn all_integer_forms_and_low_half_sign_boundaries() {
    let input = [
        0, 1, 0xffff, 0x8000, 0x7fff, 0xffff0001, 0x80000000, 0xffffffff,
    ];
    for wide in [false, true] {
        for (base, signed, half) in [
            (128, true, false),
            (192, false, false),
            (136, true, true),
            (168, false, true),
        ] {
            for p in 0..8 {
                if half && (p == 0 || p == 7) {
                    continue;
                }
                for rhs in [0, 1, 0x8000, 0xffff, 0x80000000, 0xffffffff] {
                    let value = |x: u32| -> i64 {
                        match (signed, half) {
                            (true, true) => i64::from(x as i16),
                            (false, true) => i64::from(x as u16),
                            (true, false) => i64::from(x as i32),
                            (false, false) => i64::from(x),
                        }
                    };
                    let expected = input.iter().enumerate().fold(0, |m, (i, x)| {
                        let (a, b) = (value(*x), value(rhs));
                        let yes =
                            [false, a < b, a == b, a <= b, a > b, a != b, a >= b, true][p as usize];
                        m | (u32::from(yes) << i)
                    });
                    assert_eq!(
                        mask(base + p, wide, &input, rhs),
                        expected,
                        "op {} wide {wide}",
                        base + p
                    );
                }
            }
        }
    }
}
#[test]
fn ordered_float_nan_zero_infinity_and_denormals() {
    let input = [
        0, 0x80000000, 1, 0x80000001, 0x007fffff, 0x00800000, 0x3f800000, 0xbf800000, 0x7f800000,
        0xff800000, 0x7fc00001, 0x7f800001, 0xffc00001,
    ];
    for rhs in input {
        for p in 1..=6 {
            let b = f32::from_bits(rhs);
            let expected = input.iter().enumerate().fold(0, |m, (i, x)| {
                let a = f32::from_bits(*x);
                let yes = !a.is_nan()
                    && !b.is_nan()
                    && [a < b, a == b, a <= b, a > b, a != b, a >= b][p as usize - 1];
                m | (u32::from(yes) << i)
            });
            assert_eq!(mask(p, false, &input, rhs), expected, "p {p} rhs {rhs:x}");
        }
    }
}
#[test]
fn vop3_rejects_every_nondefault_field_and_truncation() {
    assert_eq!(
        bytes(&compare(137, true, 257, 2)),
        [0x6a, 0, 0x89, 0xd4, 1, 5, 2, 2]
    );
    let valid = compare(137, true, 511, 255);
    assert!(decode(&bytes(&valid)).is_ok());
    for bit in 0..16 {
        let mut w = valid.clone();
        w[0] ^= 1 << bit;
        assert!(decode(&bytes(&w)).is_err(), "header bit {bit}");
    }
    for bit in 18..32 {
        let mut w = valid.clone();
        w[1] ^= 1 << bit;
        assert!(decode(&bytes(&w)).is_err(), "source bit {bit}");
    }
    for src in [0, 105, 106, 107, 128, 240, 255] {
        assert!(decode(&bytes(&compare(137, true, src, 1))).is_err());
        assert!(decode(&bytes(&[valid[0], 257 | src << 9 | 128 << 18])).is_err());
    }
    for n in 1..8 {
        assert!(decode(&bytes(&valid)[..n]).is_err());
    }
    // CMPX opcodes 16/31 are now admitted with EXEC_LO destination 126;
    // these deliberately retain destination VCC_LO and must still fail.
    for op in [16, 31, 153, 175] {
        assert!(decode(&bytes(&compare(op, true, 257, 1))).is_err());
    }
}
#[test]
fn wave64_masks_exec_preservation_and_empty_exec() {
    for (op, wide) in [
        (135, false),
        (199, true),
        (138, false),
        (170, true),
        (2, false),
    ] {
        for (lo, hi) in [(0, 0), (0x80000001, 0x40000002), (u32::MAX, u32::MAX)] {
            let mut b = vec![0xbeea03c1, 0xbeeb03c1, 0xbefe03ff, lo, 0xbeff03ff, hi];
            b.extend(compare(op, wide, 257, 1));
            // Restore EXEC for output; the VCC halves must equal issue-time EXEC.
            b.extend([0xbefe03c1, 0xbeff03c1, 0x7e04026a]);
            let config = WaveConfig {
                size: WaveSize::Wave64,
                launch: WaveLaunch::FullWavesRequired,
            };
            assert_eq!(
                execute_with_wave_config(&program(&b), &[7; 128], config).unwrap(),
                vec![lo; 128]
            );
            *b.last_mut().unwrap() = 0x7e04026b;
            assert_eq!(
                execute_with_wave_config(&program(&b), &[7; 128], config).unwrap(),
                vec![hi; 128]
            );
            // Reading EXEC directly before restoration catches CMPX-like writes.
            let mut e = b[..6].to_vec();
            e.extend(compare(op, wide, 257, 1));
            e.extend([0xbe88037e, 0xbe89037f, 0xbefe03c1, 0xbeff03c1, 0x7e040208]);
            assert_eq!(
                execute_with_wave_config(&program(&e), &[7; 64], config).unwrap(),
                vec![lo; 64]
            );
            *e.last_mut().unwrap() = 0x7e040209;
            assert_eq!(
                execute_with_wave_config(&program(&e), &[7; 64], config).unwrap(),
                vec![hi; 64]
            );
        }
    }
}

#[test]
fn vopc_source_domain_literals_and_vcc_alias_capture() {
    for op in [138, 170, 2, 135, 199] {
        for src in [
            0, 105, 106, 107, 126, 127, 128, 192, 193, 208, 240, 248, 256, 511,
        ] {
            assert!(decode(&bytes(&compare(op, false, src, 1))).is_ok());
        }
        for src in [108, 125, 209, 239, 249, 250, 254] {
            assert!(decode(&bytes(&compare(op, false, src, 1))).is_err());
        }
        let mut literal = compare(op, false, 255, 1);
        assert!(decode(&bytes(&literal)).is_err());
        literal.push(1);
        assert_eq!(decode(&bytes(&literal)).unwrap()[0].byte_len, 8);
        let mut b = vec![0xbeea0381]; // old VCC_LO = 1
        b.extend(compare(op, false, 106, 1));
        b.push(0x7e04026a);
        assert_eq!(execute(&program(&b), &[1; 4]).unwrap(), [15; 4]);
        // Wave64 disallows overlap even when a static branch skips the compare.
        let mut b = vec![0xbf820001];
        b.extend(compare(op, false, 106, 1));
        b.push(0x7e040301);
        assert!(
            execute_with_wave_config(
                &program(&b),
                &[1; 64],
                WaveConfig {
                    size: WaveSize::Wave64,
                    launch: WaveLaunch::FullWavesRequired,
                }
            )
            .is_err()
        );
    }
}

#[test]
fn wave32_high_is_invalidated_and_vcc_branch_consumes_new_mask() {
    for (op, wide) in [(138, false), (170, true), (2, false), (199, true)] {
        let mut b = vec![0xbeeb0387];
        b.extend(compare(op, wide, 257, 1));
        b.push(0x7e04026b);
        assert!(execute(&program(&b), &[7]).is_err());
        let mut b = vec![0x7e040281]; // v2 = 1
        b.extend(compare(op, wide, 257, 1));
        b.extend([0xbf860001, 0x7e040289]); // VCCZ skips v2 = 9
        assert_eq!(execute(&program(&b), &[7; 4]).unwrap(), [9; 4]);
    }
}

#[test]
fn exactly_fifty_new_forms_have_expected_lengths() {
    let mut count = 0;
    for wide in [false, true] {
        let ops: Vec<_> = if wide {
            (128..=135)
                .chain(192..=199)
                .chain(137..=142)
                .chain(169..=174)
                .collect()
        } else {
            (137..=142)
                .chain(169..=174)
                .chain([128, 135, 192, 199])
                .chain(1..=6)
                .collect()
        };
        for op in ops {
            let decoded = decode(&bytes(&compare(op, wide, 257, 1))).unwrap();
            assert_eq!(decoded.len(), 1);
            assert_eq!(decoded[0].byte_len, if wide { 8 } else { 4 });
            count += 1;
        }
    }
    assert_eq!(count, 50);
}

#[test]
fn legacy_integer_decode_and_scalar_comparison_api_are_unchanged() {
    use xenora_ref::{CompareSource, Comparison, Op};
    for (base, signed) in [(128, true), (192, false)] {
        for offset in 1..=6 {
            let decoded =
                decode(&bytes(&compare(base + u32::from(offset), false, 257, 2))).unwrap();
            assert_eq!(
                decoded[0].op,
                Op::Compare(Comparison { offset, signed }, CompareSource::Vector(1), 2,)
            );
        }
    }
}

#[test]
fn float_direct_bit_known_answers() {
    // +0, -0, smallest positive/negative subnormal, positive/negative qNaN/sNaN.
    let input = [
        0, 0x80000000, 1, 0x80000001, 0x7fc00001, 0x7f800001, 0xffc00001, 0xff800001,
    ];
    for (p, expected) in [(1, 8), (2, 3), (3, 11), (4, 4), (5, 12), (6, 7)] {
        assert_eq!(mask(p, false, &input, 0), expected);
        assert_eq!(mask(p, false, &input, 0x80000000), expected);
        for nan in [0x7fc00001, 0x7f800001, 0xffc00001, 0xff800001] {
            assert_eq!(mask(p, false, &input, nan), 0);
        }
    }
}
