// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{
    Architecture::Gfx1030, SharedMemoryConfig, compile, compile_graphics, compile_shared_memory,
};
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
const LGKM: u32 = 0xbf8cc07f;
#[test]
fn helper_geometry_and_counter_bounds() {
    for offset in [0, 60] {
        let program = bytes(&[
            0xd8f80000 | offset,
            0x03000000,
            LGKM,
            0xbf8a0000,
            0xbf810000,
        ]);
        let shader =
            compile_shared_memory(Gfx1030, &program, SharedMemoryConfig { workgroup_size: 64 })
                .unwrap();
        assert_eq!(shader.frame_words(), 128);
        assert_eq!(shader.workgroup_size(), 64);
        assert_eq!(shader.required_threadgroup_width(), 128);
        for groups in [1, 2, 32] {
            let input = vec![128; 128 * groups];
            shader.validate_input(&input).unwrap();
        }
        for len in [0, 64, 127, 129, 4097] {
            assert!(shader.validate_input(&vec![128; len]).is_err());
        }
        assert!(shader.validate_native_layout(32, 128).is_ok());
        for layout in [(16, 128), (64, 128), (32, 64)] {
            assert!(shader.validate_native_layout(layout.0, layout.1).is_err());
        }
        let mut input = vec![128; 128];
        input[64 + offset as usize / 4] = u32::MAX;
        assert!(shader.validate_input(&input).is_err());
    }
}
#[test]
fn rejects_other_paths_pending_events_and_invalid_shapes() {
    let program = bytes(&[0xd8f80000, 0x03000000, LGKM, 0xbf810000]);
    assert!(compile(Gfx1030, &program).is_err());
    for size in [0, 32, 128] {
        assert!(
            compile_shared_memory(
                Gfx1030,
                &program,
                SharedMemoryConfig {
                    workgroup_size: size
                }
            )
            .is_err()
        );
    }
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    for raw in [
        bytes(&[0xd8f80000, 0x03000000]),
        bytes(&[0xd8f40000, 0x03000000]),
        bytes(&[0xbf8a0000]),
    ] {
        for hidden in [false, true] {
            let mut code = vec![];
            if hidden {
                code.extend(bytes(&[0xbf820000 | (raw.len() as u32 / 4)]));
            }
            code.extend(&raw);
            code.extend(ps);
            assert!(compile_graphics(Gfx1030, vs, &code).is_err());
        }
    }
    for wrong in [0xbf8c3f70, 0xbbfd0000, 0xbcfd0000, 0xbf8a0000] {
        assert!(
            compile_shared_memory(
                Gfx1030,
                &bytes(&[0xd8f80000, 0x03000000, wrong, 0xbf810000]),
                SharedMemoryConfig { workgroup_size: 64 }
            )
            .is_err()
        );
    }
    for offset in [1, 2, 3, 64, 65532] {
        assert!(
            compile_shared_memory(
                Gfx1030,
                &bytes(&[0xd8f80000 | offset, 0x03000000, LGKM, 0xbf810000]),
                SharedMemoryConfig { workgroup_size: 64 }
            )
            .is_err()
        );
    }
    for dst in [0, 1] {
        assert!(
            compile_shared_memory(
                Gfx1030,
                &bytes(&[0xd8f80000, dst << 24, LGKM, 0xbf810000]),
                SharedMemoryConfig { workgroup_size: 64 }
            )
            .is_err()
        );
    }
}
