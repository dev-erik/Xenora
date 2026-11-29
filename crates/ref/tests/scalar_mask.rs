// SPDX-License-Identifier: GPL-3.0-or-later
// AMD RDNA2 guide §12.3: N2 negates EXEC; N1 negates S0.
use xenora_ref::{Op, WaveConfig, WaveLaunch, WaveSize, decode, execute_with_wave_config};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn ins(op: u32, d: u32, s: u32) -> u32 {
    0xbe800000 | d << 16 | op << 8 | s
}
fn forms() -> Vec<u32> {
    [9, 10]
        .into_iter()
        .chain(36..=43)
        .chain([55, 56])
        .chain(60..=69)
        .collect()
}
fn config(wide: bool) -> WaveConfig {
    WaveConfig {
        size: if wide {
            WaveSize::Wave64
        } else {
            WaveSize::Wave32
        },
        launch: WaveLaunch::FullWavesRequired,
    }
}
fn run(op: u32, source: u64, old: u64, wave64: bool, read: u32) -> u32 {
    let mut w = Vec::new();
    for (r, v) in [
        (8, source as u32),
        (9, (source >> 32) as u32),
        (126, old as u32),
        (127, (old >> 32) as u32),
    ] {
        w.extend([ins(3, r, 255), v]);
    }
    // Destination/source overlap proves the source is captured before saving EXEC.
    w.push(ins(op, 8, 8));
    w.extend([
        ins(3, 16, 126),
        ins(3, 17, 127),
        ins(3, 20, 128),
        ins(5, 20, 129),
    ]);
    w.extend([ins(3, 126, 193), ins(3, 127, 193)]);
    w.extend([
        0x7e020200 | read,
        0xe0702000,
        0x80010100,
        0xbbfd0000,
        0xbf810000,
    ]);
    let out = execute_with_wave_config(
        &bytes(&w),
        &vec![0; if wave64 { 64 } else { 32 }],
        config(wave64),
    )
    .unwrap();
    assert!(out.iter().all(|x| *x == out[0]));
    out[0]
}
#[test]
fn all_22_encodings_and_bounded_operands() {
    assert_eq!(forms().len(), 22);
    for op in forms() {
        let pair = matches!(op, 10 | 36..=43 | 55 | 56);
        assert_eq!(
            decode(&bytes(&[ins(op, 8, 10)])).unwrap()[0].op,
            Op::ScalarMask {
                opcode: op as u8,
                dst: 8,
                src: 10
            }
        );
        for d in 0..128 {
            for s in 0..256 {
                let valid = (8..=105).contains(&d)
                    && s <= 105
                    && (!pair || (d <= 104 && s <= 104 && d % 2 == 0 && s % 2 == 0));
                assert_eq!(
                    decode(&bytes(&[ins(op, d, s)])).is_ok(),
                    valid,
                    "{op} {d} {s}"
                );
            }
        }
        for n in 1..4 {
            assert!(decode(&bytes(&[ins(op, 8, 8)])[..n]).is_err());
        }
        // Invalid encoding is rejected even behind an unconditional branch.
        assert!(decode(&bytes(&[0xbf820001, ins(op, 8, 255), 0xbf810000])).is_err());
    }
}
#[test]
fn saveexec_truth_tables_saved_words_scc_and_overlap() {
    let ops = [36, 37, 38, 39, 40, 41, 42, 43, 55, 56];
    for wave in [false, true] {
        for (i, op) in ops.into_iter().enumerate() {
            for source in [0, u64::MAX, 0x12345678abcdef01, 0x8000000000000000] {
                for old in [0, u64::MAX, 0xa55a00ff0f0ff0f0] {
                    let widthmask = if wave { u64::MAX } else { u32::MAX as u64 };
                    let old = old & widthmask;
                    // Re-derive each truth table bit-by-bit, independent of whole-word evaluator.
                    let mut expected = 0;
                    for bit in 0..if wave { 64 } else { 32 } {
                        let a = (source >> bit) & 1 != 0;
                        let b = (old >> bit) & 1 != 0;
                        let yes = [
                            a && b,
                            a || b,
                            a != b,
                            a && !b,
                            a || !b,
                            !(a && b),
                            !(a || b),
                            a == b,
                            !a && b,
                            !a || b,
                        ][i];
                        expected |= u64::from(yes) << bit;
                    }
                    for opcode in if wave { vec![op] } else { vec![60 + i as u32] } {
                        for (r, value) in [
                            (8, old as u32),
                            (16, expected as u32),
                            (17, (expected >> 32) as u32),
                            (20, u32::from(expected != 0)),
                        ] {
                            assert_eq!(
                                run(opcode, source, old, wave, r),
                                value,
                                "op {opcode} source {source:x} old {old:x} reg {r}"
                            );
                        }
                        if opcode < 60 {
                            assert_eq!(run(opcode, source, old, wave, 9), (old >> 32) as u32);
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn wqm_expands_each_quad_preserves_exec_and_sets_scc() {
    for wave in [false, true] {
        for op in [9, 10] {
            for source in [
                0,
                1,
                8,
                16,
                0x8000000000000000,
                0x123456789abcdef0,
                u64::MAX,
            ] {
                let bits = if op == 9 { 32 } else { 64 };
                let mut expected = 0u64;
                for bit in 0..bits {
                    if source & (1 << bit) != 0 {
                        expected |= 15 << ((bit / 4) * 4);
                    }
                }
                let old = if wave { 0x8000000100000001 } else { 1 };
                assert_eq!(run(op, source, old, wave, 8), expected as u32);
                if op == 10 {
                    assert_eq!(run(op, source, old, wave, 9), (expected >> 32) as u32);
                }
                assert_eq!(run(op, source, old, wave, 16), old as u32);
                assert_eq!(run(op, source, old, wave, 20), u32::from(expected != 0));
            }
        }
    }
}
#[test]
fn wave64_rejects_saveexec32_even_skipped_and_sources_must_be_static() {
    for op in (36..=43).chain([55, 56]) {
        for prefix in [vec![], vec![0xbf820001], vec![ins(3, 126, 128)]] {
            let mut w = prefix;
            w.extend([ins(op, 8, 8), 0xbf810000]);
            let error = execute_with_wave_config(&bytes(&w), &[0; 32], config(false)).unwrap_err();
            assert!(error.to_string().contains("requires Wave64"));
        }
    }
    for op in 60..=69 {
        assert!(
            execute_with_wave_config(
                &bytes(&[0xbf820001, ins(op, 8, 8), 0xbf810000]),
                &[0; 64],
                config(true)
            )
            .is_err()
        );
    }
    for op in forms() {
        let wave = matches!(op, 36..=43 | 55 | 56);
        assert!(
            execute_with_wave_config(
                &bytes(&[ins(op, 8, 10), 0xbf810000]),
                &vec![0; if wave { 64 } else { 32 }],
                config(wave)
            )
            .is_err()
        );
        // READFIRSTLANE v1 -> s10 creates lane-derived scalar provenance.
        let w = [
            0x7e020281,
            0x7e140501,
            ins(3, 11, 128),
            ins(op, 8, 10),
            0xbf810000,
        ];
        assert!(
            execute_with_wave_config(
                &bytes(&w),
                &vec![0; if wave { 64 } else { 32 }],
                config(wave)
            )
            .is_err()
        );
    }
}

#[test]
fn runtime_branch_regions_reject_scalar_mask_writes() {
    for op in forms() {
        let wave = matches!(op, 36..=43 | 55 | 56);
        // A lane-derived equality sets VCC; either branch polarity must validate
        // the skipped region and reject its scalar write.
        for branch in [0xbf860001, 0xbf870001] {
            let w = [
                ins(3, 8, 129),
                ins(3, 9, 128),
                0x7e020281,
                0x7d040301,
                branch,
                ins(op, 8, 8),
                0xbf810000,
            ];
            let error = execute_with_wave_config(
                &bytes(&w),
                &vec![0; if wave { 64 } else { 32 }],
                config(wave),
            )
            .unwrap_err();
            assert!(error.to_string().contains("non-integer-vector"), "{error}");
        }
    }
}

#[test]
fn saveexec32_preserves_explicit_exec_hi_and_unknown_state() {
    for opcode in 60..=69 {
        for high in [None, Some(0x89abcdef)] {
            let mut words = vec![ins(3, 8, 255), 0x12345678];
            if let Some(value) = high {
                words.extend([ins(3, 127, 255), value]);
            }
            words.push(ins(opcode, 10, 8));
            // Restore only EXEC_LO before observing EXEC_HI and storing.
            words.extend([
                ins(3, 126, 193),
                0x7e02027f,
                0xe0702000,
                0x80010100,
                0xbbfd0000,
                0xbf810000,
            ]);
            let result = execute_with_wave_config(&bytes(&words), &[0; 32], config(false));
            if let Some(value) = high {
                assert_eq!(result.unwrap(), vec![value; 32], "opcode {opcode}");
            } else {
                let error = result.unwrap_err();
                assert!(
                    error.to_string().contains("uninitialized SGPR"),
                    "opcode {opcode}: {error}"
                );
            }
        }
    }
}
