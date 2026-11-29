// SPDX-License-Identifier: GPL-3.0-or-later
// Original tests derived from AMD RDNA2 ISA guide 70648, sections 3.1, 12.3
// and 13.1.3: https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_graphics,
    compile_with_wave_config,
};
fn forms() -> Vec<u32> {
    [9, 10]
        .into_iter()
        .chain(36..=43)
        .chain([55, 56])
        .chain(60..=69)
        .collect()
}
fn wide(op: u32) -> bool {
    matches!(op, 10 | 36..=43 | 55 | 56)
}
fn encoding(op: u32, dst: u32, src: u32) -> u32 {
    0xbe800000 | dst << 16 | op << 8 | src
}
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn config(w64: bool) -> WaveConfig {
    WaveConfig {
        size: if w64 {
            WaveSize::Wave64
        } else {
            WaveSize::Wave32
        },
        launch: WaveLaunch::FullWavesRequired,
    }
}
fn mov(dst: u32, value: u32) -> [u32; 2] {
    [encoding(3, dst, 255), value]
}
fn program(body: &[u32]) -> Vec<u8> {
    let mut w = body.to_vec();
    w.extend([
        0xbefe03c1, 0xbeff03c1, 0x7e020280, 0xe0702000, 0x80010100, 0xbbfd0000, 0xbf810000,
    ]);
    bytes(&w)
}
#[test]
fn all_forms_compile_with_matching_wave_and_aliasing() {
    for op in forms() {
        for w64 in [false, true] {
            if op > 10 && wide(op) != w64 {
                continue;
            }
            for alias in [false, true] {
                for exec in [0, u64::MAX, 0x80000001_40000002] {
                    let mut w = mov(16, 0x80000018).to_vec();
                    w.extend(mov(17, 0x10000000));
                    w.extend(mov(126, exec as u32));
                    if w64 {
                        w.extend(mov(127, (exec >> 32) as u32));
                    }
                    w.push(encoding(op, if alias { 16 } else { 20 }, 16));
                    compile_with_wave_config(Gfx1030, &program(&w), config(w64))
                        .unwrap_or_else(|e| panic!("op={op} w64={w64} alias={alias}: {e}"));
                }
            }
        }
    }
}
#[test]
fn saveexec_width_mismatch_rejects_before_skipping_or_empty_exec() {
    for op in forms().into_iter().filter(|op| *op > 10) {
        for skip in [false, true] {
            for empty in [false, true] {
                let mut w = mov(16, 0).to_vec();
                w.extend(mov(17, 0));
                if empty {
                    w.extend(mov(126, 0));
                    w.extend(mov(127, 0));
                }
                if skip {
                    w.push(0xbf820001);
                }
                w.push(encoding(op, 20, 16));
                assert!(
                    compile_with_wave_config(Gfx1030, &program(&w), config(!wide(op))).is_err(),
                    "op={op} skip={skip} empty={empty}"
                );
            }
        }
    }
}
#[test]
fn sources_must_be_known_including_pair_high_and_runtime_lane_captures() {
    for op in forms() {
        for high in [false, true] {
            if high && !wide(op) {
                continue;
            }
            let mut w = vec![];
            if high {
                w.extend(mov(16, 0));
            } else if wide(op) {
                w.extend(mov(17, 0));
            }
            w.push(encoding(op, 20, 16));
            assert!(
                compile_with_wave_config(Gfx1030, &program(&w), config(wide(op))).is_err(),
                "uninitialized op={op} high={high}"
            );
            // BUFFER_LOAD v1; wait; READFIRSTLANE into one source SGPR.
            let mut w = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
            w.extend(mov(16, 0));
            w.extend(mov(17, 0));
            w.push(0x7e000501 | (16 + u32::from(high)) << 17);
            w.push(encoding(op, 20, 16));
            assert!(
                compile_with_wave_config(Gfx1030, &program(&w), config(wide(op))).is_err(),
                "runtime op={op} high={high}"
            );
        }
    }
}
#[test]
fn runtime_vcc_branch_regions_reject_scalar_masks() {
    for op in forms() {
        let mut w = vec![0xe0302000, 0x80000100, 0xbf8c3f70];
        w.extend(mov(16, 1));
        w.extend(mov(17, 1));
        // Runtime v_cmp_ne_u32 vcc, 0, v1; branch skips one mask operation.
        w.extend([0x7d8a0280, 0xbf870001, encoding(op, 20, 16)]);
        assert!(
            compile_with_wave_config(Gfx1030, &program(&w), config(wide(op))).is_err(),
            "op={op}"
        );
    }
}
#[test]
fn graphics_rejects_whole_stream_including_skipped_operations() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    for op in forms() {
        for skip in [false, true] {
            for vertex in [false, true] {
                let mut w = vec![];
                if skip {
                    w.push(0xbf820001);
                }
                w.push(encoding(op, 20, 16));
                let mut code = bytes(&w);
                code.extend_from_slice(if vertex { vs } else { ps });
                assert!(
                    if vertex {
                        compile_graphics(Gfx1030, &code, ps)
                    } else {
                        compile_graphics(Gfx1030, vs, &code)
                    }
                    .is_err(),
                    "op={op} skip={skip} vertex={vertex}"
                );
            }
        }
    }
}

#[test]
fn saveexec32_keeps_uninitialized_exec_high_unknown() {
    for op in 60..=69 {
        let mut words = Vec::from(mov(16, 0));
        words.push(encoding(op, 20, 16));
        words.extend([
            0xbefe03c1, 0x7e02027f, 0xe0702000, 0x80010100, 0xbbfd0000, 0xbf810000,
        ]);
        let error = compile_with_wave_config(Gfx1030, &bytes(&words), config(false)).unwrap_err();
        assert!(error.to_string().contains("known value"), "{op}: {error}");
    }
}
