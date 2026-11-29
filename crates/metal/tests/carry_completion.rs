// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
#[path = "../../ref/tests/support/carry_completion.rs"]
mod cases;
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
#[test]
#[ignore = "native Metal; lead executes"]
fn native_carry_completion_matrix() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"), "{key}");
    }
    assert_eq!(cases::full_cases().len(), 1386);
    assert_eq!(cases::partial_cases().len(), 630);
    assert_eq!(cases::edge_cases().len(), 42);
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let mut covered = [false; 7];
    let mut count = 0;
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
        let shader = compile_with_wave_config(Gfx1030, &c.code, config)
            .unwrap_or_else(|e| panic!("{}: {e}", c.label));
        assert!(shader.disassembly.contains(cases::FORMS[c.form].name));
        covered[c.form] = true;
        assert_eq!(
            gpu.run_compiled_words(&shader, &c.input).unwrap(),
            c.expected,
            "{}",
            c.label
        );
        count += 1;
    }
    assert!(covered.into_iter().all(|x| x));
    assert_eq!(count, 2058);
    println!(
        "carry completion: seven forms, {count} native dispatches (1386 full-wave, 630 partial Wave32, 42 alias/high-reset cases)"
    );
}
