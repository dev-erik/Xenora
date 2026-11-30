// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::{Architecture::Gfx1030, SharedMemoryConfig, compile_shared_memory};
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn shared_helper_frames_use_real_cross_wave_counter_and_preserve_tail() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let mut draws = 0;
    for groups in [1, 2, 32] {
        for offset in [0, 60] {
            for consume in [false, true] {
                let mut words = vec![0xd8f80000 | offset, 0x03000000, 0xbf8cc07f];
                if consume {
                    words.extend([0xbf8a0000, 0xd8f40000 | offset, 0x03000000, 0xbf8cc07f]);
                }
                words.push(0xbf810000);
                let code = bytes(&words);
                let shader = compile_shared_memory(
                    Gfx1030,
                    &code,
                    SharedMemoryConfig { workgroup_size: 64 },
                )
                .unwrap();
                let mut input = vec![0; 128 * groups];
                for (g, frame) in input.as_chunks_mut::<128>().0.iter_mut().enumerate() {
                    for (i, v) in frame.iter_mut().enumerate() {
                        *v = 0xdead0000 + g as u32 * 256 + i as u32;
                    }
                    for (c, v) in frame[64..80].iter_mut().enumerate() {
                        *v = 128 + g as u32 * 128 + c as u32;
                    }
                }
                let actual = gpu.run_compiled_shared_memory(&shader, &input).unwrap();
                xenora_ref::shared_memory::verify_output(
                    &code,
                    &input,
                    &actual,
                    xenora_ref::shared_memory::Config::default(),
                )
                .unwrap_or_else(|error| {
                    panic!("groups={groups} offset={offset} consume={consume}: {error}")
                });
                for (g, (before, after)) in input
                    .as_chunks::<128>()
                    .0
                    .iter()
                    .zip(actual.as_chunks::<128>().0)
                    .enumerate()
                {
                    let index = 64 + offset as usize / 4;
                    let initial = before[index];
                    let mut old = [after[0], after[32]];
                    old.sort();
                    let expected = if consume {
                        [initial + 32, initial + 64]
                    } else {
                        [initial, initial + 32]
                    };
                    assert_eq!(old, expected, "group{g}");
                    assert!(after[..32].iter().all(|v| *v == after[0]));
                    assert!(after[32..64].iter().all(|v| *v == after[32]));
                    for i in 64..128 {
                        assert_eq!(
                            after[i],
                            if i == index && !consume {
                                before[i] + 64
                            } else {
                                before[i]
                            },
                            "group{g} word{i}"
                        );
                    }
                }
                draws += 1;
            }
        }
    }
    assert_eq!(draws, 12);
}
