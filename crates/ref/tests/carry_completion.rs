// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/carry_completion.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute_with_wave_config};
#[test]
fn bit_serial_oracle_known_boundaries() {
    for (add, a, b, ci, result, carry) in [
        (false, 0, 0, false, 0, false),
        (false, 0, 0, true, u32::MAX, true),
        (false, u32::MAX, u32::MAX, true, u32::MAX, true),
        (false, 0, u32::MAX, true, 0, true),
        (false, 1, 0, true, 0, false),
        (false, u32::MAX, 0, true, 0xfffffffe, false),
        (true, u32::MAX, 1, false, 0, true),
        (true, u32::MAX, u32::MAX, true, u32::MAX, true),
        (true, 0, 0, true, 1, false),
        (true, 0x7fffffff, 1, false, 0x80000000, false),
    ] {
        assert_eq!(
            cases::ripple(add, a, b, ci),
            (result, carry),
            "{add} {a:x} {b:x} {ci}"
        );
    }
    assert_eq!(cases::value(cases::FORMS[2], 1, 0, false), (u32::MAX, true));
    assert_eq!(cases::value(cases::FORMS[2], 0, 1, false), (1, false));
}
#[test]
fn independent_carry_execution_matrix() {
    assert_eq!(cases::full_cases().len(), 1386);
    assert_eq!(cases::partial_cases().len(), 630);
    assert_eq!(cases::edge_cases().len(), 42);
    for c in cases::full_cases()
        .into_iter()
        .chain(cases::partial_cases())
        .chain(cases::edge_cases())
    {
        let config = WaveConfig {
            size: if c.wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if c.partial {
                WaveLaunch::PartialAllowed
            } else {
                WaveLaunch::FullWavesRequired
            },
        };
        let got = execute_with_wave_config(&c.code, &c.input, config)
            .unwrap_or_else(|e| panic!("{}: {e}", c.label));
        assert_eq!(got, c.expected, "{}", c.label);
    }
}
#[test]
fn carry_contract_rejections() {
    for (label, wave64, code) in cases::negative_cases() {
        let config = WaveConfig {
            size: if wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: WaveLaunch::FullWavesRequired,
        };
        assert!(
            execute_with_wave_config(&code, &vec![0; if wave64 { 64 } else { 32 }], config)
                .is_err(),
            "{label}"
        );
    }
}
