// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{
    Architecture::Gfx1030, OrderedCountConfig, OrderedCountStatus, compile, compile_graphics,
    compile_ordered_count,
};
const LGKM: u32 = 0xbd7d0000;
const EXP: u32 = 0xbcfd0000;
const END: u32 = 0xbf810000;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn good() -> Vec<u32> {
    vec![0xd8fe0300, 0x08000002, LGKM, EXP, END]
}
fn shader(
    w: &[u32],
) -> Result<xenora_shader::CompiledOrderedCount, xenora_shader::OrderedCountError> {
    let b = bytes(w);
    compile_ordered_count(
        Gfx1030,
        [&b, &b, &b],
        OrderedCountConfig { step_budget: 100 },
    )
}
#[test]
fn independent_register_hazards_and_wait_domains() {
    for waits in [[LGKM, EXP], [EXP, LGKM], [0xbf8cc07f, EXP]] {
        shader(&[
            0xd8fe0300, 0x08000002, 0x7e1402ff, 77, waits[0], waits[1], END,
        ])
        .unwrap();
    }
    // Clear destination only: copying it is legal, overwriting source remains forbidden.
    shader(&[0xd8fe0300, 0x08000002, LGKM, 0x7e140308, EXP, END]).unwrap();
    // Clear source only: source overwrite legal, destination remains unreadable.
    shader(&[0xd8fe0300, 0x08000002, EXP, 0x7e040280, LGKM, END]).unwrap();
    shader(&[0xd8fe0300, 0x02000002, EXP, LGKM, 0x7e040280, END]).unwrap();
    for bad in [
        vec![0xd8fe0300, 0x08000002, 0x7e140308, LGKM, EXP, END],
        vec![0xd8fe0300, 0x08000002, 0x7e040280, LGKM, EXP, END],
        vec![0xd8fe0300, 0x08000002, LGKM, 0x7e040280, EXP, END],
        vec![0xd8fe0300, 0x08000002, EXP, 0x7e140308, LGKM, END],
        vec![0xd8fe0300, 0x02000002, LGKM, 0x7e040280, EXP, END],
        vec![0xd8fe0300, 0x02000002, EXP, 0x7e040280, LGKM, END],
    ] {
        assert!(shader(&bad).is_err(), "{bad:x?}");
    }
    for wait in [LGKM, EXP, 0xbf8c3f70, 0xbc7d0000, 0xbbfd0000] {
        assert!(shader(&[0xd8fe0300, 0x08000002, wait, END]).is_err());
    }
}
#[test]
fn source_proof_controls_lengths_and_routing() {
    for value in [0, 2, 32, u32::MAX] {
        assert!(shader(&[0x7e0402ff, value, 0xd8fe0300, 0x08000002, LGKM, EXP, END]).is_err());
    }
    shader(&[0x7ffe0302, 0xd8fe0300, 0xff0000ff, LGKM, EXP, END]).unwrap();
    for offset in [
        0, 0x100, 0x200, 0x301, 0x304, 0x700, 0x1300, 0x4300, 0xc300, 0xffff,
    ] {
        assert!(shader(&[0xd8fe0000 | offset, 0x08000002, LGKM, EXP, END]).is_err());
    }
    for bad in [
        vec![END],
        vec![0xd8fe0300, 0x08000003, LGKM, EXP, END],
        vec![0xd8fe0300, 0x01000002, LGKM, EXP, END],
        vec![0xbf820000, END],
    ] {
        assert!(shader(&bad).is_err());
    }
    let mut extra = good();
    extra.extend(good());
    assert!(shader(&extra).is_err());
    let mut twice = good();
    twice.pop();
    twice.extend(good());
    assert!(shader(&twice).is_err());
    let mut missing = good();
    missing.pop();
    assert!(shader(&missing).is_err());
    let mut huge = vec![0x7e060281; 257];
    huge.extend(good());
    assert!(shader(&huge).is_err());
    let b = bytes(&good());
    for budget in [0, 4097] {
        assert!(
            compile_ordered_count(
                Gfx1030,
                [&b, &b, &b],
                OrderedCountConfig {
                    step_budget: budget
                }
            )
            .is_err()
        );
    }
    assert!(compile(Gfx1030, &b).is_err());
    let vs = include_bytes!("../../../fixtures/rdna2/x9-varying-vs.bin");
    assert!(compile_graphics(Gfx1030, vs, &b).is_err());
    let mut hidden = bytes(&[END]);
    hidden.extend(b);
    assert!(compile(Gfx1030, &hidden).is_err());
    assert!(compile_graphics(Gfx1030, vs, &hidden).is_err());
}
#[test]
fn immutable_input_and_report_validation() {
    let s = shader(&good()).unwrap();
    assert_eq!(s.stream_lengths(), [4; 3]);
    assert_eq!(s.step_budget(), 100);
    for c in [0, 7, u32::MAX - 3] {
        let p = s.pack_input(c).unwrap();
        assert_eq!(p.len(), 32);
        assert_eq!(p[0], c);
        assert!(p[1..].iter().all(|v| *v == 0));
    }
    for c in [u32::MAX - 2, u32::MAX - 1, u32::MAX] {
        assert!(s.pack_input(c).is_err());
    }
    // Hand-specified shape-valid success, no host execution or answer validation.
    let mut w = [0; 32];
    w[..3].copy_from_slice(&[7, 8, 9]);
    w[3] = 10;
    w[5] = 12;
    w[6] = 3;
    w[7] = 7;
    w[8] = 7;
    w[10] = 57;
    w[11] = 3;
    w[12..15].fill(4);
    w[17] = 7;
    assert_eq!(
        s.read_report(&w).unwrap().status,
        OrderedCountStatus::Complete
    );
    assert_eq!(s.read_report(&w).unwrap().words(), w);
    for (i, v) in [
        (4, 9),
        (5, 101),
        (6, 4),
        (7, 8),
        (8, 3),
        (9, 1),
        (10, 21),
        (10, 57 | 64),
        (11, 2),
        (12, 5),
        (12, 3),
        (15, 1),
        (16, 1),
        (17, 3),
        (18, 3),
        (19, 1),
        (31, 1),
    ] {
        let mut bad = w;
        bad[i] = v;
        assert!(s.read_report(&bad).is_err(), "word{i}");
    }
    for n in [0, 31, 33] {
        assert!(s.read_report(&vec![0; n]).is_err());
    }
    let mut partial = [0; 32];
    partial[4] = 2;
    partial[5] = 100;
    partial[0] = 1;
    assert!(s.read_report(&partial).is_err());
}

