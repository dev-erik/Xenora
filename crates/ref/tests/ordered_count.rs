// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_ref::ordered_count::execute;
const LGKM: u32 = 0xbd7d0000;
const EXP: u32 = 0xbcfd0000;
const END: u32 = 0xbf810000;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn copy(dst: u32, src: u32) -> u32 {
    0x7e000300 | dst << 17 | src
}
fn immediate(dst: u32, value: u32) -> u32 {
    0x7e000200 | dst << 17 | (128 + value)
}
fn request(dst: u32, src: u32) -> [u32; 2] {
    [0xd8fe0300, dst << 24 | src]
}
fn program(delay: usize, dst: u32, src: u32, reverse: bool) -> Vec<u32> {
    let mut w = vec![copy(3, 2); delay];
    w.extend(request(dst, src));
    w.extend(if reverse {
        [EXP, LGKM, END]
    } else {
        [LGKM, EXP, END]
    });
    w
}
fn run(w: [&[u32]; 3], counter: u32, budget: u32) -> [u32; 32] {
    execute([&bytes(w[0]), &bytes(w[1]), &bytes(w[2])], counter, budget).unwrap()
}
fn complete(counter: u32, steps: u32, pcs: [u32; 3], arrival: u32, late: u32) -> [u32; 32] {
    let mut r = [0; 32];
    r[..12].copy_from_slice(&[
        counter,
        counter + 1,
        counter + 2,
        counter + 3,
        0,
        steps,
        3,
        7,
        7,
        0,
        arrival,
        3,
    ]);
    r[12..15].copy_from_slice(&pcs);
    r[17] = 7;
    r[18] = late;
    r
}
#[test]
fn full_report_launch_order_and_counter_boundaries() {
    for c in [0, 7, u32::MAX - 3] {
        for reverse in [false, true] {
            let p = program(0, 8, 2, reverse);
            assert_eq!(run([&p, &p, &p], c, 12), complete(c, 12, [4; 3], 57, 0));
        }
    }
}
#[test]
fn out_of_arrival_order_grants_remain_launch_order() {
    for c in [0, 7, u32::MAX - 3] {
        let p0 = program(8, 8, 2, false);
        let p = program(0, 8, 2, false);
        assert_eq!(
            run([&p0, &p, &p], c, 20),
            complete(c, 20, [12, 4, 4], 30, 2)
        );
        let a = program(8, 8, 2, false);
        let b = program(4, 8, 2, true);
        assert_eq!(run([&a, &b, &p], c, 24), complete(c, 24, [12, 8, 4], 27, 2));
    }
}
#[test]
fn budget_partial_report_and_complete_precedence() {
    let p = program(0, 8, 2, false);
    let mut want = [0; 32];
    want[0] = 7;
    want[3] = 8;
    want[4] = 2;
    want[5] = 1;
    want[6] = 1;
    want[7] = 1;
    want[8] = 1;
    want[10] = 1;
    want[11] = 1;
    want[12] = 1;
    want[15] = 1;
    want[16] = 1;
    assert_eq!(run([&p, &p, &p], 7, 1), want);
    want = [0; 32];
    want[..12].copy_from_slice(&[7, 8, 9, 10, 2, 3, 3, 7, 7, 0, 57, 3]);
    want[12..15].fill(1);
    want[15] = 7;
    want[16] = 7;
    assert_eq!(run([&p, &p, &p], 7, 3), want);
    assert_eq!(run([&p, &p, &p], 7, 12), complete(7, 12, [4; 3], 57, 0));
}
#[test]
fn queued_reports_keep_ungranted_results_zero() {
    let a = program(8, 8, 2, false);
    let b = program(0, 8, 2, false);
    let mut want = [0; 32];
    want[3] = 7;
    want[4] = 2;
    want[5] = 3;
    want[7] = 6;
    want[9] = 6;
    want[10] = 14;
    want[11] = 2;
    want[12..15].fill(1);
    want[15] = 6;
    want[16] = 6;
    want[18] = 2;
    assert_eq!(run([&a, &b, &b], 7, 3), want);
}
#[test]
fn aliases_both_wait_orders_and_v255() {
    for dst in [2, 8, 255] {
        for reverse in [false, true] {
            let mut p = program(0, dst, 2, reverse);
            p.pop();
            p.extend([copy(3, dst), immediate(dst, 0), END]);
            assert_eq!(run([&p, &p, &p], 7, 64), complete(7, 18, [6; 3], 57, 0));
        }
    }
    let mut p = vec![copy(255, 2)];
    p.extend(program(0, 255, 255, true));
    assert_eq!(run([&p, &p, &p], 7, 64), complete(7, 15, [5; 3], 57, 0));
}
#[test]
fn independent_moves_allowed_while_request_unresolved() {
    let a = program(8, 8, 2, false);
    let mut p = request(8, 2).to_vec();
    p.extend([copy(3, 2), immediate(4, 0), LGKM, EXP, END]);
    // Both late waves execute independent MOVs before launch0 arrives.
    let out = run([&a, &p, &p], 7, 9);
    assert_eq!(out[4], 2);
    assert_eq!(out[12..15], [3, 3, 3]);
    assert_eq!(out[9], 6);
    assert_eq!(run([&a, &p, &p], 7, 64), complete(7, 24, [12, 6, 6], 30, 2));
}
#[test]
fn one_wait_never_discharges_the_other_obligation() {
    let good = bytes(&program(0, 8, 2, false));
    for suffix in [
        vec![LGKM, immediate(2, 0), EXP, END],
        vec![EXP, copy(3, 8), LGKM, END],
        vec![EXP, immediate(8, 0), LGKM, END],
        vec![LGKM, END],
        vec![EXP, END],
        vec![0xbf8c3f70, 0xbbfd0000, END],
    ] {
        let mut p = request(8, 2).to_vec();
        p.extend(suffix);
        assert!(execute([&bytes(&p), &good, &good], 7, 64).is_err());
    }
    for wait in [LGKM, EXP] {
        let mut p = request(2, 2).to_vec();
        p.extend([
            wait,
            immediate(2, 0),
            if wait == LGKM { EXP } else { LGKM },
            END,
        ]);
        assert!(execute([&bytes(&p), &good, &good], 7, 64).is_err());
    }
}
#[test]
fn source_and_destination_lifetimes_are_separate() {
    for (first, middle, last) in [
        (EXP, immediate(2, 0), LGKM),
        (LGKM, copy(3, 8), EXP),
        (LGKM, immediate(8, 0), EXP),
    ] {
        let mut p = request(8, 2).to_vec();
        p.extend([first, middle, last, END]);
        assert_eq!(run([&p, &p, &p], 7, 64), complete(7, 15, [5; 3], 57, 0));
    }
}
#[test]
fn source_must_be_proven_one_and_request_exactly_once() {
    let good = bytes(&program(0, 8, 2, false));
    for value in [0, 2, 32] {
        let mut p = vec![immediate(2, value)];
        p.extend(program(0, 8, 2, false));
        assert!(execute([&bytes(&p), &good, &good], 0, 64).is_err());
    }
    for (dst, src) in [(0, 2), (1, 2), (8, 0), (8, 1), (8, 3), (8, 255)] {
        assert!(execute([&bytes(&program(0, dst, src, false)), &good, &good], 0, 64).is_err());
    }
    for p in [vec![END], vec![copy(3, 2), END], {
        let mut p = program(0, 8, 2, false);
        p.pop();
        p.extend(program(0, 9, 2, false));
        p
    }] {
        assert!(execute([&bytes(&p), &good, &good], 0, 64).is_err());
    }
    let mut p = vec![0x7e0602ff, 1, copy(255, 3)];
    p.extend(program(0, 8, 255, false));
    assert_eq!(run([&p, &p, &p], 7, 64), complete(7, 18, [6; 3], 57, 0));
}
#[test]
fn canonical_fields_truncation_and_program_limits() {
    let good = bytes(&program(0, 8, 2, false));
    for bit in 0..32 {
        let p = [0xd8fe0300 ^ (1 << bit), 0x08000002, LGKM, EXP, END];
        assert!(
            execute([&bytes(&p), &good, &good], 0, 64).is_err(),
            "bit{bit}"
        );
    }
    for bit in 8..24 {
        let p = [0xd8fe0300, 0x08000002 | (1 << bit), LGKM, EXP, END];
        assert!(execute([&bytes(&p), &good, &good], 0, 64).is_err());
    }
    for n in 0..good.len() {
        assert!(execute([&good[..n], &good, &good], 0, 64).is_err());
    }
    for p in [vec![0x7e0602ff], vec![0xbf820000, END], {
        let mut p = program(0, 8, 2, false);
        p.push(END);
        p
    }] {
        assert!(execute([&bytes(&p), &good, &good], 0, 64).is_err());
    }
    let p = program(252, 8, 2, false);
    assert!(execute([&bytes(&p), &good, &good], 0, 4096).is_ok());
    let p = program(253, 8, 2, false);
    assert!(execute([&bytes(&p), &good, &good], 0, 4096).is_err());
    for budget in [0, 4097, u32::MAX] {
        assert!(execute([&good, &good, &good], 0, budget).is_err());
    }
    for counter in [u32::MAX - 2, u32::MAX - 1, u32::MAX] {
        assert!(execute([&good, &good, &good], counter, 64).is_err());
    }
}

