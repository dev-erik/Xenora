// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, SharedMemoryConfig, compile_shared_memory};
const WAIT: u32 = 0xbf8cc07f;
const END: u32 = 0xbf810000;
fn compile(
    words: &[u32],
) -> Result<xenora_shader::CompiledSharedMemory, xenora_shader::SharedMemoryError> {
    let bytes: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    compile_shared_memory(Gfx1030, &bytes, SharedMemoryConfig { workgroup_size: 64 })
}
#[test]
fn every_counter_checks_exact_bounds_in_every_frame() {
    for slot in 0..16 {
        for consume in [false, true] {
            let shader = compile(&[
                if consume { 0xd8f40000 } else { 0xd8f80000 } | (slot * 4),
                0xff000000,
                WAIT,
                0x7e0603ff,
                END,
            ])
            .unwrap();
            for frames in [1, 2, 32] {
                let mut input = vec![0; frames * 128];
                let boundary = if consume { 64 } else { u32::MAX - 64 };
                for frame in input.as_chunks_mut::<128>().0 {
                    frame[64 + slot as usize] = boundary;
                }
                shader.validate_input(&input).unwrap();
                for frame in 0..frames {
                    let index = frame * 128 + 64 + slot as usize;
                    input[index] = if consume { 63 } else { u32::MAX - 63 };
                    assert!(
                        shader
                            .validate_input(&input)
                            .unwrap_err()
                            .to_string()
                            .contains("arithmetic")
                    );
                    input[index] = boundary;
                }
            }
        }
    }
}
#[test]
fn pending_upper_register_aliases_require_lgkm() {
    for wait in [0xbf8c3f70, 0xbbfd0000, 0xbc7d0000, 0xbcfd0000] {
        for suffix in [
            vec![END],
            vec![0x7e0603ff, END],
            vec![0x7ffe0280, WAIT, END],
            vec![0xbf8a0000, WAIT, END],
            vec![0xd8f8003c, 0x03000000, WAIT, END],
        ] {
            let mut words = vec![0xd8f80000, 0xff000000, wait];
            words.extend(suffix);
            let error = compile(&words).unwrap_err().to_string();
            assert!(!error.contains("decoding"), "{error}");
            assert!(
                error.contains("pending") || error.contains("LGKM"),
                "{error}"
            );
        }
        compile(&[
            0xd8f80000, 0xff000000, wait, WAIT, 0x7e0603ff, 0x7ffe0280, END,
        ])
        .unwrap();
    }
}
#[test]
fn geometry_and_whole_frames_are_mandatory() {
    let words = [0xd8f80000u32, 0x03000000, WAIT, END];
    let bytes: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    for size in [0, 1, 32, 63, 65, 128, 256] {
        assert!(
            compile_shared_memory(
                Gfx1030,
                &bytes,
                SharedMemoryConfig {
                    workgroup_size: size
                }
            )
            .is_err()
        );
    }
    let shader = compile(&words).unwrap();
    for len in [0, 1, 64, 127, 129, 4095, 4097, 4224] {
        assert!(shader.validate_input(&vec![128; len]).is_err());
    }
    for (simd, width) in [(64, 128), (32, 64), (32, 0), (16, 128)] {
        assert!(shader.validate_native_layout(simd, width).is_err());
    }
    shader.validate_native_layout(32, 128).unwrap();
    assert_eq!(
        (
            shader.frame_words(),
            shader.workgroup_size(),
            shader.required_threadgroup_width()
        ),
        (128, 64, 128)
    );
}
#[test]
fn all_counter_program_accumulates_bounds_per_slot() {
    let mut words = Vec::new();
    for slot in 0..16 {
        words.extend([
            0xd8f80000 | (slot * 4),
            0xff000000,
            WAIT,
            0xbf8a0000,
            0xd8f40000 | (slot * 4),
            0xff000000,
            WAIT,
        ]);
    }
    words.extend([0x7e0603ff, END]);
    let shader = compile(&words).unwrap();
    let mut input = vec![0; 128];
    input[64..80].fill(64);
    shader.validate_input(&input).unwrap();
    for slot in 0..16 {
        input[64 + slot] = 63;
        assert!(shader.validate_input(&input).is_err());
        input[64 + slot] = 64;
    }
}
