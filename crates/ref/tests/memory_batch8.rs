// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch8.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn batch8_known_answers() {
    assert_eq!(cases::OPS.len(), 50);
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
fn batch8_negative_contracts() {
    for c in cases::negative_cases() {
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
}
#[test]
fn batch8_input_contracts() {
    for c in cases::input_negative_cases() {
        assert!(xenora_ref::decode(&c.code).is_ok(), "{}", c.label);
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
}

#[test]
fn shared_api_counts_and_raw_decode() {
    for lanes in [1, 13, 32, 64] {
        assert_eq!(cases::matrix(lanes).len(), 1164);
        assert_eq!(cases::interaction_cases(lanes).len(), 257);
    }
    assert_eq!(cases::negative_cases().len(), 2022);
    assert_eq!(cases::input_negative_cases().len(), 1872);
    for op in cases::OPS {
        let code = cases::words_bytes(&cases::sample(op, 17, 255));
        let decoded = xenora_ref::decode(&code).unwrap();
        assert_eq!(
            decoded[0].op,
            xenora_ref::Op::ImageSampleMemory {
                opcode: op as u8,
                address: 17,
                data: 255,
                resource: 0,
                sampler: 16
            }
        );
        for len in 1..8 {
            assert!(xenora_ref::decode(&code[..len]).is_err());
        }
    }
}

#[test]
fn comparison_reference_requires_positive_normal() {
    for bits in [
        0u32, 1, 0x007fffff, 0x80000000, 0xbf800000, 0x7f800000, 0x7fc00000,
    ] {
        let code = cases::words_bytes(&cases::program(
            40,
            &cases::operands(40, 7, 0, bits),
            10,
            100,
            0,
        ));
        assert!(
            execute(&code, &cases::input(1)).is_err(),
            "reference {bits:x}"
        );
    }
}
