// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
#[path = "../../ref/tests/support/mask_completion.rs"]
mod cases;
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
#[test]
#[ignore = "requires native Metal; lead executes"]
fn native_mask_completion_matrix() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    for key in [
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"), "{key}");
    }
    let mut covered = [false; 10];
    let mut dispatches = 0;
    assert_eq!(cases::scalar_cases().len(), 672);
    assert_eq!(cases::vector_cases().len(), 1380);
    assert_eq!(cases::partial_cases().len(), 10);
    let gpu = xenora_metal::NativeCompute::new().unwrap();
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
        let shader = compile_with_wave_config(Gfx1030, &c.code, config)
            .unwrap_or_else(|e| panic!("{}: {e}", c.label));
        for (index, name) in cases::NAMES.iter().enumerate() {
            covered[index] |= shader.disassembly.contains(name);
        }
        assert_eq!(
            gpu.run_compiled_words(&shader, &c.input).unwrap(),
            c.expected,
            "{}",
            c.label
        );
        dispatches += 1;
    }
    assert!(covered.into_iter().all(|c| c));
    assert_eq!(dispatches, 2062);
    println!(
        "mask completion: 10 forms, {dispatches} native dispatches (672 scalar, 1380 full-wave vector, 10 partial Wave32)"
    );
}
