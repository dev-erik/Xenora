// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch9_extra.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn extra_sixteen_known_answers() {
    assert_eq!(
        cases::IMAGE_OPS.len() + cases::LOCAL_OPS.len() + cases::CONTROL_FORMS.len(),
        16
    );
    for (lanes, width) in [(1, 32), (13, 32), (32, 32), (64, 32), (64, 64)] {
        let config = WaveConfig {
            size: if width == 32 {
                WaveSize::Wave32
            } else {
                WaveSize::Wave64
            },
            launch: if width == 64 {
                WaveLaunch::FullWavesRequired
            } else {
                WaveLaunch::PartialAllowed
            },
        };
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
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
fn addtid_explicit_wave_known_answers() {
    for width in [32, 64] {
        for lanes in if width == 32 {
            vec![1, 13, 32, 64, 128]
        } else {
            vec![64, 128]
        } {
            let config = WaveConfig {
                size: if width == 32 {
                    WaveSize::Wave32
                } else {
                    WaveSize::Wave64
                },
                launch: if width == 64 {
                    WaveLaunch::FullWavesRequired
                } else {
                    WaveLaunch::PartialAllowed
                },
            };
            for c in cases::local_matrix(lanes, width)
                .into_iter()
                .chain(cases::local_interaction_cases(lanes, width))
            {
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
}
#[test]
fn extra_negative_contracts() {
    for c in cases::negative_cases()
        .into_iter()
        .chain(cases::input_negative_cases())
    {
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
    for width in [32, 64] {
        let config = WaveConfig {
            size: if width == 32 {
                WaveSize::Wave32
            } else {
                WaveSize::Wave64
            },
            launch: WaveLaunch::FullWavesRequired,
        };
        for c in cases::local_negative_cases(width) {
            assert!(
                execute_with_wave_config(&c.code, &c.input, config).is_err(),
                "{}",
                c.label
            );
        }
    }
}
#[test]
fn exact_raw_lengths() {
    for words in (0..11)
        .map(cases::control)
        .chain(cases::LOCAL_OPS.map(|op| cases::addtid(op, 3, 0)))
        .chain(cases::IMAGE_OPS.map(|op| cases::image(op, 254, true)))
    {
        let code = cases::words_bytes(&words);
        assert!(xenora_ref::decode(&code).is_ok(), "{words:x?}");
        for n in 1..code.len() {
            assert!(
                xenora_ref::decode(&code[..n]).is_err(),
                "{words:x?} truncated={n}"
            );
        }
    }
}

#[test]
fn literal_float_compare_swap_order_and_normal_boundaries() {
    for (op, old, src, cmp, expected) in [
        (29, 2f32, -3f32, 2f32, -3f32),
        (29, 2., -3., -3., 2.),
        (30, f32::MIN_POSITIVE, -f32::MAX, 1., -f32::MAX),
        (31, -f32::MIN_POSITIVE, f32::MAX, 1., f32::MAX),
    ] {
        let mut w = vec![];
        cases::mov(&mut w, 3, src.to_bits());
        cases::mov(&mut w, 4, cmp.to_bits());
        w.extend(cases::image(op, 3, true));
        w.push(cases::VM);
        cases::mov(&mut w, 2, 15);
        w.extend(cases::image(10, 3, false));
        w.extend([cases::VS, cases::END]);
        let mut input = vec![0xdeadbeef; 24];
        input[0] = old.to_bits();
        let actual = execute(&cases::words_bytes(&w), &input).unwrap();
        assert_eq!(actual[0], expected.to_bits());
        assert_eq!(actual[15], old.to_bits());
        assert_eq!(&actual[16..], &input[16..]);
    }
}
#[test]
fn addtid_wraps_at_explicit_wave_size_and_preserves_tail() {
    let mut w = vec![];
    cases::mov(&mut w, 255, 0x12345678);
    w.extend(cases::addtid(176, 255, 768));
    w.extend([cases::LGKM, cases::END]);
    let input = vec![0xa5a5a5a5; 128 * 264];
    for width in [32, 64] {
        let config = WaveConfig {
            size: if width == 32 {
                WaveSize::Wave32
            } else {
                WaveSize::Wave64
            },
            launch: WaveLaunch::FullWavesRequired,
        };
        let actual = execute_with_wave_config(&cases::words_bytes(&w), &input, config).unwrap();
        for lane in [0, 31, 32, 63, 64, 127] {
            let frame = &actual[lane * 264..(lane + 1) * 264];
            assert_eq!(frame[192 + lane % width], 0x12345678);
            assert_eq!(frame.iter().filter(|v| **v == 0x12345678).count(), 1);
            assert_eq!(&frame[256..], &[0xa5a5a5a5; 8]);
        }
    }
    for words in [0, 263, 265, 129 * 264] {
        assert!(execute(&cases::words_bytes(&w), &vec![0; words]).is_err());
    }
}
#[test]
fn controls_preserve_identity_and_prefetch_mode() {
    for mode in 1..=3 {
        let p = xenora_ref::decode(&cases::words_bytes(&[0xbfa00000 | mode])).unwrap();
        assert_eq!(
            p[0].op,
            xenora_ref::Op::MemoryControl {
                kind: 5,
                mode: mode as u8
            }
        );
    }
}

#[test]
fn shared_api_counts() {
    assert_eq!(cases::matrix(1).len(), 73);
    assert_eq!(cases::interaction_cases(1).len(), 41);
    assert_eq!(cases::local_matrix(1, 32).len(), 24);
    assert_eq!(cases::local_interaction_cases(1, 32).len(), 5);
    assert_eq!(cases::negative_cases().len(), 466);
    assert_eq!(cases::input_negative_cases().len(), 21);
    for width in [32, 64] {
        assert_eq!(cases::local_negative_cases(width).len(), 77);
    }
    println!(
        "extra matrix={} interactions={} negatives={} input_negative={} local_matrix={} local_interactions={} local_neg32={} local_neg64={}",
        cases::matrix(1).len(),
        cases::interaction_cases(1).len(),
        cases::negative_cases().len(),
        cases::input_negative_cases().len(),
        cases::local_matrix(1, 32).len(),
        cases::local_interaction_cases(1, 32).len(),
        cases::local_negative_cases(32).len(),
        cases::local_negative_cases(64).len()
    );
}

#[test]
fn scalar_cache_events_are_not_completed_by_unrelated_waits() {
    for index in [2, 3] {
        for unrelated in [cases::VM, cases::VS, cases::EXP, cases::DEPCTR] {
            let mut w = cases::image(0, 3, false);
            w.push(cases::VM);
            w.extend(cases::control(index));
            w.extend([unrelated, cases::END]);
            let error = execute(&cases::words_bytes(&w), &[0; 24]).unwrap_err();
            assert!(
                error.to_string().contains("pending at termination"),
                "{error}"
            );
            w.pop();
            w.extend([cases::LGKM_DIRECT, cases::END]);
            assert_eq!(
                execute(&cases::words_bytes(&w), &[0; 24]).unwrap(),
                vec![0; 24]
            );
        }
    }
}
#[test]
fn addtid_lgkm_wait_and_partial_boundary_are_explicit() {
    let mut w = cases::addtid(176, 2, 896);
    w.extend([cases::LGKM_DIRECT, cases::END]);
    let input = vec![0xffffffff; 264];
    let result = execute(&cases::words_bytes(&w), &input).unwrap();
    assert_eq!(result[224], 0);
    assert_eq!(&result[256..], &input[256..]);
    let mut too_far = cases::addtid(176, 2, 900);
    too_far.extend([cases::LGKM, cases::END]);
    assert!(execute(&cases::words_bytes(&too_far), &input).is_err());
    // An explicit guest write to M0 would invalidate the synthetic address proof.
    let mut changed_m0 = vec![0xbe800000 | (124 << 16) | 128];
    changed_m0.extend(w);
    assert!(execute(&cases::words_bytes(&changed_m0), &input).is_err());
}
#[test]
fn float_image_register_spans_and_pending_comparison_source() {
    let mut raw = cases::image(29, 255, true);
    assert!(xenora_ref::decode(&cases::words_bytes(&raw)).is_err());
    raw = cases::image(30, 255, true);
    assert!(xenora_ref::decode(&cases::words_bytes(&raw)).is_ok());
    for op in cases::IMAGE_OPS {
        for write in [false, true] {
            let mut w = vec![];
            cases::mov(&mut w, 254, 2f32.to_bits());
            cases::mov(&mut w, 255, 3f32.to_bits());
            w.extend(cases::image(op, 254, true));
            if write {
                cases::mov(&mut w, 254, 0)
            } else {
                cases::copy(&mut w, 100, 254)
            }
            w.extend([cases::VM, cases::END]);
            assert!(execute(&cases::words_bytes(&w), &[3f32.to_bits(); 24]).is_err());
        }
    }
}