#[test]
fn all_six_arrival_permutations_preserve_launch_order() {
    for (order, packed, ineligible) in [
        ([0, 1, 2], 57, 0),
        ([0, 2, 1], 45, 1),
        ([1, 0, 2], 54, 1),
        ([1, 2, 0], 30, 2),
        ([2, 0, 1], 39, 1),
        ([2, 1, 0], 27, 2),
    ] {
        let mut delays = [0; 3];
        for (rank, wave) in order.into_iter().enumerate() {
            delays[wave] = rank * 4;
        }
        let p = delays.map(|d| program(d, 255, 2, true));
        let pcs = delays.map(|d| d as u32 + 4);
        assert_eq!(
            run([&p[0], &p[1], &p[2]], 7, 24),
            complete(7, 24, pcs, packed, ineligible)
        );
    }
}
#[test]
fn one_issue_grants_three_without_clearing_either_pending_mask() {
    let a = program(8, 8, 2, false);
    let b = program(0, 8, 2, true);
    let mut want = [0; 32];
    want[..12].copy_from_slice(&[7, 8, 9, 10, 2, 11, 3, 7, 7, 0, 30, 3]);
    want[12..15].copy_from_slice(&[9, 1, 1]);
    want[15] = 7;
    want[16] = 7;
    want[18] = 2;
    assert_eq!(run([&a, &b, &b], 7, 11), want);
}
#[test]
fn unrelated_waits_execute_without_acknowledging_gds() {
    let mut p = request(8, 2).to_vec();
    p.extend([0xbf8c3f70, 0xbc7d0000, 0xbbfd0000, LGKM, EXP, END]);
    let out = run([&p, &p, &p], 7, 12);
    assert_eq!(out[5], 12);
    assert_eq!(&out[12..17], &[4, 4, 4, 7, 7]);
    assert_eq!(run([&p, &p, &p], 7, 21), complete(7, 21, [7; 3], 57, 0));
}
#[test]
fn admission_errors_identify_stream_and_hazard_instruction() {
    let good = bytes(&program(0, 8, 2, false));
    let bad = bytes(&[0xd8fe0300, 0x08000002, LGKM, immediate(2, 0), EXP, END]);
    let e = execute([&good, &bad, &good], 0, 64).unwrap_err();
    assert_eq!(e.stream, Some(1));
    assert_eq!(e.offset, Some(12));
    assert_eq!(
        e.reason,
        "MOV destination reserved, LGKM-pending or EXP-locked"
    );
    let bad = bytes(&[0xd8fe0300, 0x08000002, EXP, copy(3, 8), LGKM, END]);
    let e = execute([&good, &good, &bad], 0, 64).unwrap_err();
    assert_eq!(e.stream, Some(2));
    assert_eq!(e.offset, Some(12));
    assert_eq!(
        e.reason,
        "MOV source reserved, uninitialized or LGKM-pending"
    );
}
