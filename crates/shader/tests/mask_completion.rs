// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../ref/tests/support/mask_completion.rs"]
mod cases;
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
#[test]
fn all_mask_native_programs_compile() {
    assert_eq!(cases::scalar_cases().len(), 672);
    assert_eq!(cases::vector_cases().len(), 1380);
    assert_eq!(cases::partial_cases().len(), 10);
    let mut covered = [false; 10];
    let mut count = 0;
    for c in cases::scalar_cases()
        .into_iter()
        .chain(cases::vector_cases())
        .chain(cases::partial_cases())
    {
        let config = WaveConfig {
            size: if c.wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if c.input.len() == 13 {
                WaveLaunch::PartialAllowed
            } else {
                WaveLaunch::FullWavesRequired
            },
        };
        let shader = compile_with_wave_config(Gfx1030, &c.code, config)
            .unwrap_or_else(|e| panic!("{}: {e}", c.label));
        assert!(shader.msl.contains("output[index]"));
        for (i, name) in cases::NAMES.iter().enumerate() {
            covered[i] |= shader.disassembly.contains(name);
        }
        count += 1;
    }
    assert!(covered.into_iter().all(|c| c));
    assert_eq!(count, 2062);
    println!(
        "compiled {count} cases covering all ten mask forms, including ten partial Wave32 launches"
    );
}
#[test]
fn unsupported_mask_contracts_fail_closed() {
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
fn graphics_rejects_all_ten_forms_even_when_skipped() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    xenora_shader::compile_graphics(Gfx1030, vs, ps).unwrap();
    let forms: Vec<Vec<u32>> = [44, 45, 57, 58, 70, 71]
        .into_iter()
        .map(|op| vec![cases::sop(op, 20, 16)])
        .chain([false, true].into_iter().flat_map(|a| {
            [false, true]
                .into_iter()
                .map(move |w| cases::vector(a, w, 3, 1, 2))
        }))
        .collect();
    for form in forms {
        for skip in [false, true] {
            for vertex in [false, true] {
                let mut w = vec![];
                if skip {
                    w.push(0xbf820000 | form.len() as u32);
                }
                w.extend(&form);
                let mut code = cases::bytes(&w);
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
                            other => panic!("wrong rejection: {other}"),
                        }
                    }
                    other => panic!("wrong stage: {other}"),
                }
            }
        }
    }
}
