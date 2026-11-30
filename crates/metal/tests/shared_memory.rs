// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::{Architecture::Gfx1030, SharedMemoryConfig, compile_shared_memory};
#[test]
#[ignore = "requires coordinated native Metal run"]
fn all_shared_counters_barrier_prevalues_aliases_and_preserved_finite_tails() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for frames in [1, 2, 32] {
        for observed in 0..16 {
            // Every counter gets +64. The selected counter then gets -64 after
            // a workgroup barrier, so its old values MUST be initial+32/+64.
            let mut words: Vec<u32> = Vec::new();
            for slot in 0..16 {
                words.extend([0xd8f80000 | (slot * 4), 0xff000000, 0xbf8cc07f]);
            }
            words.extend([
                0xbf8a0000,
                0xd8f40000 | (observed * 4),
                0xff000000,
                0xbf8cc07f,
                0x7e0603ff, // capture v255 into v3
                0x7ffe0280, // overwrite v255: captured result must survive
                0xbf810000,
            ]);
            let bytes: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let shader =
                compile_shared_memory(Gfx1030, &bytes, SharedMemoryConfig { workgroup_size: 64 })
                    .unwrap();
            let mut input = vec![0; frames * 128];
            for (group, frame) in input.as_chunks_mut::<128>().0.iter_mut().enumerate() {
                for (index, word) in frame.iter_mut().enumerate() {
                    *word = (1.0_f32 + (group * 128 + index) as f32).to_bits();
                }
                for slot in 0..16 {
                    frame[64 + slot] = 256 + (group * 128 + slot * 4) as u32;
                }
            }
            let actual = gpu.run_compiled_shared_memory(&shader, &input).unwrap();
            assert_eq!(actual.len(), input.len());
            for (before, after) in input
                .as_chunks::<128>()
                .0
                .iter()
                .zip(actual.as_chunks::<128>().0.iter())
            {
                let initial = before[64 + observed as usize];
                let mut prevalues = [after[0], after[32]];
                prevalues.sort();
                assert_eq!(prevalues, [initial + 32, initial + 64]);
                for wave in after[..64].as_chunks::<32>().0 {
                    assert!(wave.iter().all(|v| *v == wave[0]));
                }
                for slot in 0..16 {
                    assert_eq!(
                        after[64 + slot],
                        before[64 + slot] + if slot == observed as usize { 0 } else { 64 }
                    );
                }
                assert_eq!(&after[80..], &before[80..]);
            }
        }
    }
}

#[test]
#[ignore = "requires coordinated native Metal run"]
fn guest_lane_mapping_preserves_inputs_and_exposes_v2() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for frames in [1, 2, 32] {
        for copy_lane in [false, true] {
            // DS writes v255, leaving the initialized v3 observable at END.
            let mut words = vec![0xd8f8003cu32, 0xff000000, 0xbf8cc07f];
            if copy_lane {
                words.push(0x7e060302); // v_mov_b32 v3, v2
            }
            words.push(0xbf810000);
            let bytes: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let shader =
                compile_shared_memory(Gfx1030, &bytes, SharedMemoryConfig { workgroup_size: 64 })
                    .unwrap();
            // Every word is distinct, including between frames. Guest data
            // encodes finite normal floats; counters remain safely bounded.
            let mut input: Vec<u32> = (0..frames * 128).map(|i| 0x3f800000 + i as u32).collect();
            for (group, frame) in input.as_chunks_mut::<128>().0.iter_mut().enumerate() {
                for slot in 0..16 {
                    frame[64 + slot] = 1024 + (group * 16 + slot) as u32;
                }
            }
            let actual = gpu.run_compiled_shared_memory(&shader, &input).unwrap();
            let mut expected = input.clone();
            for frame in expected.as_chunks_mut::<128>().0 {
                if copy_lane {
                    for (lane, value) in frame[..64].iter_mut().enumerate() {
                        *value = lane as u32;
                    }
                }
                frame[79] += 64;
            }
            assert_eq!(actual, expected, "frames={frames}, copy_lane={copy_lane}");
        }
    }
}
