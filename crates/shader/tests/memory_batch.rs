// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../ref/tests/support/memory_batch.rs"]
mod cases;
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
#[test]
fn fifty_memory_forms_compile_with_frame_launch_validation() {
    assert_eq!(cases::forms().len(), 50);
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
            let config = WaveConfig {
                size: if lanes == 64 {
                    WaveSize::Wave64
                } else {
                    WaveSize::Wave32
                },
                launch: if lanes >= 32 {
                    WaveLaunch::FullWavesRequired
                } else {
                    WaveLaunch::PartialAllowed
                },
            };
            let shader = compile_with_wave_config(Gfx1030, &c.code, config)
                .unwrap_or_else(|e| panic!("{}: {e}", c.label));
            shader.validate_launch(c.input.len()).unwrap();
            assert!(shader.validate_launch(c.input.len() - 1).is_err());
            assert!(shader.validate_launch(4097).is_err());
        }
    }
}
#[test]
fn graphics_rejects_memory_even_in_skipped_code() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    for f in cases::forms() {
        for skip in [false, true] {
            for vertex in [false, true] {
                let mut w = if skip { vec![0xbf820002] } else { vec![] };
                w.extend(cases::memory(f.segment, f.op, 3, 0));
                let mut code = cases::words_bytes(&w);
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
                                assert!(reason.contains("no graphics contract"));
                            }
                            other => panic!("{other}"),
                        }
                    }
                    other => panic!("{other}"),
                }
            }
        }
    }
}
#[test]
fn wave_launch_counts_frames_not_words() {
    let mut code = cases::memory(2, 12, 3, 0);
    code.extend([cases::VM, cases::END]);
    for size in [WaveSize::Wave32, WaveSize::Wave64] {
        let shader = compile_with_wave_config(
            Gfx1030,
            &cases::words_bytes(&code),
            WaveConfig {
                size,
                launch: WaveLaunch::FullWavesRequired,
            },
        )
        .unwrap();
        assert_eq!(shader.memory_frame_words(), 24);
        assert!(shader.validate_launch(96).is_err()); // 96 words is only four logical lanes.
        shader.validate_launch(64 * 24).unwrap();
        for n in [0, 1, 23, 25, 4096, 4104] {
            assert!(shader.validate_launch(n).is_err());
        }
    }
}

#[test]
fn memory_negative_contracts_fail_before_dispatch() {
    let cases = cases::negative_cases();
    println!("{} negative memory admission cases", cases.len());
    for c in cases {
        let result = compile_with_wave_config(Gfx1030, &c.code, WaveConfig::default());
        assert!(
            result.is_err() || result.unwrap().validate_launch(c.input.len()).is_err(),
            "{}",
            c.label
        );
    }
}