#[test]
fn rejects_fabricated_step_accounting_and_terminal_status() {
    let s = shader(&good()).unwrap();
    let mut complete = [0; 32];
    complete[..3].copy_from_slice(&[7, 8, 9]);
    complete[3] = 10;
    complete[5] = 12;
    complete[6] = 3;
    complete[7] = 7;
    complete[8] = 7;
    complete[10] = 57;
    complete[11] = 3;
    complete[12..15].fill(4);
    complete[17] = 7;
    for steps in [0, 11, 13, 100] {
        let mut w = complete;
        w[5] = steps;
        assert!(s.read_report(&w).is_err());
    }
    for status in [1, 2, 3] {
        let mut w = complete;
        w[4] = status;
        w[5] = if status == 3 { 13 } else { 12 };
        assert!(s.read_report(&w).is_err());
    }
    // Structurally valid partial shapes isolate the accounting rule, not guest execution.
    let mut partial = [0; 32];
    partial[4] = 1;
    assert!(s.read_report(&partial).is_ok());
    partial[5] = 1;
    assert!(s.read_report(&partial).is_err());
    partial[4] = 3;
    assert!(s.read_report(&partial).is_ok());
    for steps in [0, 2] {
        partial[5] = steps;
        assert!(s.read_report(&partial).is_err());
    }
    let b = bytes(&good());
    let short = compile_ordered_count(Gfx1030, [&b, &b, &b], OrderedCountConfig { step_budget: 1 })
        .unwrap();
    let mut budget = [0; 32];
    budget[4] = 2;
    budget[5] = 1;
    assert!(short.read_report(&budget).is_err());
}
