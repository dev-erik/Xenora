// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch3.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn third_fifty_literal_answers() {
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
fn third_batch_negative_contracts() {
    for c in cases::negative_cases() {
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
}
#[test]
fn ds_literal_mskor_and_rsub() {
    // DS_MSKOR_B32 v2,v3,v4; DS_RSUB_RTN_U32 v5,v2,v3 offset:4.
    let mut w = vec![];
    cases::mov(&mut w, 3, 0x00ff00ff);
    cases::mov(&mut w, 4, 0x5a005a00);
    w.extend([0xd8300000, 0x00040302, cases::LGKM]);
    cases::mov(&mut w, 3, 3);
    w.extend([
        0xd8880004,
        0x05000302,
        cases::LGKM,
        0xd8340008,
        0x00000502,
        cases::LGKM,
        cases::END,
    ]);
    let mut input = cases::input(1);
    input[0] = 0xa5a5ffff;
    input[1] = 5;
    let mut expected = input.clone();
    expected[0] = 0xff00ff00;
    expected[1] = 0xfffffffe;
    expected[2] = 5;
    assert_eq!(execute(&cases::words_bytes(&w), &input).unwrap(), expected);
}
#[test]
fn shared_api_counts() {
    println!(
        "batch3 matrix={} interactions={} negatives={}",
        cases::matrix(1).len(),
        cases::interaction_cases(1).len(),
        cases::negative_cases().len()
    );
    assert_eq!(cases::ATOMICS.len() * 2 + cases::DS_OPS.len(), 50);
    assert_eq!(cases::matrix(1).len(), 588);
    assert_eq!(cases::interaction_cases(1).len(), 82);
    assert_eq!(cases::negative_cases().len(), 1955);
}
#[test]
fn raw_ds_fields_and_truncations() {
    for op in cases::DS_OPS {
        let read = op >= 54;
        let w = cases::ds(
            op,
            2,
            if read { 0 } else { 255 },
            if matches!(op, 12 | 44) { 254 } else { 0 },
            (op >= 32).then_some(255),
            0,
        );
        let code = cases::words_bytes(&w);
        assert!(xenora_ref::decode(&code).is_ok(), "op={op}");
        for cut in 1..8 {
            assert!(xenora_ref::decode(&code[..cut]).is_err());
        }
    }
}
