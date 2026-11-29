// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch6.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute_with_wave_config};
#[test]
fn batch6_known_answers() {
    for lanes in [1, 13, 32, 64] {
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
fn batch6_negative_contracts() {
    for c in cases::negative_cases() {
        assert!(
            xenora_ref::execute(&c.code, &c.input).is_err(),
            "{}",
            c.label
        );
    }
}

#[test]
fn shared_api_counts() {
    for lanes in [1, 13, 32, 64] {
        assert_eq!(cases::matrix(lanes).len(), 113);
        assert_eq!(cases::interaction_cases(lanes).len(), 35);
        assert_eq!(
            cases::matrix(lanes).len() + cases::interaction_cases(lanes).len(),
            148
        );
    }
    assert_eq!(cases::negative_cases().len(), 1229);
}

#[test]
fn expanded_frame_caps_and_legacy_limits() {
    let mut w = cases::ds(56, 0, 0, 3, 256);
    w.extend([cases::LGKM, cases::END]);
    let code = cases::words_bytes(&w);
    let config = WaveConfig {
        size: WaveSize::Wave64,
        launch: WaveLaunch::FullWavesRequired,
    };
    assert!(execute_with_wave_config(&code, &vec![0; 128 * 264], config).is_ok());
    assert!(xenora_ref::execute(&code, &vec![0; 129 * 264]).is_err());
    assert!(xenora_ref::execute(&code, &vec![0; 263]).is_err());
    assert!(xenora_ref::execute(&cases::words_bytes(&[cases::END]), &vec![0; 4097]).is_err());
}

#[test]
fn raw_decode_and_execution_admission_are_distinct() {
    use xenora_ref::{Op, decode};
    // E64 is a real move, but outside the bounded memory program contract.
    let mut words = cases::smem(0, 4, 0);
    words.extend([cases::LGKM, 0xd5810003, 0x02010004, cases::END]);
    let code = cases::words_bytes(&words);
    assert!(
        decode(&code)
            .unwrap()
            .iter()
            .any(|i| matches!(i.op, Op::MoveScalar(3, 4)))
    );
    assert!(xenora_ref::execute(&code, &[0; 24]).is_err());
    // GLOBAL requires GLC even at raw decode, unlike BUFFER CSUB.
    assert!(decode(&cases::words_bytes(&[0xdcd08000, 0x007d0300])).is_err());
    assert!(decode(&cases::words_bytes(&[0xe0d01000, 0x80000302])).is_ok());
    for words in [cases::smem(4, 4, 0), cases::typed(15, 3, 0)] {
        let bytes = cases::words_bytes(&words);
        assert!(decode(&bytes).is_ok());
        for length in 1..8 {
            assert!(decode(&bytes[..length]).is_err());
        }
    }
}
