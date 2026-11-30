// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::NativeCompute;
use xenora_shader::{GlobalAddtidConfig, WaveSize, compile_global_addtid};
const VM: u32 = 0xbf8c3f70;
const VS: u32 = 0xbbfd0000;
const END: u32 = 0xbf810000;
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn input(frames: usize) -> Vec<u32> {
    (0..frames)
        .flat_map(|f| {
            (0..1152).map(move |i| match i {
                0..1024 => 0x10000000 + 0x10000 * f as u32 + i as u32,
                1024..1088 => 0x80000000 + (i - 1024) as u32,
                _ => 0xdead0000 + i as u32,
            })
        })
        .collect()
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn known_answers_all_words_both_guest_wave_sizes() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = NativeCompute::new().unwrap();
    let mut dispatches = 0;
    for (wave, n, upper) in [(WaveSize::Wave32, 32, 1920), (WaveSize::Wave64, 64, 1792)] {
        let programs = [
            vec![0xdc588000, 0x03000000, VM, END],
            vec![
                0xdc588800, 0x08000000, VM, 0xdc5c8000, 0x800, VS, 0x7e060308, END,
            ],
            vec![0xdc588000 | upper, 0x03000000, VM, END],
            vec![
                0xdc5c8800, 0x300, VS, 0xdc588800, 0x08000000, VM, 0x7e060308, END,
            ],
            vec![0xdc5c8000, 0x300, 0x7e0602ff, 0x12345678, VS, END],
        ];
        for (case, words) in programs.iter().enumerate() {
            let shader = compile_global_addtid(&bytes(words), GlobalAddtidConfig { wave }).unwrap();
            for frames in [1, 2, 3, 32] {
                let data = input(frames);
                let mut expected = data.clone();
                for f in 0..frames {
                    let b = f * 1152;
                    for t in 0..n {
                        match case {
                            0 => expected[b + 1024 + t] = data[b + 512 + t],
                            1 => {
                                expected[b + 512 + t] = data[b + t];
                                expected[b + 1024 + t] = data[b + t];
                            }
                            2 => expected[b + 1024 + t] = data[b + 1024 - n + t],
                            3 => expected[b + t] = data[b + 1024 + t],
                            4 => {
                                expected[b + 512 + t] = data[b + 1024 + t];
                                expected[b + 1024 + t] = 0x12345678;
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                let actual = gpu.run_compiled_global_addtid(&shader, &data).unwrap();
                let independent =
                    xenora_ref::global_addtid::execute(&bytes(words), &data, n).unwrap();
                assert_eq!(
                    actual, independent,
                    "independent reference {wave:?} case{case} frames{frames}"
                );
                assert_eq!(actual, expected, "{wave:?} case{case} frames{frames}");
                dispatches += 1;
            }
        }
    }
    assert_eq!(dispatches, 40);
}

#[test]
#[ignore = "requires coordinated native Metal context; no dispatch"]
fn wrapper_rejects_invalid_frame_counts_before_dispatch() {
    let gpu = NativeCompute::new().unwrap();
    for wave in [WaveSize::Wave32, WaveSize::Wave64] {
        let shader = compile_global_addtid(
            &bytes(&[0xdc588000, 0x03000000, VM, END]),
            GlobalAddtidConfig { wave },
        )
        .unwrap();
        for len in [0, 1151, 33 * 1152] {
            let error = gpu
                .run_compiled_global_addtid(&shader, &vec![0; len])
                .unwrap_err();
            assert!(
                error.to_string().contains("global ADDTID launch"),
                "{error}"
            );
        }
    }
}
