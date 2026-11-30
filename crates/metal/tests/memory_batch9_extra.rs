// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::{Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize};
#[path = "../../ref/tests/support/memory_batch9_extra.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_remaining_sixteen_memory_forms() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let mut ordinary = 0;
    let mut local = 0;
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
            let shader = xenora_shader::compile(Gfx1030, &c.code)
                .unwrap_or_else(|e| panic!("{}: {e}", c.label));
            assert_eq!(
                gpu.run_compiled_words(&shader, &c.input)
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
            ordinary += 1;
        }
    }
    for width in [32, 64] {
        let config = WaveConfig {
            size: if width == 32 {
                WaveSize::Wave32
            } else {
                WaveSize::Wave64
            },
            launch: if width == 32 {
                WaveLaunch::PartialAllowed
            } else {
                WaveLaunch::FullWavesRequired
            },
        };
        for lanes in if width == 32 {
            vec![1, 13, 32, 64, 128]
        } else {
            vec![64, 128]
        } {
            for c in cases::local_matrix(lanes, width)
                .into_iter()
                .chain(cases::local_interaction_cases(lanes, width))
            {
                let shader = xenora_shader::compile_with_wave_config(Gfx1030, &c.code, config)
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label));
                assert_eq!(
                    gpu.run_compiled_words(&shader, &c.input)
                        .unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                    c.expected,
                    "{} wave{width}",
                    c.label
                );
                local += 1;
            }
        }
    }
    assert_eq!(ordinary, 456);
    assert_eq!(local, 203);
    println!("extra memory batch: {ordinary} ordinary + {local} ADDTID native dispatches");
}
