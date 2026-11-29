// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-owned RDNA2 raw encodings and oracle. No production decoder/ISA helpers.
//! CMPX e64 VDST=126, unused SRC2=128. Adapted local comparison_exec scaffolding.
//! FP16 expectations use exact host f64 arithmetic, never production predicates.
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute_with_wave_config};

pub const SENTINEL: u32 = 0xa5a55a5a;
pub const VCC: u64 = 0x84210842_92492492;
pub const SPECIAL: [u32; 24] = [
    0, 0x8000, 1, 0x8001, 0x03ff, 0x83ff, 0x0400, 0x8400, 0x3c00, 0xbc00, 0x7bff, 0xfbff, 0x7c00,
    0xfc00, 0x7e01, 0xfe01, 0x7c01, 0xfc01, 0x7fff, 0xffff, 0x3bff, 0x3c01, 2, 0x8002,
];
pub const UNSIGNED: [u32; 12] = [
    0, 1, 2, 0xffff, 0x10000, 0x7ffffffe, 0x7fffffff, 0x80000000, 0x80000001, 0xfffffffe,
    0xffffffff, 0x12345678,
];
pub fn forms() -> Vec<(u32, bool)> {
    [159]
        .into_iter()
        .chain(208..=223)
        .chain(248..=255)
        .flat_map(|op| [(op, false), (op, true)])
        .collect()
}
pub fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
pub fn cmp(op: u32, wide: bool, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            0xd4000000
                | op << 16
                | if matches!(op, 159 | 208..=223 | 248..=255) {
                    126
                } else {
                    106
                },
            a | b << 9 | 128 << 18,
        ]
    } else {
        vec![0x7c000000 | op << 17 | (b - 256) << 9 | a]
    }
}
// Every finite binary16 value is represented exactly in f64, including subnormals.
fn half(a: u32) -> f64 {
    let bits = a as u16;
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (bits >> 10) & 31;
    let fraction = bits & 1023;
    sign * match exponent {
        0 => f64::from(fraction) * 2.0f64.powi(-24),
        31 if fraction == 0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1.0 + f64::from(fraction) / 1024.0) * 2.0f64.powi(i32::from(exponent) - 15),
    }
}
pub fn predicate(op: u32, a: u32, b: u32) -> bool {
    if op == 159 {
        let bits = a as u16;
        let exponent = (bits >> 10) & 31;
        let fraction = bits & 1023;
        let negative = bits & 0x8000 != 0;
        let class = match (exponent, fraction, negative) {
            (31, 1.., _) => usize::from(bits & 512 != 0),
            (31, 0, true) => 2,
            (31, 0, false) => 9,
            (0, 0, true) => 5,
            (0, 0, false) => 6,
            (0, _, true) => 4,
            (0, _, false) => 7,
            (_, _, true) => 3,
            (_, _, false) => 8,
        };
        return b & (1 << class) != 0;
    }
    if (208..=215).contains(&op) {
        let (a, b) = (u64::from(a), u64::from(b));
        return [false, a < b, a == b, a <= b, a > b, a != b, a >= b, true][(op - 208) as usize];
    }
    let index = if op < 224 { op - 216 } else { op - 240 } as usize;
    let (a, b) = (half(a), half(b));
    let ordered = !a.is_nan() && !b.is_nan();
    [
        false,
        a < b,
        a == b,
        a <= b,
        a > b,
        ordered && a != b,
        a >= b,
        ordered,
        !ordered,
        !ordered || a < b,
        !ordered || a == b,
        !ordered || a <= b,
        !ordered || a > b,
        a != b,
        !ordered || a >= b,
        true,
    ][index]
}
pub fn rhs_values(op: u32) -> Vec<u32> {
    if op == 159 {
        (0..32)
            .map(|i| 1 << i)
            .chain([0, 1023, u32::MAX, 0xfffffc00])
            .collect()
    } else if (208..=215).contains(&op) {
        UNSIGNED.to_vec()
    } else {
        SPECIAL.iter().flat_map(|&x| [x, x | 0xa5a50000]).collect()
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Observe {
    Move,
    Xor,
    ExecLow,
    ExecHigh,
    VccLow,
    VccHigh,
    Scc,
    Chain,
    Normal,
}
pub const OBSERVATIONS: [Observe; 9] = [
    Observe::Move,
    Observe::Xor,
    Observe::ExecLow,
    Observe::ExecHigh,
    Observe::VccLow,
    Observe::VccHigh,
    Observe::Scc,
    Observe::Chain,
    Observe::Normal,
];
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub op: u32,
    pub wide: bool,
    pub wave64: bool,
    pub exec: u64,
    pub rhs: u32,
    pub observe: Observe,
    pub scc: bool,
}
pub fn program(c: Case) -> Vec<u8> {
    let mut w = vec![
        0xe0302000,
        0x80000100,
        0xbf8c3f70,
        0x7e0402ff,
        c.rhs,
        0x7e0602ff,
        SENTINEL,
        0x7e080280,
        0xbeea03ff,
        VCC as u32,
        0xbeeb03ff,
        (VCC >> 32) as u32,
        if c.scc { 0xbf068080 } else { 0xbf068180 },
        0xbefe03ff,
        c.exec as u32,
    ];
    if c.wave64 {
        w.extend([0xbeff03ff, (c.exec >> 32) as u32]);
    }
    w.extend(cmp(c.op, c.wide, 257, 258));
    match c.observe {
        Observe::Move => w.push(0x7e060289),
        Observe::Xor => w.push(0x3a060501),
        Observe::ExecLow => w.push(0x7e06027e),
        Observe::ExecHigh => w.push(0x7e06027f),
        Observe::Chain => {
            // Intersect with unsigned x>0; a second CMPX must never reactivate lanes.
            w.extend(cmp(212, !c.wide, 257, 260));
            w.push(0x7e060289);
        }
        Observe::Normal => {
            // Normal TRUE observes every surviving present lane, including when
            // CMPX cleared EXEC completely, and must not restore EXEC.
            w.extend(cmp(199, !c.wide, 257, 257));
            w.push(0x7e060289);
        }
        _ => {}
    }
    w.push(0xbefe03c1);
    if c.wave64 {
        w.push(0xbeff03c1);
    }
    match c.observe {
        Observe::VccLow => w.push(0x7e06026a),
        // Retain the masked move and fold in VCC after restoring EXEC.
        Observe::Normal => w.push(0x3a06066a),
        Observe::VccHigh => w.push(0x7e06026b),
        Observe::Scc => w.extend([0x85088081, 0x7e060208]),
        _ => {}
    }
    w.extend([0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000]);
    bytes(&w)
}
pub fn expected(c: Case, input: &[u32]) -> Vec<u32> {
    let width = if c.wave64 { 64 } else { 32 };
    input
        .chunks(width)
        .flat_map(|wave| {
            let mut mask = 0u64;
            for (lane, &a) in wave.iter().enumerate() {
                if c.exec & (1 << lane) != 0 && predicate(c.op, a, c.rhs) {
                    mask |= 1 << lane;
                }
            }
            wave.iter().enumerate().map(move |(lane, &a)| {
                let active = mask & (1 << lane) != 0;
                match c.observe {
                    Observe::VccLow => VCC as u32,
                    Observe::VccHigh => (VCC >> 32) as u32,
                    Observe::Scc => u32::from(c.scc),
                    Observe::Normal => (if active { 9 } else { SENTINEL }) ^ mask as u32,
                    Observe::Chain if active && a > 0 => 9,
                    Observe::Chain => SENTINEL,
                    _ if !active => SENTINEL,
                    Observe::Move => 9,
                    Observe::Xor => a ^ c.rhs,
                    Observe::ExecLow => mask as u32,
                    Observe::ExecHigh => (mask >> 32) as u32,
                }
            })
        })
        .collect()
}
pub fn input(n: usize) -> Vec<u32> {
    (0..n)
        .map(|i| {
            // Duplicate +zero outside lane 0: runtime RHS capture replaces lane 0.
            if i % 32 == 24 {
                0x5a5a0000
            } else if i % 32 < 24 {
                SPECIAL[i % 32] | [0, 0xffff0000, 0xa5a50000, 0x7c000000][i % 4]
            } else {
                UNSIGNED[(i + i / 32) % UNSIGNED.len()]
            }
        })
        .collect()
}
pub fn operand_input(op: u32, n: usize) -> Vec<u32> {
    if (208..=215).contains(&op) {
        (0..n).map(|i| UNSIGNED[i % UNSIGNED.len()]).collect()
    } else {
        input(n)
    }
}
pub fn run(c: Case, input: &[u32]) -> Vec<u32> {
    execute_with_wave_config(
        &program(c),
        input,
        WaveConfig {
            size: if c.wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if c.wave64 {
                WaveLaunch::FullWavesRequired
            } else {
                WaveLaunch::PartialAllowed
            },
        },
    )
    .unwrap_or_else(|e| panic!("{c:?}: {e}"))
}
#[test]
fn all_fifty_masks_flags_sentinels_chains_full_and_partial_waves() {
    for (op, wide) in forms() {
        for wave64 in [false, true] {
            for exec in [u64::MAX, 0x80000001_55555555, 0] {
                for observe in OBSERVATIONS {
                    if !wave64 && matches!(observe, Observe::ExecHigh) {
                        continue;
                    }
                    for scc in [false, true] {
                        let c = Case {
                            op,
                            wide,
                            wave64,
                            exec,
                            rhs: if op == 159 { 0x285 } else { 0 },
                            observe,
                            scc,
                        };
                        let data = operand_input(op, if wave64 { 128 } else { 77 });
                        assert_eq!(run(c, &data), expected(c, &data), "{c:?}");
                    }
                }
            }
        }
    }
}
#[test]
fn boundary_cross_product_and_all_class_bits() {
    assert_eq!(forms().len(), 50);
    for (op, wide) in forms() {
        for rhs in rhs_values(op) {
            let c = Case {
                op,
                wide,
                wave64: true,
                exec: u64::MAX,
                rhs,
                observe: Observe::Move,
                scc: true,
            };
            let data: Vec<_> = if (208..=215).contains(&op) {
                (0..64).map(|i| UNSIGNED[i % UNSIGNED.len()]).collect()
            } else {
                input(128)
            };
            assert_eq!(run(c, &data), expected(c, &data), "{c:?}");
        }
    }
}
#[test]
fn oracle_known_truth_table_and_class_partition() {
    let truth = [
        0, 8, 3, 11, 4, 12, 7, 15, 240, 248, 243, 251, 244, 252, 247, 255,
    ];
    let data = [0, 0x8000, 1, 0x8001, 0x7e01, 0x7c01, 0xfe01, 0xfc01];
    for (p, want) in truth.into_iter().enumerate() {
        let op = if p < 8 { 216 + p } else { 240 + p } as u32;
        let got = data
            .iter()
            .enumerate()
            .fold(0, |m, (i, a)| m | u32::from(predicate(op, *a, 0)) << i);
        assert_eq!(got, want);
    }
    let classes = [
        0x7c01, 0xfe01, 0xfc00, 0xbc00, 0x8001, 0x8000, 0, 1, 0x3c00, 0x7c00,
    ];
    for (class, a) in classes.into_iter().enumerate() {
        for bit in 0..32 {
            assert_eq!(predicate(159, a | 0xffff0000, 1 << bit), bit == class);
        }
    }
    assert_eq!(half(1), 2.0f64.powi(-24));
    assert_eq!(half(0x7bff), 65504.0);
    assert_eq!(half(0x8400), -2.0f64.powi(-14));
}
#[test]
fn exhaustive_halfwords_aggregate_waves() {
    // 4096-word runner limit: sixteen calls cover all 65536 patterns per RHS/form.
    for (op, wide) in forms()
        .into_iter()
        .filter(|(op, _)| !(208..=215).contains(op))
    {
        let rhs: Vec<_> = if op == 159 {
            (0..10).map(|i| 1 << i).chain([0xfffffc00]).collect()
        } else {
            vec![0, 0x8001, 0x3c00, 0x7c00, 0x7c01, 0x7e01]
        };
        for rhs in rhs {
            let c = Case {
                op,
                wide,
                wave64: true,
                exec: u64::MAX,
                rhs,
                observe: Observe::Move,
                scc: false,
            };
            for base in (0..65536u32).step_by(4096) {
                let data: Vec<_> = (base..base + 4096).map(|x| x | 0xa5a50000).collect();
                assert_eq!(run(c, &data), expected(c, &data), "{c:?} base={base}");
            }
        }
    }
}

pub fn rejected_programs() -> Vec<(&'static str, bool, Vec<u8>)> {
    let mut cases = Vec::new();
    for wave64 in [false, true] {
        // Always-false and always-true are still runtime EXEC provenance.
        for op in [216, 255] {
            let c = Case {
                op,
                wide: true,
                wave64,
                exec: u64::MAX,
                rhs: 0,
                observe: Observe::Move,
                scc: true,
            };
            let code = program(c);
            let restore = code
                .as_chunks::<4>()
                .0
                .iter()
                .position(|w| *w == 0xbefe03c1u32.to_le_bytes())
                .unwrap()
                * 4;
            for (name, words) in [
                ("scalar EXEC copy", vec![0xbe88037e]),
                ("scalar compare", vec![0xbf068080]),
                ("EXEC branch", vec![0xbf880000]),
                ("SCC branch", vec![0xbf840000]),
                ("VCC branch", vec![0xbf860000]),
                ("new masked destination", vec![0x7e0a0281]),
                ("uninitialized masked source", vec![0x7e060305]),
                ("runtime load", vec![0xe0302000, 0x80000100]),
                ("runtime store", vec![0xe0702000, 0x80010300]),
                ("integer multiply", vec![0x12060501]),
                ("float add", vec![0x06060501]),
            ] {
                let mut bad = code.clone();
                bad.splice(restore..restore, bytes(&words));
                cases.push((name, wave64, bad));
            }
            if wave64 {
                for half in [126u32, 127] {
                    let mut bad = code.clone();
                    bad.splice(
                        restore..restore,
                        bytes(&[0xbe8003c1 | half << 16, 0xe0702000, 0x80010300]),
                    );
                    cases.push(("one half restore is insufficient", true, bad));
                }
            } else {
                let mut bad = code.clone();
                // The initialized high half is invalidated, even for empty EXEC.
                bad.splice(restore + 4..restore + 4, bytes(&[0x7e06027f]));
                cases.push(("Wave32 high half unknown", false, bad));
            }
        }
    }
    cases
}
#[test]
fn runtime_provenance_fails_closed_even_for_zero_or_full_results() {
    for (name, wave64, code) in rejected_programs() {
        let result = execute_with_wave_config(
            &code,
            &input(64),
            WaveConfig {
                size: if wave64 {
                    WaveSize::Wave64
                } else {
                    WaveSize::Wave32
                },
                launch: WaveLaunch::FullWavesRequired,
            },
        );
        assert!(result.is_err(), "{name} wave64={wave64}");
    }
}
#[test]
fn wave32_high_half_requires_explicit_rewrite_even_after_empty_exec_cmpx() {
    for exec in [0, u64::MAX] {
        let c = Case {
            op: 255,
            wide: true,
            wave64: false,
            exec,
            rhs: 0,
            observe: Observe::Move,
            scc: true,
        };
        let code = program(c);
        let restore = code
            .as_chunks::<4>()
            .0
            .iter()
            .position(|w| *w == 0xbefe03c1u32.to_le_bytes())
            .unwrap()
            * 4;
        for rewrite in [false, true] {
            let mut code = code.clone();
            let mut words = Vec::new();
            if rewrite {
                words.extend([0xbeff03ff, 0x12345678]);
            }
            words.push(0x7e06027f);
            code.splice(restore + 4..restore + 4, bytes(&words));
            let result = xenora_ref::execute(&code, &input(13));
            if rewrite {
                assert_eq!(result.unwrap(), vec![0x12345678; 13]);
            } else {
                assert!(result.is_err());
            }
        }
    }
}

#[test]
fn static_empty_exec_remains_static_but_runtime_zero_vcc_stays_runtime() {
    let c = Case {
        op: 216,
        wide: true,
        wave64: false,
        exec: 0,
        rhs: 0,
        observe: Observe::Move,
        scc: true,
    };
    let mut code = program(c);
    let restore = code
        .as_chunks::<4>()
        .0
        .iter()
        .position(|w| *w == 0xbefe03c1u32.to_le_bytes())
        .unwrap()
        * 4;
    code.splice(restore..restore, bytes(&[0xbf068080]));
    assert_eq!(
        xenora_ref::execute(&code, &input(13)).unwrap(),
        vec![SENTINEL; 13]
    );

    let mut code = program(Case {
        exec: u64::MAX,
        observe: Observe::Normal,
        ..c
    });
    let restore = code
        .as_chunks::<4>()
        .0
        .iter()
        .position(|w| *w == 0xbefe03c1u32.to_le_bytes())
        .unwrap()
        * 4;
    code.splice(restore + 4..restore + 4, bytes(&[0xbe88036a]));
    assert!(xenora_ref::execute(&code, &input(13)).is_err());
}
