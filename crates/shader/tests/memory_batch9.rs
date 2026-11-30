// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
#[path = "../../ref/tests/support/memory_batch9.rs"]
mod cases;
#[test]
fn ninth_thirty_four_memory_forms_compile() {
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
    assert_eq!(count, 4916);
    println!("{count} ninth-batch memory programs compiled");
}
#[test]
fn ninth_memory_batch_rejects_invalid_programs() {
    let cases = cases::negative_cases();
    assert_eq!(cases.len(), 2406);
    println!("{} new negative cases", cases.len());
    for c in cases {
        assert!(compile(Gfx1030, &c.code).is_err(), "{}", c.label);
    }
}
#[test]
fn graphics_rejects_all_new_forms_even_skipped() {
    let fixture = include_bytes!("../../../fixtures/rdna2/memory-batch9.bin");
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    assert_eq!(fixture.len(), 272);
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
            error.to_string().contains("sampling requires")
                || shader.validate_launch(c.input.len()).is_err(),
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

// These readiness tests encode a program locally; they do not use oracle helpers.
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn literal(dst: u32, value: u32) -> [u32; 2] {
    [0x7e0002ff | dst << 17, value]
}
fn pending_gather(dst: u32) -> Vec<u32> {
    let mut words = Vec::new();
    words.extend(literal(2, 0x3f000000));
    words.extend(literal(3, 0x3f000000));
    words.extend([0xf1000108, 0x00800002 | dst << 8]);
    words
}
#[test]
fn every_pending_result_blocks_reads_and_writes_until_load_completion() {
    for dst in [2, 3, 100, 252] {
        for register in dst..dst + 4 {
            for write in [false, true] {
                let access = if write {
                    literal(register, 123).to_vec()
                } else {
                    vec![0x7e000200 | 200 << 17 | 256 | register]
                };
                for before in [true, false] {
                    let mut words = pending_gather(dst);
                    if !before {
                        words.push(0xbf8c3f70);
                    }
                    words.extend(&access);
                    if before {
                        words.push(0xbf8c3f70);
                    }
                    words.push(0xbf810000);
                    let result = compile(Gfx1030, &bytes(&words));
                    if before {
                        assert!(
                            matches!(result, Err(xenora_shader::CompileError::Verify { reason, .. }) if reason.contains("pending VGPR")),
                            "dst={dst} register={register} write={write}"
                        );
                    } else {
                        assert!(
                            result.is_ok(),
                            "dst={dst} register={register} write={write}: {result:?}"
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn gather_cannot_mix_with_one_dimensional_sampling() {
    for sample_first in [false, true] {
        let mut gather = pending_gather(100);
        gather.push(0xbf8c3f70);
        let mut sample = literal(2, 0x3d000000).to_vec(); // 1/32: first 1D center.
        sample.extend([0xf0800100, 0x00806402, 0xbf8c3f70]);
        let mut words = if sample_first {
            sample.extend(gather);
            sample
        } else {
            gather.extend(sample);
            gather
        };
        words.push(0xbf810000);
        assert!(
            matches!(compile(Gfx1030,&bytes(&words)),Err(xenora_shader::CompileError::Verify {reason,..}) if reason=="cannot mix 1D samples and 2D gathers")
        );
    }
}
#[test]
fn output_store_completion_is_separate_from_gather_completion() {
    for wait in [0xbf8c3f70, 0xbf8c0f70, 0xbbfd0000] {
        let mut words = pending_gather(100);
        words.push(0xbf8c3f70);
        words.extend(literal(20, 0));
        words.extend(literal(21, 0));
        words.extend([0xf0241100, 0x00026414, wait, 0xbf810000]);
        assert_eq!(compile(Gfx1030, &bytes(&words)).is_ok(), wait == 0xbbfd0000);
    }
}

#[test]
fn output_bounds_are_verifier_rejections_after_valid_decoding() {
    let mut count = 0;
    for c in cases::negative_cases().into_iter().filter(|c| {
        c.label.ends_with("output coordinate eight") || c.label.ends_with("output mip nonzero")
    }) {
        assert!(
            xenora_decoder::decode(Gfx1030, &c.code).is_ok(),
            "{}",
            c.label
        );
        assert!(
            matches!(compile(Gfx1030,&c.code),Err(xenora_shader::CompileError::Verify{reason,..}) if reason=="sample output coordinate or mip outside fixed resource"),
            "{}",
            c.label
        );
        count += 1;
    }
    assert_eq!(count, 58);
}
