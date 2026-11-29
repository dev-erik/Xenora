// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-owned RDNA2 raw encodings and oracle. No production decoder/ISA helpers.
//! LLVM gfx1030 confirms CMPX e64 VDST=126, unused SRC2=128.
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, decode, execute_with_wave_config};

pub const SENTINEL: u32 = 0xa5a55a5a;
pub const VCC: u64 = 0x84210842_92492492;
pub const SPECIAL: [u32; 24] = [
    0, 0x80000000, 1, 0x80000001, 0x007fffff, 0x807fffff, 0x00800000, 0x80800000, 0x3f800000,
    0xbf800000, 0x7f7fffff, 0xff7fffff, 0x7f800000, 0xff800000, 0x7fc12345, 0xffc12345, 0x7f800001,
    0xff800001, 0x7fffffff, 0xffffffff, 0x3f7fffff, 0x3f800001, 2, 0x80000002,
];
pub fn forms() -> Vec<(u32, bool)> {
    (16..=31)
        .chain(144..=152)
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
                | if matches!(op, 16..=31 | 144..=152) {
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
pub fn predicate(op: u32, a: u32, b: u32) -> bool {
    if op == 152 {
        use std::num::FpCategory::*;
        let f = f32::from_bits(a);
        let class = match (f.classify(), f.is_sign_negative()) {
            (Nan, _) => usize::from(a & 0x00400000 != 0),
            (Infinite, true) => 2,
            (Normal, true) => 3,
            (Subnormal, true) => 4,
            (Zero, true) => 5,
            (Zero, false) => 6,
            (Subnormal, false) => 7,
            (Normal, false) => 8,
            (Infinite, false) => 9,
        };
        return b & (1 << class) != 0;
    }
    if op >= 144 {
        let (a, b) = (i64::from(a as i32), i64::from(b as i32));
        return [false, a < b, a == b, a <= b, a > b, a != b, a >= b, true][(op - 144) as usize];
    }
    let (a, b) = (f32::from_bits(a), f32::from_bits(b));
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
    ][(op - 16) as usize]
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
            // Intersect with signed x>=0; a second CMPX must never reactivate lanes.
            w.extend(cmp(150, !c.wide, 257, 260));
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
        Observe::VccLow | Observe::Normal => w.push(0x7e06026a),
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
                    Observe::Normal => mask as u32,
                    Observe::Chain if active && (a as i32) >= 0 => 9,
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
        .map(|i| SPECIAL[(i * 7 + i / 32) % SPECIAL.len()])
        .collect()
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
fn fifty_forms_strict_encoding_and_lengths() {
    use xenora_ref::{CompareSource, Op};
    assert_eq!(forms().len(), 50);
    assert_eq!(
        bytes(&cmp(18, true, 257, 258)),
        [126, 0, 18, 212, 1, 5, 2, 2]
    );
    for (op, wide) in forms() {
        let valid = cmp(op, wide, 511, 511);
        let decoded = decode(&bytes(&valid)).unwrap();
        assert!(matches!(
            decoded[0].op,
            Op::CompareExec(_, CompareSource::Vector(255), 255)
        ));
        assert_eq!(decoded[0].byte_len, if wide { 8 } else { 4 });
        for n in 1..decoded[0].byte_len {
            assert!(decode(&bytes(&valid)[..n]).is_err());
        }
        for a in 0..256 {
            assert!(decode(&bytes(&cmp(op, wide, a, 257))).is_err());
        }
        if wide {
            for b in 0..256 {
                assert!(decode(&bytes(&cmp(op, true, 257, b))).is_err());
            }
            for bit in 0..16 {
                let mut bad = valid.clone();
                bad[0] ^= 1 << bit;
                assert!(decode(&bytes(&bad)).is_err(), "op={op} header bit={bit}");
            }
            for bit in 18..32 {
                let mut bad = valid.clone();
                bad[1] ^= 1 << bit;
                assert!(decode(&bytes(&bad)).is_err(), "op={op} source bit={bit}");
            }
        }
    }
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
                            rhs: if op == 152 { 0x285 } else { 0 },
                            observe,
                            scc,
                        };
                        let data = input(if wave64 { 128 } else { 77 });
                        assert_eq!(run(c, &data), expected(c, &data), "{c:?}");
                    }
                }
            }
        }
    }
}
#[test]
fn float_cross_product_and_all_class_bits() {
    for (op, wide) in forms().into_iter().filter(|(op, _)| *op < 32 || *op == 152) {
        let rhs: Vec<_> = if op == 152 {
            (0..32).map(|i| 1 << i).chain([0, 1023, u32::MAX]).collect()
        } else {
            SPECIAL.to_vec()
        };
        for rhs in rhs {
            let c = Case {
                op,
                wide,
                wave64: true,
                exec: u64::MAX,
                rhs,
                observe: Observe::ExecLow,
                scc: true,
            };
            let data = input(64);
            assert_eq!(run(c, &data), expected(c, &data), "{c:?}");
        }
    }
}
#[test]
fn oracle_known_truth_table_and_class_partition() {
    let truth = [
        0, 8, 3, 11, 4, 12, 7, 15, 240, 248, 243, 251, 244, 252, 247, 255,
    ];
    let data = [
        0, 0x80000000, 1, 0x80000001, 0x7fc00001, 0x7f800001, 0xffc00001, 0xff800001,
    ];
    for (p, want) in truth.into_iter().enumerate() {
        let got = data.iter().enumerate().fold(0, |m, (i, a)| {
            m | u32::from(predicate(16 + p as u32, *a, 0)) << i
        });
        assert_eq!(got, want);
    }
    let classes = [
        0x7f800001, 0xffc00001, 0xff800000, 0xbf800000, 0x80000001, 0x80000000, 0, 1, 0x3f800000,
        0x7f800000,
    ];
    for (class, a) in classes.into_iter().enumerate() {
        for bit in 0..32 {
            assert_eq!(predicate(152, a, 1 << bit), bit == class);
        }
    }
}

pub fn rejected_programs() -> Vec<(&'static str, bool, Vec<u8>)> {
    let mut cases = Vec::new();
    for wave64 in [false, true] {
        // Always-false and always-true are still runtime EXEC provenance.
        for op in [16, 31] {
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
            op: 31,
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
        op: 16,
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
