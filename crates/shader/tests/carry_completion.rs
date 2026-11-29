// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../ref/tests/support/carry_completion.rs"]
mod cases;
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
#[test]
fn all_seven_carry_programs_compile() {
    let mut covered = [false; 7];
    let mut count = 0;
    for c in cases::full_cases()
        .into_iter()
        .chain(cases::partial_cases())
        .chain(cases::edge_cases())
    {
        let config = WaveConfig {
            size: if c.wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if c.partial {
                WaveLaunch::PartialAllowed
            } else {
                WaveLaunch::FullWavesRequired
            },
        };
        let shader = compile_with_wave_config(Gfx1030, &c.code, config)
            .unwrap_or_else(|e| panic!("{}: {e}", c.label));
        assert!(shader.disassembly.contains(cases::FORMS[c.form].name));
        covered[c.form] = true;
        count += 1;
    }
    assert!(covered.into_iter().all(|x| x));
    assert_eq!(count, 2058);
    println!("carry completion: {count} compile cases, seven forms, 630 partial Wave32 cases");
}
#[test]
fn carry_contract_rejections() {
    for (label, wave64, code) in cases::negative_cases() {
        let config = WaveConfig {
            size: if wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: WaveLaunch::FullWavesRequired,
        };
        assert!(
            compile_with_wave_config(Gfx1030, &code, config).is_err(),
            "{label}"
        );
    }
}
#[test]
fn graphics_rejects_exact_carry_stage_and_offset() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    xenora_shader::compile_graphics(Gfx1030, vs, ps).unwrap();
    for f in cases::FORMS {
        for skip in [false, true] {
            for vertex in [false, true] {
                let instruction = cases::encoding(f, 3, 1, 2);
                let mut words = vec![];
                if skip {
                    words.push(0xbf820000 | instruction.len() as u32);
                }
                words.extend(instruction);
                let mut code = cases::bytes(&words);
                code.extend_from_slice(if vertex { vs } else { ps });
                let error = if vertex {
                    xenora_shader::compile_graphics(Gfx1030, &code, ps)
                } else {
                    xenora_shader::compile_graphics(Gfx1030, vs, &code)
                }
                .unwrap_err();
                match error {
                    xenora_shader::CompileError::GraphicsStage { stage, error } => {
                        assert_eq!(stage, if vertex { "vertex" } else { "pixel" });
                        match *error {
                            xenora_shader::CompileError::Verify { offset, reason } => {
                                assert_eq!(offset, if skip { 4 } else { 0 });
                                assert!(reason.contains("no graphics contract"), "{reason}");
                            }
                            other => panic!("{}: wrong rejection {other}", f.name),
                        }
                    }
                    other => panic!("{}: wrong stage {other}", f.name),
                }
            }
        }
    }
}
