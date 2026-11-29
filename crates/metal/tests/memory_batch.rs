// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
#[path = "../../ref/tests/support/memory_batch.rs"]
mod cases;
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
#[test]
#[ignore = "requires native Metal"]
fn native_fifty_memory_forms() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"), "{key}");
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let mut count = 0;
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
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
            let shader = compile_with_wave_config(Gfx1030, &c.code, config)
                .unwrap_or_else(|e| panic!("{}: {e}", c.label));
            assert_eq!(
                gpu.run_compiled_words(&shader, &c.input)
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
            count += 1;
        }
    }
    assert_eq!(count, 412);
    println!("50 bounded memory forms: {count} native dispatches with byte-array expectations");
}
