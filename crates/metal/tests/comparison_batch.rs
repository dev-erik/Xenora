// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent comparison oracle: host comparisons, never a production helper.
#![cfg(feature = "gpu-tests")]
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
fn forms() -> Vec<(bool, u32)> {
    (137..=142)
        .chain(169..=174)
        .chain([128, 135, 192, 199])
        .chain(1..=6)
        .map(|op| (false, op))
        .chain(
            (128..=135)
                .chain(192..=199)
                .chain(137..=142)
                .chain(169..=174)
                .map(|op| (true, op)),
        )
        .collect()
}
fn cmp(wide: bool, op: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            0xd400006a | op << 16,
            (256 + a) | (256 + b) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7c000000 | op << 17 | b << 9 | (256 + a)]
    }
}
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
#[derive(Clone, Copy, Debug)]
struct Case {
    rhs: u32,
    exec: u64,
    alias: bool,
    repeat: bool,
    len: usize,
}
const CASES: [Case; 6] = [
    Case {
        rhs: 0,
        exec: u64::MAX,
        alias: false,
        repeat: false,
        len: 1,
    },
    Case {
        rhs: 0x8000,
        exec: 0x80000001_55555555,
        alias: false,
        repeat: true,
        len: 31,
    },
    Case {
        rhs: 0x80000000,
        exec: 0,
        alias: false,
        repeat: false,
        len: 32,
    },
    Case {
        rhs: 1,
        exec: u64::MAX,
        alias: false,
        repeat: true,
        len: 33,
    },
    Case {
        rhs: 0x7f800000,
        exec: 0x55555555_80000001,
        alias: false,
        repeat: false,
        len: 63,
    },
    Case {
        rhs: 0,
        exec: u64::MAX,
        alias: true,
        repeat: true,
        len: 65,
    },
];
fn program(wide: bool, op: u32, wave64: bool, case: Case, high: bool, exec_check: bool) -> Vec<u8> {
    let mut words = vec![
        0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0402ff, case.rhs, 0x7e0602ff, 0xa5a55a5a,
    ];
    // A previous, different comparison ensures replacement rather than ORing VCC.
    if case.repeat {
        words.extend(cmp(false, 199, 1, 2));
    }
    words.extend([0xbefe03ff, case.exec as u32]);
    if wave64 {
        words.extend([0xbeff03ff, (case.exec >> 32) as u32]);
    }
    words.extend(cmp(wide, op, 1, if case.alias { 1 } else { 2 }));
    // This masked write observes EXEC immediately after the comparison.
    if exec_check {
        words.push(0x7e060289);
    }
    words.push(0xbefe03c1);
    if wave64 {
        words.push(0xbeff03c1);
    }
    if !exec_check {
        words.push(if high { 0x7e06026b } else { 0x7e06026a });
    }
    words.extend([0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000]);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn predicate(op: u32, a: u32, b: u32) -> bool {
    let (relation, order) = match op {
        1..=6 => {
            let (a, b) = (f32::from_bits(a), f32::from_bits(b));
            // Ordered LG is false for either kind of NaN, unlike Rust !=.
            if a.is_nan() || b.is_nan() {
                return false;
            }
            (op, a.partial_cmp(&b).unwrap())
        }
        128..=135 => (op - 128, (a as i32).cmp(&(b as i32))),
        192..=199 => (op - 192, a.cmp(&b)),
        137..=142 => (op - 136, (a as i16).cmp(&(b as i16))),
        169..=174 => (op - 168, (a as u16).cmp(&(b as u16))),
        _ => panic!("not a comparison: {op}"),
    };
    use std::cmp::Ordering::{Equal, Greater, Less};
    match relation {
        0 => false,
        1 => order == Less,
        2 => order == Equal,
        3 => order != Greater,
        4 => order == Greater,
        5 => order != Equal,
        6 => order != Less,
        7 => true,
        _ => unreachable!(),
    }
}
const INPUTS: [u32; 24] = [
    0, 0x80000000, 1, 0x80000001, 0x007fffff, 0x807fffff, 0x00800000, 0x80800000, 0x3f800000,
    0xbf800000, 0x7f800000, 0xff800000, 0x7fc12345, 0xffc12345, 0x7f800001, 0xff800001, 0x7fffffff,
    0xffffffff, 0x00007fff, 0x00008000, 0xffff7fff, 0xffff8000, 0x12340001, 0xabcd0001,
];
fn expected(
    op: u32,
    input: &[u32],
    wave64: bool,
    case: Case,
    high: bool,
    exec_check: bool,
) -> Vec<u32> {
    let width = if wave64 { 64 } else { 32 };
    input
        .iter()
        .enumerate()
        .map(|(index, _)| {
            if exec_check {
                return if case.exec & (1u64 << (index % width)) != 0 {
                    9
                } else {
                    0xa5a55a5a
                };
            }
            let base = index / width * width;
            let start = if high { 32 } else { 0 };
            let mut mask = 0;
            for lane in start..start + 32 {
                if base + lane < input.len() && case.exec & (1u64 << lane) != 0 {
                    let a = input[base + lane];
                    let b = if case.alias { a } else { case.rhs };
                    if predicate(op, a, b) {
                        mask |= 1u32 << (lane - start);
                    }
                }
            }
            mask
        })
        .collect()
}
#[test]
fn independent_oracle_literal_boundaries() {
    assert!(predicate(137, 0x12348000, 0xabcd7fff));
    assert!(!predicate(169, 0x12348000, 0xabcd7fff));
    assert!(predicate(138, 0x12340001, 0xabcd0001));
    assert!(predicate(2, 0, 0x80000000));
    assert!(predicate(1, 0x80000001, 0));
    assert!(predicate(4, 1, 0));
    for op in 1..=6 {
        for nan in [0x7fc12345, 0xffc12345, 0x7f800001, 0xff800001] {
            assert!(!predicate(op, nan, 0));
            assert!(!predicate(op, 0, nan));
        }
    }
    let c = Case {
        rhs: 0,
        exec: 0x80000001_00000001,
        alias: false,
        repeat: false,
        len: 65,
    };
    let input = vec![1; 65];
    assert_eq!(expected(199, &input, false, c, false, false)[64], 1);
    assert_eq!(expected(199, &input, true, c, true, false)[0], 0x80000001);
}
// Export the low VCC mask to low-half lanes and high VCC to high-half lanes.
// Values are checked separately, avoiding a lossy XOR/hash of the two halves.
fn both_halves(mut code: Vec<u8>, wave64: bool) -> Vec<u8> {
    if wave64 {
        code.truncate(code.len() - 16);
        for word in [
            0x7e08026bu32,
            0xbefe0380,
            0x7e060304,
            0xbefe03c1,
            0xe0702000,
            0x80010300,
            0xbbfd0000,
            0xbf810000,
        ] {
            code.extend(word.to_le_bytes());
        }
    }
    code
}
fn projected_expected(op: u32, input: &[u32], wave64: bool, case: Case) -> Vec<u32> {
    let low = expected(op, input, wave64, case, false, false);
    let high = if wave64 {
        expected(op, input, true, case, true, false)
    } else {
        vec![0; input.len()]
    };
    low.into_iter()
        .enumerate()
        .map(|(i, value)| {
            if wave64 && i % 64 >= 32 {
                high[i]
            } else {
                value
            }
        })
        .collect()
}
#[test]
#[ignore = "native Metal: lead owns the single coordinated GPU workload"]
fn native_fifty_forms_masks_exec_aliases_and_repeated_comparisons() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    assert_eq!(forms().len(), 50);
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            let case = Case {
                rhs: if (137..=174).contains(&op) {
                    0xffff8000
                } else {
                    0
                },
                exec: u64::MAX,
                alias: false,
                repeat: true,
                len: 65,
            };
            let code = both_halves(program(wide, op, wave64, case, false, false), wave64);
            let shader = compile_with_wave_config(Gfx1030, &code, config(wave64)).unwrap();
            let lengths: &[usize] = if wave64 {
                &[64, 128]
            } else {
                &[1, 31, 32, 33, 63, 65]
            };
            for &len in lengths {
                // Reuse the same compiled source/pipeline for changed runtime data.
                for rotation in [0, 11] {
                    let input: Vec<_> = (0..len)
                        .map(|i| INPUTS[(i + rotation) % INPUTS.len()])
                        .collect();
                    assert_eq!(
                        gpu.run_compiled_words(&shader, &input).unwrap(),
                        projected_expected(op, &input, wave64, case),
                        "wide={wide} op={op} wave64={wave64} len={len} rotation={rotation}"
                    );
                }
            }
        }
    }
}
#[test]
#[ignore = "native Metal: lead owns the single coordinated GPU workload"]
fn native_sparse_zero_exec_and_aliases() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    // Admission is checked for every form on CPU; these representatives exercise
    // the shared native mask writer for each newly admitted numeric domain.
    for (wide, op) in [
        (false, 137),
        (true, 169),
        (true, 129),
        (false, 199),
        (false, 1),
        (false, 5),
    ] {
        for wave64 in [false, true] {
            for case in [CASES[1], CASES[2], CASES[5]] {
                let len = if wave64 { 128 } else { case.len };
                let input: Vec<_> = (0..len).map(|i| INPUTS[i % INPUTS.len()]).collect();
                for exec_check in [false, true] {
                    let code = program(wide, op, wave64, case, false, exec_check);
                    let code = if exec_check {
                        code
                    } else {
                        both_halves(code, wave64)
                    };
                    let shader = compile_with_wave_config(Gfx1030, &code, config(wave64)).unwrap();
                    let want = if exec_check {
                        expected(op, &input, wave64, case, false, true)
                    } else {
                        projected_expected(op, &input, wave64, case)
                    };
                    assert_eq!(
                        gpu.run_compiled_words(&shader, &input).unwrap(),
                        want,
                        "wide={wide} op={op} wave64={wave64} case={case:?} exec_check={exec_check}"
                    );
                }
            }
        }
    }
}

