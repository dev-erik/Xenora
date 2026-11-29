// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::{Architecture::Gfx1030, compile};
#[test]
#[ignore = "requires native Metal"]
fn returning_global_atomic_add_known_answer() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let words = [
        0x7e060281u32,
        0xdcc98000,
        0x047d0300,
        0xbf8c3f70,
        0xdc708004,
        0x007d0400,
        0xbbfd0000,
        0xbf810000,
    ];
    let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    let shader = compile(Gfx1030, &code).unwrap();
    let mut input = vec![0x11223344; 24];
    input[0] = u32::MAX;
    let mut expected = input.clone();
    expected[0] = 0;
    expected[1] = u32::MAX;
    assert_eq!(
        xenora_metal::NativeCompute::new()
            .unwrap()
            .run_compiled_words(&shader, &input)
            .unwrap(),
        expected
    );
}
#[path = "../../ref/tests/support/memory_batch2.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_second_fifty_memory_forms() {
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
    assert_eq!(count, 3472);
    println!("second memory batch: {count} native dispatches");
}
