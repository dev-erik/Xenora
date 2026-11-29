// SPDX-License-Identifier: GPL-3.0-or-later
//! Raw fixtures and host expectations are test-owned, not compiler helpers.
#![cfg(feature = "gpu-tests")]
#[path = "../../ref/tests/comparison_exec_integer.rs"]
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
fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for (op, wide) in oracle::forms() {
        for wave64 in [false, true] {
            for (exec, rhs, observe, high_xor) in [
                (u64::MAX, 0, Observe::Move, 0),
                (0x80000001_55555555, 0xabcd8000, Observe::Normal, 0x80000000),
                (
                    0x80000001_55555555,
                    match op & 7 {
                        2 => 1,
                        4 | 6 => 0,
                        _ => u32::MAX,
                    },
                    Observe::Chain,
                    0,
                ),
                (0, 0, Observe::Move, 0),
            ] {
                cases.push(Case {
                    exec,
                    rhs,
                    observe,
                    high_xor,
                    edge: true,
                    ..oracle::base(op, wide, wave64)
                });
            }
        }
        cases.push(Case {
            exec: 0x80000001_55555555,
            observe: Observe::NormalHigh,
            rhs: 1,
            ..oracle::base(op, wide, true)
        });
    }
    for (op, wide) in [
        (153, false),
        (154, true),
        (185, false),
        (186, true),
        (241, false),
        (242, true),
    ] {
        for wave64 in [false, true] {
            for (i, observe) in [
                Observe::VccLow,
                Observe::VccHigh,
                Observe::Scc,
                Observe::Scc,
                Observe::Chain,
                Observe::ExecLow,
                Observe::Move,
                Observe::Xor,
            ]
            .into_iter()
            .enumerate()
            {
                cases.push(Case {
                    exec: 0x80000001_55555555,
                    observe,
                    scc: i % 2 == 0,
                    alias: i == 5 && matches!(op, 154 | 186 | 242),
                    edge: true,
                    rhs: 1,
                    ..oracle::base(op, wide, wave64)
                });
            }
        }
        cases.push(Case {
            exec: 0x80000001_55555555,
            observe: Observe::ExecHigh,
            rhs: 1,
            ..oracle::base(op, wide, true)
        });
    }
    for (op, wide) in [(153, false), (185, true), (241, false), (244, true)] {
        for wave64 in [false, true] {
            for overlap in [false, true] {
                cases.push(Case {
                    overlap,
                    high_xor: if wide { 1 } else { 0x10000000 },
                    rhs: 0x80000001,
                    observe: Observe::Normal,
                    ..oracle::base(op, wide, wave64)
                });
            }
        }
    }
    for op in [155, 187, 243] {
        for wide in [false, true] {
            for wave64 in [false, true] {
                cases.push(Case {
                    alias: true,
                    edge: true,
                    exec: 0x80000001_55555555,
                    observe: Observe::ExecLow,
                    ..oracle::base(op, wide, wave64)
                });
            }
        }
    }
    assert_eq!(cases.len(), 490);
    cases
}
fn batch(c: Case) -> Vec<u32> {
    let width = if c.wave64 { 64 } else { 32 };
    // Lane zero is BOTH the high-word header and a tested low word. No packed
    // u64 array or extra header invocation is smuggled into the word-buffer ABI.
    // Two rotations cover all 41 low values even in Wave32, including
    // sign boundaries and each bit in either low source word.
    oracle::HIGHS
        .into_iter()
        .flat_map(|high| {
            [0, 19]
                .into_iter()
                .flat_map(move |shift| oracle::input(width, high, shift))
        })
        .collect()
}
#[test]
fn native_matrix_compiles_and_matches_reference_cpu_only() {
    let mut count = 0;
    for c in cases() {
        let shader = compile_with_wave_config(Gfx1030, &oracle::program(c), config(c.wave64))
            .unwrap_or_else(|e| panic!("{c:?}: {e}"));
        assert!(!shader.msl.contains("double"));
        assert!(
            shader.msl.len() < 256 * 1024,
            "{c:?}: excessive replay growth"
        );
        let data = batch(c);
        assert_eq!(oracle::run(c, &data), oracle::expected(c, &data), "{c:?}");
        count += 1;
        if !c.wave64 {
            let data = oracle::input(13, 0x7ff00000, 0);
            assert_eq!(
                oracle::run(c, &data),
                oracle::expected(c, &data),
                "partial {c:?}"
            );
        }
    }
    assert_eq!(count, 490);
}
#[test]
#[ignore = "requires native Metal; lead runs explicitly"]
fn native_forty_cmpx_both_waves_partial_masks_flags_pairs_and_chains() {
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
    let mut dispatches = [0usize; 3];
    let mut covered = [
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    ];
    for c in cases() {
        let shader =
            compile_with_wave_config(Gfx1030, &oracle::program(c), config(c.wave64)).unwrap();
        let data = batch(c);
        assert_eq!(
            gpu.run_compiled_words(&shader, &data).unwrap(),
            oracle::expected(c, &data),
            "{c:?}"
        );
        let mode = usize::from(c.wave64);
        dispatches[mode] += 1;
        covered[mode].insert((c.op, c.wide));
        if !c.wave64 {
            let data = oracle::input(13, 0x7ff00000, 0);
            assert_eq!(
                gpu.run_compiled_words(&shader, &data).unwrap(),
                oracle::expected(c, &data),
                "partial {c:?}"
            );
            dispatches[2] += 1;
            covered[2].insert((c.op, c.wide));
        }
    }
    assert_eq!(dispatches, [222, 268, 222]);
    assert!(covered.iter().all(|forms| forms.len() == 40));
    eprintln!(
        "CMPX integer: 490 shader cases; 712 successful dispatches: Wave32=222, Wave64=268, partial Wave32=222; 40 forms each. CPU tests excluded; not independent acceptance."
    );
}
