// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch2.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn second_fifty_literal_answers_and_interactions() {
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes) {
            let config = WaveConfig {
                size: if lanes == 64 {
                    WaveSize::Wave64
                } else {
                    WaveSize::Wave32
                },
                launch: if lanes >= 32 {
                    WaveLaunch::FullWavesRequired
                } else {
                    WaveLaunch::PartialAllowed
                },
            };
            assert_eq!(
                execute_with_wave_config(&c.code, &c.input, config)
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
        }
    }
}
#[test]
fn second_batch_negative_contracts() {
    for c in cases::negative_cases() {
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
}
#[test]
fn atomic_raw_fields_truncation_and_spans() {
    for segment in [0, 2] {
        for op in cases::ATOMICS {
            for returning in [false, true] {
                let n = if op >= 80 { 2 } else { 1 };
                let sources = n * if matches!(op, 49 | 81) { 2 } else { 1 };
                let good =
                    cases::atomic(segment, op, 256 - sources, returning.then_some(256 - n), 0);
                assert!(xenora_ref::decode(&cases::words_bytes(&good)).is_ok());
                for cut in 1..8 {
                    assert!(xenora_ref::decode(&cases::words_bytes(&good)[..cut]).is_err());
                }
                if sources > 1 {
                    let bad = cases::atomic(segment, op, 257 - sources, returning.then_some(8), 0);
                    assert!(xenora_ref::decode(&cases::words_bytes(&bad)).is_err());
                }
                if returning && n == 2 {
                    let bad = cases::atomic(segment, op, 3, Some(255), 0);
                    assert!(xenora_ref::decode(&cases::words_bytes(&bad)).is_err());
                }
                for field in [0, 127, 253] {
                    let mut bad = good.clone();
                    bad[1] = (bad[1] & !0x00ff0000) | field << 16;
                    assert!(xenora_ref::decode(&cases::words_bytes(&bad)).is_err());
                }
                if !returning {
                    let mut bad = good.clone();
                    bad[1] |= 1 << 24;
                    assert!(xenora_ref::decode(&cases::words_bytes(&bad)).is_err());
                }
            }
        }
    }
}

#[test]
fn fixed_returning_global_add_wraps_and_returns_old() {
    // v_mov_b32 v3,1; global_atomic_add v4,v[0:1],v3,off glc;
    // vmcnt(0); global_store_dword v[0:1],v4,off offset:4; vscnt(0); end.
    let code = cases::words_bytes(&[
        0x7e0602ff, 1, 0xdcc98000, 0x047d0300, 0xbf8c3f70, 0xdc708004, 0x007d0400, 0xbbfd0000,
        0xbf810000,
    ]);
    let mut input = cases::input(1);
    input[0] = u32::MAX;
    let mut expected = input.clone();
    expected[0] = 0;
    expected[1] = u32::MAX;
    assert_eq!(execute(&code, &input).unwrap(), expected);
}
#[test]
fn unsupported_atomics_and_canonical_fields_fail_closed() {
    for segment in [0, 1, 2, 3] {
        for op in 48..=96 {
            let code = cases::words_bytes(&cases::atomic(segment, op, 3, Some(8), 0));
            assert_eq!(
                xenora_ref::decode(&code).is_ok(),
                matches!(segment, 0 | 2)
                    && (cases::ATOMICS.contains(&op)
                        || (85..=96).contains(&op)
                        || (62..=64).contains(&op)
                        || (segment == 2 && op == 52)),
                "seg={segment} op={op}"
            );
        }
    }
    for segment in [0, 2] {
        for op in cases::ATOMICS {
            let mut w = cases::atomic(segment, op, 3, Some(8), 0);
            w[1] |= 255;
            assert!(xenora_ref::decode(&cases::words_bytes(&w)).is_err());
            if segment == 0 {
                let mut w = cases::atomic(segment, op, 3, Some(8), 0);
                w[0] |= 0x800;
                assert!(xenora_ref::decode(&cases::words_bytes(&w)).is_err());
            }
        }
    }
}
#[test]
fn shared_api_counts() {
    let positive = cases::matrix(1).len();
    let negative = cases::negative_cases().len();
    println!("batch2: {positive} positive cases per launch shape; {negative} negative cases");
    assert_eq!(positive, 848);
    assert_eq!(cases::interaction_cases(1).len(), 20);
    assert_eq!(cases::SCRATCH_OPS.len() + 2 * cases::ATOMICS.len(), 50);
    assert_eq!(negative, 1507);
}

#[test]
fn separate_cmp_swap_overlap_interactions() {
    for lanes in [1, 13, 32, 64] {
        for c in cases::interaction_cases(lanes) {
            let config = WaveConfig {
                size: if lanes == 64 {
                    WaveSize::Wave64
                } else {
                    WaveSize::Wave32
                },
                launch: if lanes >= 32 {
                    WaveLaunch::FullWavesRequired
                } else {
                    WaveLaunch::PartialAllowed
                },
            };
            assert_eq!(
                execute_with_wave_config(&c.code, &c.input, config)
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
        }
    }
}
