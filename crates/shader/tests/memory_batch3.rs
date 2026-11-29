// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
#[test]
fn local_reverse_subtract_compiles() {
    // v3=7; ds_rsub_rtn_u32 v4,v2,v3; lgkmcnt(0);
    // ds_write_b32 v2,v4 offset:4; lgkmcnt(0); end.
    let words = [
        0x7e060287u32,
        0xd8880000,
        0x04000302,
        0xbf8cc07f,
        0xd8340004,
        0x00000402,
        0xbf8cc07f,
        0xbf810000,
    ];
    let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(compile(Gfx1030, &code).unwrap().memory_frame_words(), 24);
}
#[path = "../../ref/tests/support/memory_batch3.rs"]
mod cases;
#[test]
fn third_fifty_memory_forms_compile() {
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
            shader.validate_launch(c.input.len()).unwrap();
            count += 1;
        }
    }
    assert_eq!(count, 2680);
    println!("{count} third-batch memory programs compiled");
}
#[test]
fn third_memory_batch_rejects_invalid_programs() {
    let cases = cases::negative_cases();
    println!("{} new negative cases", cases.len());
    for c in cases {
        assert!(compile(Gfx1030, &c.code).is_err(), "{}", c.label);
    }
}
#[test]
fn graphics_rejects_all_new_forms_even_skipped() {
    let fixture = include_bytes!("../../../fixtures/rdna2/memory-batch3.bin");
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    assert_eq!(fixture.len(), 400);
    for form in fixture.as_chunks::<8>().0.iter() {
        for skip in [false, true] {
            for vertex in [false, true] {
                let mut code = if skip {
                    0xbf820002u32.to_le_bytes().to_vec()
                } else {
                    vec![]
                };
                code.extend(form);
                code.extend_from_slice(if vertex { vs } else { ps });
                let result = if vertex {
                    xenora_shader::compile_graphics(Gfx1030, &code, ps)
                } else {
                    xenora_shader::compile_graphics(Gfx1030, vs, &code)
                };
                match result.unwrap_err() {
                    xenora_shader::CompileError::GraphicsStage { stage, error } => {
                        assert_eq!(stage, if vertex { "vertex" } else { "pixel" });
                        match *error {
                            xenora_shader::CompileError::Verify { offset, reason } => {
                                assert_eq!(offset, if skip { 4 } else { 0 });
                                assert!(reason.contains("no graphics contract"));
                            }
                            e => panic!("{e}"),
                        }
                    }
                    e => panic!("{e}"),
                }
            }
        }
    }
}
