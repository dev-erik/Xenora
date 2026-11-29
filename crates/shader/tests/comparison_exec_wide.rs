// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded runtime EXEC admission and CPU checks of generated scalar expressions.
use xenora_shader::{
    Architecture::Gfx1030, CompiledShader, WaveConfig, WaveLaunch, WaveSize, compile,
    compile_graphics, compile_with_wave_config,
};

fn cmp(wide: bool, op: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            0xd4000000
                | (if matches!(op, 48..=63 | 176..=184) {
                    126
                } else {
                    106
                })
                | op << 16,
            (256 + a) | (256 + b) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7c000000 | op << 17 | b << 9 | (256 + a)]
    }
}
fn mov(dst: u32, src: u32) -> u32 {
    0x7e000200 | dst << 17 | src
}
fn restore(wave64: bool) -> Vec<u32> {
    let mut words = vec![0xbefe03c1];
    if wave64 {
        words.push(0xbeff03c1);
    }
    words
}
fn program(body: &[u32]) -> Vec<u8> {
    let mut words = vec![
        0xe0302000,
        0x80000100,
        0xbf8c3f70,
        mov(2, 128),
        mov(3, 255),
        0xdeadbeef,
        mov(4, 128),
    ];
    words.extend(body);
    words.extend([0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000]);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn shader(body: &[u32], wave64: bool) -> CompiledShader {
    compile_with_wave_config(
        Gfx1030,
        &program(body),
        WaveConfig {
            size: if wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if wave64 {
                WaveLaunch::FullWavesRequired
            } else {
                WaveLaunch::PartialAllowed
            },
        },
    )
    .unwrap()
}
fn reject(body: &[u32], reason: &str) {
    let error = compile(Gfx1030, &program(body)).unwrap_err().to_string();
    assert!(error.contains(reason), "{error}");
}

#[test]
fn fifty_cmpx_forms_compile_with_masked_writes_in_both_wave_modes() {
    for wide in [false, true] {
        for op in (48..=63).chain(176..=184) {
            for wave64 in [false, true] {
                let mut body = cmp(wide, op, 1, 3);
                body.push(mov(3, 126));
                body.extend(restore(wave64));
                let s = shader(&body, wave64);
                assert!(s.disassembly.contains("v_cmpx_"));
                assert!(s.ir.contains("merge.exec"));
                assert!(s.msl.contains("lane_index >= grid"));
                assert_eq!(s.validate_launch(31).is_ok(), !wave64);
                assert!(s.validate_launch(64).is_ok());
                if wave64 {
                    assert!(s.msl.contains("lane = 32u"));
                }
            }
        }
    }
}

#[test]
fn graphics_rejects_every_cmpx_even_when_branch_skipped() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    compile_graphics(Gfx1030, vs, ps).unwrap();
    for wide in [false, true] {
        for op in (48..=63).chain(176..=184) {
            for skip in [false, true] {
                let comparison = cmp(wide, op, 1, 3);
                let mut words = if skip {
                    vec![0xbf820000 | comparison.len() as u32]
                } else {
                    vec![]
                };
                words.extend(comparison);
                for vertex in [false, true] {
                    let mut code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
                    code.extend_from_slice(if vertex { vs } else { ps });
                    let error = if vertex {
                        compile_graphics(Gfx1030, &code, ps)
                    } else {
                        compile_graphics(Gfx1030, vs, &code)
                    }
                    .unwrap_err();
                    let xenora_shader::CompileError::GraphicsStage { stage, error } = error else {
                        panic!("{error:?}")
                    };
                    assert_eq!(stage, if vertex { "vertex" } else { "pixel" });
                    let xenora_shader::CompileError::Verify { offset, reason } = *error else {
                        panic!("{error:?}")
                    };
                    assert_eq!(offset, if skip { 4 } else { 0 });
                    assert_eq!(reason, "typed comparisons require compute VCC lane masks");
                }
            }
        }
    }
}

#[test]
fn cmpx_requires_ready_sources_including_constant_predicates() {
    for wide in [false, true] {
        for op in (48..=63).chain(176..=184) {
            for (a, b) in [(6, 3), (1, 6)] {
                let mut body = cmp(wide, op, a, b);
                body.extend(restore(false));
                reject(&body, "source register is uninitialized");
            }
            let mut code = program(&[]);
            // Keep high words initialized but leave the low input word pending.
            let encoded: Vec<u8> = cmp(wide, op, 1, 3)
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            code.drain(8..12);
            let end = code.len() - 16;
            code.splice(end..end, encoded);
            let error = compile(Gfx1030, &code).unwrap_err().to_string();
            assert!(error.contains("pending a load wait"), "{error}");
        }
    }
}

#[test]
fn both_high_words_must_be_initialized_but_class_mask_is_single_word() {
    for wide in [false, true] {
        for op in (48..=63).chain(176..=184) {
            let mut body = cmp(wide, op, 4, 3);
            body.extend(restore(false));
            reject(&body, "source register is uninitialized");
            let mut body = cmp(wide, op, 1, 4);
            body.extend(restore(false));
            if op == 184 {
                shader(&body, false);
            } else {
                reject(&body, "source register is uninitialized");
            }
        }
    }
}

#[test]
fn pending_high_words_are_checked_except_unused_class_mask_high() {
    for wide in [false, true] {
        for op in (48..=63).chain(176..=184) {
            for pending in [2, 4] {
                let mut code = program(&[]);
                let mut body = vec![0xe0302000, 0x80000000 | pending << 8];
                body.extend(cmp(wide, op, 1, 3));
                body.extend(restore(false));
                body.push(0xbf8c3f70);
                let encoded: Vec<u8> = body.iter().flat_map(|w| w.to_le_bytes()).collect();
                let end = code.len() - 16;
                code.splice(end..end, encoded);
                let result = compile(Gfx1030, &code);
                if op == 184 && pending == 4 {
                    result.unwrap();
                } else {
                    let error = result.unwrap_err().to_string();
                    assert!(
                        error.contains("pending a load wait"),
                        "{op}/{pending}: {error}"
                    );
                }
            }
        }
    }
}
