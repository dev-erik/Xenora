// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch7.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute_with_wave_config};
#[test]
fn batch7_known_answers() {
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
fn batch7_negative_contracts() {
    for c in cases::negative_cases() {
        assert!(
            xenora_ref::execute(&c.code, &c.input).is_err(),
            "{}",
            c.label
        );
    }
}

#[test]
fn batch7_input_contracts() {
    for c in cases::input_negative_cases() {
        assert!(xenora_ref::decode(&c.code).is_ok(), "{}", c.label);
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
        assert_eq!(cases::matrix(lanes).len(), 1128);
        assert_eq!(cases::interaction_cases(lanes).len(), 74);
        assert_eq!(
            cases::matrix(lanes).len() + cases::interaction_cases(lanes).len(),
            1202
        );
    }
    assert_eq!(cases::negative_cases().len(), 2231);
    assert_eq!(cases::input_negative_cases().len(), 608);
}

#[test]
fn independent_raw_image_fields_and_lengths() {
    use xenora_ref::{Op, decode};
    for opcode in cases::IMAGE_OPS {
        let mask = if opcode == 14 {
            15
        } else if opcode == 16 {
            3
        } else {
            1
        };
        let raw = cases::image(opcode, 4, mask, false);
        assert_eq!(raw[0] & (1 << 12), if opcode == 14 { 0 } else { 1 << 12 });
        let bytes = cases::words_bytes(&raw);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(
            decoded[0].op,
            Op::ImageMemory {
                opcode: opcode as u8,
                address: 2,
                data: 4,
                resource: 0,
                dmask: mask as u8,
                returning: false
            }
        );
        for length in 1..8 {
            assert!(decode(&bytes[..length]).is_err());
        }
        let mut bad = raw;
        bad[0] ^= 1 << 12;
        assert!(decode(&cases::words_bytes(&bad)).is_err());
    }
}

#[test]
fn image_info_full_mask_decodes_but_execution_rejects() {
    let mut raw = cases::image(14, 4, 15, false);
    raw.extend([cases::VM, cases::END]);
    let code = cases::words_bytes(&raw);
    assert!(xenora_ref::decode(&code).is_ok());
    assert!(xenora_ref::execute(&code, &cases::input(1)).is_err());
}
