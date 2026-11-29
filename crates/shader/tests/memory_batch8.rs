// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
#[path = "../../ref/tests/support/memory_batch8.rs"]
mod cases;
#[test]
fn eighth_fifty_memory_forms_compile() {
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
            shader
                .validate_input(&c.input)
                .unwrap_or_else(|e| panic!("{}: {e}", c.label));
            count += 1;
        }
    }
    assert_eq!(count, 5684);
    println!("{count} eighth-batch memory programs compiled");
}
#[test]
fn eighth_memory_batch_rejects_invalid_programs() {
    let cases = cases::negative_cases();
    println!("{} new negative cases", cases.len());
    for c in cases {
        assert!(compile(Gfx1030, &c.code).is_err(), "{}", c.label);
    }
}
#[test]
fn graphics_rejects_all_new_forms_even_skipped() {
    let fixture = include_bytes!("../../../fixtures/rdna2/memory-batch8.bin");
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

#[test]
fn exceptional_float_inputs_reject_before_dispatch() {
    for c in cases::input_negative_cases() {
        let shader = compile(Gfx1030, &c.code).unwrap_or_else(|e| panic!("{}: {e}", c.label));
        let error = shader.validate_input(&c.input).unwrap_err();
        assert!(
            error.to_string().contains("sampling requires"),
            "{}: {error}",
            c.label
        );
    }
}

#[test]
fn sampled_input_admission_checks_last_frame_and_preserves_output_bits() {
    let case = cases::matrix(64).into_iter().next().unwrap();
    let shader = xenora_shader::compile_with_wave_config(
        Gfx1030,
        &case.code,
        xenora_shader::WaveConfig {
            size: xenora_shader::WaveSize::Wave64,
            launch: xenora_shader::WaveLaunch::FullWavesRequired,
        },
    )
    .unwrap();
    let mut input = case.input;
    for frame in input.as_chunks_mut::<24>().0 {
        frame[16..].fill(0x7fc00001);
    }
    assert!(shader.validate_input(&input).is_ok());
    input[63 * 24 + 15] = 0x7fc00001;
    assert!(shader.validate_input(&input).is_err());
    assert!(shader.validate_input(&input[..input.len() - 1]).is_err());
}

#[test]
fn output_bounds_reject_after_valid_decoding() {
    let mut count = 0;
    for c in cases::negative_cases()
        .into_iter()
        .filter(|c| c.label.ends_with(" output coordinate") || c.label.ends_with(" output mip"))
    {
        match compile(Gfx1030, &c.code).unwrap_err() {
            xenora_shader::CompileError::Verify { reason, .. } => assert_eq!(
                reason,
                "sample output coordinate or mip outside fixed resource"
            ),
            error => panic!("bounds case must decode before rejection: {error}"),
        }
        count += 1;
    }
    assert_eq!(count, 100);
}
