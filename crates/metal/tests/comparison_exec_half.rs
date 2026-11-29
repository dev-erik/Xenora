// SPDX-License-Identifier: GPL-3.0-or-later
//! GPU expected values come only from test-owned host predicates/raw fixtures.
#![cfg(feature = "gpu-tests")]
#[path = "../../ref/tests/comparison_exec_half.rs"]
mod oracle;
use oracle::{Case, Observe};
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
fn config(wave64: bool) -> WaveConfig {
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
    }
}
#[test]
fn all_fifty_cmpx_runtime_programs_compile_cpu_only() {
    for (op, wide) in oracle::forms() {
        for wave64 in [false, true] {
            for observe in oracle::OBSERVATIONS {
                if !wave64 && matches!(observe, Observe::ExecHigh) {
                    continue;
                }
                let c = Case {
                    op,
                    wide,
                    wave64,
                    exec: 0x80000001_55555555,
                    rhs: 0x285,
                    observe,
                    scc: true,
                };
                let shader = compile_with_wave_config(Gfx1030, &oracle::program(c), config(wave64))
                    .unwrap_or_else(|e| panic!("{c:?}: {e}"));
                assert!(
                    shader.msl.len() < 256 * 1024,
                    "{c:?}: excessive replay growth"
                );
            }
        }
    }
}
#[test]
fn runtime_consumers_fail_closed_cpu_only() {
    for (name, wave64, code) in oracle::rejected_programs() {
        assert!(
            compile_with_wave_config(Gfx1030, &code, config(wave64)).is_err(),
            "{name} wave64={wave64}"
        );
    }
}
// Capture one RHS per guest wave before narrowing EXEC, so each pipeline can
// test the full operand cross-product without a compile per RHS.
fn runtime_program(c: Case) -> Vec<u8> {
    let mut code = oracle::program(c);
    code[12..20].copy_from_slice(&oracle::bytes(&[0x7e100501, 0x7e040208]));
    code
}
fn gpu_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for (op, wide) in oracle::forms() {
        for wave64 in [false, true] {
            for observe in [Observe::Move, Observe::Normal] {
                cases.push(Case {
                    op,
                    wide,
                    wave64,
                    exec: u64::MAX,
                    rhs: 0,
                    observe,
                    scc: true,
                });
            }
        }
    }
    for (op, wide) in [
        (218, false),
        (248, true),
        (209, false),
        (215, true),
        (159, false),
        (159, true),
    ] {
        for wave64 in [false, true] {
            for (i, observe) in [
                Observe::Xor,
                Observe::ExecLow,
                Observe::VccLow,
                Observe::VccHigh,
                Observe::Scc,
                Observe::Chain,
                Observe::Move,
                Observe::Scc,
            ]
            .into_iter()
            .enumerate()
            {
                cases.push(Case {
                    op,
                    wide,
                    wave64,
                    exec: if i == 6 { 0 } else { 0x80000001_55555555 },
                    rhs: 0,
                    observe,
                    scc: i % 2 == 0,
                });
            }
            if wave64 {
                cases.push(Case {
                    op,
                    wide,
                    wave64,
                    exec: 0x80000001_55555555,
                    rhs: 0,
                    observe: Observe::ExecHigh,
                    scc: true,
                });
            }
        }
    }
    assert!(cases.len() <= 320);
    cases
}
#[test]
fn native_matrix_runtime_rhs_compiles_and_matches_reference_cpu_only() {
    for c in gpu_cases() {
        compile_with_wave_config(Gfx1030, &runtime_program(c), config(c.wave64))
            .unwrap_or_else(|e| panic!("{c:?}: {e}"));
        let mut data = oracle::operand_input(c.op, if c.wave64 { 64 } else { 13 });
        data[0] = if c.op == 159 { 0x285 } else { 0x80000001 };
        let expected = oracle::expected(Case { rhs: data[0], ..c }, &data);
        let rc = xenora_ref::WaveConfig {
            size: if c.wave64 {
                xenora_ref::WaveSize::Wave64
            } else {
                xenora_ref::WaveSize::Wave32
            },
            launch: if c.wave64 {
                xenora_ref::WaveLaunch::FullWavesRequired
            } else {
                xenora_ref::WaveLaunch::PartialAllowed
            },
        };
        assert_eq!(
            xenora_ref::execute_with_wave_config(&runtime_program(c), &data, rc).unwrap(),
            expected,
            "{c:?}"
        );
    }
}
#[test]
#[ignore = "requires native Metal; run explicitly"]
fn native_all_fifty_cmpx_wave32_wave64_masks_flags_and_chains() {
    for flag in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(
            std::env::var(flag).as_deref(),
            Ok("1"),
            "required Metal flag {flag}"
        );
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let mut dispatches = [0usize; 3]; // full Wave32, full Wave64, partial Wave32
    let mut covered = [
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    ];
    let mut shader_cases = 0usize;
    for c in gpu_cases() {
        shader_cases += 1;
        let shader =
            compile_with_wave_config(Gfx1030, &runtime_program(c), config(c.wave64)).unwrap();
        let width = if c.wave64 { 64 } else { 32 };
        let rhs_values = oracle::rhs_values(c.op);
        // Every RHS has its own wave and all data classes occur in each wave.
        let mut input = Vec::new();
        let mut want = Vec::new();
        for rhs in rhs_values {
            let mut wave = oracle::operand_input(c.op, width);
            wave[0] = rhs;
            want.extend(oracle::expected(Case { rhs, ..c }, &wave));
            input.extend(wave);
        }
        assert_eq!(
            gpu.run_compiled_words(&shader, &input).unwrap(),
            want,
            "{c:?}"
        );
        let mode = usize::from(c.wave64);
        dispatches[mode] += 1;
        covered[mode].insert((c.op, c.wide));
        if !c.wave64 {
            // One partial launch per case; full waves above exhaust RHS values.
            let rhs = if c.op == 159 {
                0x285
            } else if c.op >= 216 {
                0xa5a57c01
            } else {
                0x80000001
            };
            {
                let mut wave = oracle::operand_input(c.op, 13);
                wave[0] = rhs;
                assert_eq!(
                    gpu.run_compiled_words(&shader, &wave).unwrap(),
                    oracle::expected(Case { rhs, ..c }, &wave),
                    "partial13 {c:?} rhs={rhs:08x}"
                );
                dispatches[2] += 1;
                covered[2].insert((c.op, c.wide));
            }
        }
    }
    assert_eq!(shader_cases, 302);
    assert_eq!(dispatches, [148, 154, 148]);
    assert!(covered.iter().all(|forms| forms.len() == 50));
    eprintln!(
        "CMPX half/U32 native GPU: {shader_cases} shader cases, {} successful dispatches; full Wave32={} ({} distinct forms), full Wave64={} ({} distinct forms), partial Wave32={} ({} distinct forms). CPU oracle/compile tests are separate and excluded.",
        dispatches.iter().sum::<usize>(),
        dispatches[0],
        covered[0].len(),
        dispatches[1],
        covered[1].len(),
        dispatches[2],
        covered[2].len()
    );
}