#[test]
fn all_native_programs_compile_without_gpu_execution() {
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            for case in CASES {
                for (high, exec_check) in [(false, false), (wave64, false), (false, true)] {
                    compile_with_wave_config(
                        Gfx1030,
                        &program(wide, op, wave64, case, high, exec_check),
                        config(wave64),
                    )
                    .unwrap_or_else(|e| {
                        panic!("wide={wide} op={op} wave64={wave64} case={case:?}: {e}")
                    });
                }
            }
        }
    }
}
fn cross_product_program(op: u32, wave64: bool) -> Vec<u8> {
    let case = Case {
        rhs: 0,
        exec: u64::MAX,
        alias: false,
        repeat: true,
        len: 65,
    };
    let mut code = both_halves(program(false, op, wave64, case, false, false), wave64);
    // READFIRSTLANE captures raw input bits at the start of this guest wave;
    // move s8 to v2 before any comparison or overwrite.
    code[12..20].copy_from_slice(
        &[0x7e100501u32, 0x7e040208]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    code
}
#[test]
fn cross_product_programs_compile_without_gpu_execution() {
    for op in 1..=6 {
        for wave64 in [false, true] {
            let shader = compile_with_wave_config(
                Gfx1030,
                &cross_product_program(op, wave64),
                config(wave64),
            )
            .unwrap();
            assert!(
                shader.msl.len() < 128 * 1024,
                "comparison source exceeded 128 KiB: {}",
                shader.msl.len()
            );
            assert!(
                shader.msl.matches("for (uint lane").count() <= 8,
                "comparison replay duplicated excessively"
            );
        }
    }
}
#[test]
#[ignore = "native Metal: lead owns the single coordinated GPU workload"]
fn native_float_cross_product_preserves_raw_bits() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for op in 1..=6 {
        for wave64 in [false, true] {
            let width = if wave64 { 64 } else { 32 };
            let shader = compile_with_wave_config(
                Gfx1030,
                &cross_product_program(op, wave64),
                config(wave64),
            )
            .unwrap();
            for rotation in [0, 7] {
                let mut input = Vec::new();
                let mut want = Vec::new();
                for rhs in INPUTS {
                    let mut wave: Vec<_> = (0..width)
                        .map(|i| INPUTS[(i + rotation) % INPUTS.len()])
                        .collect();
                    wave[0] = rhs; // Remaining 31/63 lanes still contain all 24 LHS values.
                    let case = Case {
                        rhs,
                        exec: u64::MAX,
                        alias: false,
                        repeat: true,
                        len: width,
                    };
                    want.extend(projected_expected(op, &wave, wave64, case));
                    input.extend(wave);
                }
                assert_eq!(
                    gpu.run_compiled_words(&shader, &input).unwrap(),
                    want,
                    "op={op} wave64={wave64} rotation={rotation}"
                );
            }
        }
    }
}
// Mode 0: retained old VCC read after source and VCC overwrite.
// Mode 1: comparison replay consuming the retained VCC value.
// Mode 2/3: VCCZ/VCCNZ branches consuming the first comparison.
fn snapshot_program(wide: bool, op: u32, mode: u32) -> Vec<u8> {
    let mut words = vec![0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e040280, 0x7e060287];
    words.extend(cmp(wide, op, 1, 2));
    if mode >= 2 {
        words.extend([if mode == 2 { 0xbf860001 } else { 0xbf870001 }, 0x7e060289]);
    } else {
        words.extend([0x7e06026a, 0x7e020289]); // snapshot VCC, then overwrite v1
        if mode == 0 {
            words.extend(cmp(false, 192, 1, 2));
        }
        // false clears VCC
        else {
            words.extend(cmp(false, 194, 3, 2)); // compare captured mask == zero
            words.push(0x7e06026a);
        }
    }
    words.extend([0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000]);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
#[test]
fn snapshot_and_branch_programs_compile_without_gpu_execution() {
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            for mode in 0..4 {
                compile_with_wave_config(
                    Gfx1030,
                    &snapshot_program(wide, op, mode),
                    config(wave64),
                )
                .unwrap();
            }
        }
    }
}
#[test]
#[ignore = "native Metal: lead owns the single coordinated GPU workload"]
fn native_vcc_snapshots_followup_comparisons_and_branches() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for (wide, op) in [(false, 137), (true, 169), (false, 1), (true, 135)] {
        for wave64 in [false, true] {
            let len = if wave64 { 128 } else { 65 };
            let input: Vec<_> = (0..len).map(|i| INPUTS[i % INPUTS.len()]).collect();
            let case = Case {
                rhs: 0,
                exec: u64::MAX,
                alias: false,
                repeat: false,
                len,
            };
            let low = expected(op, &input, wave64, case, false, false);
            let high = if wave64 {
                expected(op, &input, true, case, true, false)
            } else {
                vec![0; len]
            };
            for mode in 0..4 {
                let want: Vec<_> = (0..len)
                    .map(|i| match mode {
                        0 => low[i],
                        1 => {
                            if low[i] == 0 {
                                let width = if wave64 { 64 } else { 32 };
                                let count = (len - i / width * width).min(32);
                                if count == 32 {
                                    u32::MAX
                                } else {
                                    (1u32 << count) - 1
                                }
                            } else {
                                0
                            }
                        }
                        2 => {
                            if low[i] | high[i] == 0 {
                                7
                            } else {
                                9
                            }
                        }
                        3 => {
                            if low[i] | high[i] != 0 {
                                7
                            } else {
                                9
                            }
                        }
                        _ => unreachable!(),
                    })
                    .collect();
                let shader = compile_with_wave_config(
                    Gfx1030,
                    &snapshot_program(wide, op, mode),
                    config(wave64),
                )
                .unwrap();
                assert_eq!(
                    gpu.run_compiled_words(&shader, &input).unwrap(),
                    want,
                    "wide={wide} op={op} wave64={wave64} mode={mode}"
                );
            }
        }
    }
}
