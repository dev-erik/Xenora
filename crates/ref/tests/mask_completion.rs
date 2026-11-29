// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/mask_completion.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute_with_wave_config};
#[test]
fn independent_mask_execution_matrix() {
    for c in cases::scalar_cases()
        .into_iter()
        .chain(cases::vector_cases())
        .chain(cases::partial_cases())
    {
        let config = WaveConfig {
            size: if c.wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if c.input.len() == 13 {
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
fn unsupported_mask_contracts_fail_closed() {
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
