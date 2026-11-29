// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch5.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn fifth_fifty_literal_answers() {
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
            assert!(c.input.len() <= 4096);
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
fn fifth_batch_negative_contracts() {
    for c in cases::negative_cases() {
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
}
#[test]
fn shared_api_counts() {
    println!(
        "batch5 matrix={} interactions={} negatives={}",
        cases::matrix(1).len(),
        cases::interaction_cases(1).len(),
        cases::negative_cases().len()
    );
    assert_eq!(cases::BUFFER_OPS.len(), 50);
    assert_eq!(cases::matrix(1).len(), 438);
    assert_eq!(cases::interaction_cases(1).len(), 50);
    assert_eq!(cases::negative_cases().len(), 2591);
}

#[test]
fn raw_buffer_fields_and_spans() {
    for op in cases::BUFFER_OPS.into_iter().chain(cases::LEGACY_OPS) {
        for returning in [false, true] {
            if returning && !cases::atomic(op) {
                continue;
            }
            let data = 256 - cases::sources(op) as u32;
            let bytes = cases::words_bytes(&cases::buffer(op, data, 4095, returning));
            assert_eq!(
                xenora_ref::decode(&bytes).unwrap()[0].op,
                xenora_ref::Op::BufferMemory {
                    opcode: op as u8,
                    address: 2,
                    data: data as u8,
                    resource: cases::resource(op) as u8,
                    offset: 4095,
                    returning
                }
            );
            for len in 1..8 {
                assert!(
                    xenora_ref::decode(&bytes[..len]).is_err(),
                    "op={op} len={len}"
                );
            }
        }
    }
    let known = cases::words_bytes(&[0xe00c1000, 0x80030302]);
    assert_eq!(
        xenora_ref::decode(&known).unwrap()[0].op,
        xenora_ref::Op::BufferMemory {
            opcode: 3,
            address: 2,
            data: 3,
            resource: 12,
            offset: 0,
            returning: false
        }
    );
}
#[test]
fn legacy_indexed_word_abi_still_executes() {
    let code = cases::words_bytes(&[
        0xe0302000,
        0x80000300,
        cases::VM,
        0xe0702000,
        0x80010300,
        cases::VS,
        cases::END,
    ]);
    assert_eq!(
        execute(&code, &[1, 0xffffffff, 0x12345678]).unwrap(),
        vec![1, 0xffffffff, 0x12345678]
    );
}

#[test]
fn raw_descriptor_requires_four_normal_sgprs() {
    for resource in (0..=124).step_by(4) {
        let mut raw = cases::buffer(12, 3, 0, false);
        raw[1] = (raw[1] & !0x1f0000) | (resource / 4) << 16;
        assert_eq!(
            xenora_ref::decode(&cases::words_bytes(&raw)).is_ok(),
            resource <= 100,
            "resource={resource}"
        );
    }
}
