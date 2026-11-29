// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
#[test]
fn buffer_format_read_compiles() {
    // buffer_load_format_x v3,v2,s[0:3],0 offen; vmcnt(0); end.
    let code: Vec<u8> = [0xe0001000u32, 0x80000302, 0xbf8c3f70, 0xbf810000]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    assert_eq!(compile(Gfx1030, &code).unwrap().memory_frame_words(), 24);
}
#[path = "../../ref/tests/support/memory_batch5.rs"]
mod cases;
#[test]
fn fifth_fifty_memory_forms_compile() {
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
    assert_eq!(count, 1952);
    println!("{count} fifth-batch memory programs compiled");
}
#[test]
fn fifth_memory_batch_rejects_invalid_programs() {
    let cases = cases::negative_cases();
    println!("{} new negative cases", cases.len());
    for c in cases {
        assert!(compile(Gfx1030, &c.code).is_err(), "{}", c.label);
    }
}
#[test]
fn graphics_rejects_all_new_forms_even_skipped() {
    let fixture = include_bytes!("../../../fixtures/rdna2/memory-batch5.bin");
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
