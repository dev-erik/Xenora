// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::Architecture::Gfx1030;
#[path = "../../ref/tests/support/memory_batch5.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_fifth_fifty_memory_forms() {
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
    assert_eq!(count, 1952);
    println!("fifth memory batch: {count} native dispatches");
}

#[test]
#[ignore = "requires native Metal"]
fn buffer_formatted_transfer_known_answer() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    // Matching four-channel UINT descriptor s[12:15]. Copy 16 bytes to offset 48.
    let code: Vec<u8> = [
        0xe00c1000u32,
        0x80030302,
        0xbf8c3f70,
        0xe01c1030,
        0x80030302,
        0xbbfd0000,
        0xbf810000,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let shader = xenora_shader::compile(Gfx1030, &code).unwrap();
    let input: Vec<u32> = (0..24).map(|i| 0x12345678u32.wrapping_mul(i + 1)).collect();
    let mut expected = input.clone();
    expected[12..16].copy_from_slice(&input[0..4]);
    assert_eq!(
        xenora_metal::NativeCompute::new()
            .unwrap()
            .run_compiled_words(&shader, &input)
            .unwrap(),
        expected
    );
}
