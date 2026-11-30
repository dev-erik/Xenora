// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile, compile_with_wave_config,
};
#[path = "../../ref/tests/support/memory_batch9_extra.rs"]
mod cases;
fn config(width: usize) -> WaveConfig {
    WaveConfig {
        size: if width == 32 {
            WaveSize::Wave32
        } else {
            WaveSize::Wave64
        },
        launch: if width == 32 {
            WaveLaunch::PartialAllowed
        } else {
            WaveLaunch::FullWavesRequired
        },
    }
}
#[test]
fn extra_sixteen_compile_and_admit_inputs() {
    let mut count = 0;
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
            let shader = compile(Gfx1030, &c.code).unwrap_or_else(|e| panic!("{}: {e}", c.label));
            shader
                .validate_input(&c.input)
                .unwrap_or_else(|e| panic!("{}: {e}", c.label));
            count += 1;
        }
    }
    println!("{count} extra ordinary-frame programs compiled");
    assert_eq!(count, 456);
}
#[test]
fn addtid_compile_and_wave_dependent_bounds() {
    let mut count = 0;
    for width in [32, 64] {
        for lanes in if width == 32 {
            vec![1, 13, 32, 64, 128]
        } else {
            vec![64, 128]
        } {
            for c in cases::local_matrix(lanes, width)
                .into_iter()
                .chain(cases::local_interaction_cases(lanes, width))
            {
                let shader = compile_with_wave_config(Gfx1030, &c.code, config(width))
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label));
                assert_eq!(shader.memory_frame_words(), 264);
                shader.validate_input(&c.input).unwrap();
                count += 1;
                assert!(shader.validate_launch(129 * 264).is_err());
                assert!(shader.validate_launch(c.input.len() - 1).is_err());
            }
        }
    }
    println!("{count} ADDTID programs compiled");
    assert_eq!(count, 203);
}
#[test]
fn extra_rejections_and_numerical_preflight() {
    let mut count = 0;
    for c in cases::negative_cases() {
        let result = compile(Gfx1030, &c.code);
        assert!(
            result.is_err() || result.unwrap().validate_input(&c.input).is_err(),
            "{}",
            c.label
        );
        count += 1;
    }
    for c in cases::input_negative_cases() {
        let shader = compile(Gfx1030, &c.code).unwrap_or_else(|e| panic!("{}: {e}", c.label));
        assert!(shader.validate_input(&c.input).is_err(), "{}", c.label);
        count += 1;
    }
    for width in [32, 64] {
        for c in cases::local_negative_cases(width) {
            assert!(
                compile_with_wave_config(Gfx1030, &c.code, config(width)).is_err(),
                "{}",
                c.label
            );
            count += 1;
        }
    }
    assert_eq!(count, 641);
    println!("{count} extra malformed or numerical cases rejected");
}
#[test]
fn graphics_rejects_all_extra_forms_even_hidden() {
    let fixture = include_bytes!("../../../fixtures/rdna2/memory-batch9-extra.bin");
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    for ins in xenora_decoder::decode(Gfx1030, fixture).unwrap() {
        let raw = &fixture[ins.offset..ins.offset + usize::from(ins.byte_len)];
        for skip in [false, true] {
            for vertex in [false, true] {
                let mut code = vec![];
                if skip {
                    code.extend((0xbf820000u32 | (u32::from(ins.byte_len) / 4)).to_le_bytes());
                }
                code.extend(raw);
                code.extend_from_slice(if vertex { vs } else { ps });
                let result = if vertex {
                    xenora_shader::compile_graphics(Gfx1030, &code, ps)
                } else {
                    xenora_shader::compile_graphics(Gfx1030, vs, &code)
                };
                assert!(
                    matches!(result,Err(xenora_shader::CompileError::GraphicsStage{error,..})if matches!(*error,xenora_shader::CompileError::Verify{reason,..} if reason.contains("no graphics contract")))
                );
            }
        }
    }
}
#[test]
fn controls_need_binding_proof_and_retain_explicit_metadata() {
    for index in 0..11 {
        let mut bare = cases::control(index);
        bare.extend([cases::LGKM, cases::END]);
        assert!(compile(Gfx1030, &cases::words_bytes(&bare)).is_err());
    }
    let programs = cases::matrix(1);
    for c in programs
        .into_iter()
        .filter(|c| c.label.starts_with("control"))
    {
        let shader = compile(Gfx1030, &c.code).unwrap();
        assert!(shader.ir.contains("control binding proof:"));
        assert!(shader.ir.contains("control "));
        assert!(shader.msl.contains("// control "));
    }
}
// Local raw programs ensure wrong waits reach verification rather than failing decode.
#[test]
fn metadata_and_wrong_waits_never_release_transfers() {
    let load = [0xdc308000, 0x037d0000]; // GLOBAL_LOAD_DWORD v3, v[0:1], off.
    let store = vec![0x7e0802ff, 0x12345678, 0xdc708000, 0x007d0400];
    for (prefix, correct) in [(load.to_vec(), cases::VM), (store, cases::VS)] {
        for index in 0..11 {
            let mut w = prefix.clone();
            w.extend(cases::control(index));
            w.push(cases::END);
            let code = cases::words_bytes(&w);
            assert!(xenora_decoder::decode(Gfx1030, &code).is_ok());
            assert!(
                matches!(
                    compile(Gfx1030, &code),
                    Err(xenora_shader::CompileError::Verify { .. })
                ),
                "index{index}"
            );
            if index >= 4 {
                w.pop();
                w.extend([correct, cases::END]);
                assert!(
                    compile(Gfx1030, &cases::words_bytes(&w)).is_ok(),
                    "index{index}"
                );
            }
        }
    }
    for index in [2, 3] {
        for wrong in [cases::VM, cases::VS, cases::EXP, cases::DEPCTR] {
            let mut w = load.to_vec();
            w.push(cases::VM);
            w.extend(cases::control(index));
            w.extend([wrong, cases::END]);
            let code = cases::words_bytes(&w);
            assert!(xenora_decoder::decode(Gfx1030, &code).is_ok());
            assert!(
                matches!(compile(Gfx1030,&code),Err(xenora_shader::CompileError::Verify{reason,..})if reason.contains("completed"))
            );
            w.pop();
            w.extend([cases::LGKM_DIRECT, cases::END]);
            assert!(compile(Gfx1030, &cases::words_bytes(&w)).is_ok());
        }
    }
}
