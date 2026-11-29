// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::Architecture::Gfx1030;
#[path = "../../ref/tests/support/memory_batch7.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_seventh_fifty_memory_forms() {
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
    assert_eq!(count, 4808);
    println!("seventh memory batch: {count} native dispatches");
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
            error.to_string().contains("floating memory requires"),
            "{}: {error}",
            c.label
        );
    }
}

#[test]
#[ignore = "requires native Metal"]
fn fixed_image_transfer_and_float_add_answers() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let code = cases::words_bytes(&[
        0xf0000100,
        0x00000402,
        cases::VM,
        0x7e060280,
        0x7e040288,
        0xf0240100,
        0x00000402,
        cases::VS,
        cases::END,
    ]);
    let shader = xenora_shader::compile(Gfx1030, &code).unwrap();
    let input: Vec<u32> = (0..24).map(|i| 0xaabb0000 + i).collect();
    let mut expected = input.clone();
    expected[8] = input[0];
    assert_eq!(gpu.run_compiled_words(&shader, &input).unwrap(), expected);
    let mut words = vec![];
    cases::mov(&mut words, 4, 0x40000000);
    words.extend([0xd8540000, 0x00000402, cases::LGKM, cases::END]);
    let shader = xenora_shader::compile(Gfx1030, &cases::words_bytes(&words)).unwrap();
    let mut input = vec![0x76543210; 24];
    input[0] = 0x3f800000;
    let mut expected = input.clone();
    expected[0] = 0x40400000;
    assert_eq!(gpu.run_compiled_words(&shader, &input).unwrap(), expected);
    input[0] = 0x7fc00001;
    assert!(gpu.run_compiled_words(&shader, &input).is_err());
}
