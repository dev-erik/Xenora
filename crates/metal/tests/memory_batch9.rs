// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::Architecture::Gfx1030;
#[path = "../../ref/tests/support/memory_batch9.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_ninth_thirty_four_memory_forms() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let mut count = 0;
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
            let config = xenora_shader::WaveConfig {
                size: if lanes == 64 {
                    xenora_shader::WaveSize::Wave64
                } else {
                    xenora_shader::WaveSize::Wave32
                },
                launch: if lanes >= 32 {
                    xenora_shader::WaveLaunch::FullWavesRequired
                } else {
                    xenora_shader::WaveLaunch::PartialAllowed
                },
            };
            let shader = xenora_shader::compile_with_wave_config(Gfx1030, &c.code, config)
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
    assert_eq!(count, 4916);
    println!("ninth memory batch: {count} native dispatches");
}

#[test]
#[ignore = "requires native Metal"]
fn exceptional_float_inputs_reject_before_gpu_work() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for c in cases::input_negative_cases() {
        let shader =
            xenora_shader::compile(Gfx1030, &c.code).unwrap_or_else(|e| panic!("{}: {e}", c.label));
        let error = gpu.run_compiled_words(&shader, &c.input).unwrap_err();
        assert!(
            error.to_string().contains("sampling requires")
                || shader.validate_launch(c.input.len()).is_err(),
            "{}: {error}",
            c.label
        );
    }
}
