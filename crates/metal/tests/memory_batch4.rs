// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::Architecture::Gfx1030;
#[path = "../../ref/tests/support/memory_batch4.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_fourth_fifty_memory_forms() {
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
    println!("fourth memory batch: {count} native dispatches");
}

#[test]
#[ignore = "requires native Metal"]
fn local_paired_wide_transfer_known_answer() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    // Read two separate 64-bit words, then write both captured pairs elsewhere.
    let code: Vec<u8> = [
        0xd9dc0700u32,
        0x03000002,
        0xbf8cc07f,
        0xd9380402,
        0x00050302,
        0xbf8cc07f,
        0xbf810000,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let shader = xenora_shader::compile(Gfx1030, &code).unwrap();
    let input: Vec<u32> = (0..24).map(|i| 0x12345678u32.wrapping_mul(i + 1)).collect();
    let mut expected = input.clone();
    expected[4..6].copy_from_slice(&input[0..2]);
    expected[8..10].copy_from_slice(&input[14..16]);
    assert_eq!(
        xenora_metal::NativeCompute::new()
            .unwrap()
            .run_compiled_words(&shader, &input)
            .unwrap(),
        expected
    );
}
