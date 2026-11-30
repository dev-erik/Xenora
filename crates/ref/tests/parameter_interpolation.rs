// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_ref::parameter_interpolation::execute;
const END: u32 = 0xbf810000;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn params() -> [[u32; 4]; 3] {
    [[0xbc003c00; 4], [0x42004000; 4], [0x4400c000; 4]]
}
fn lanes(n: usize) -> Vec<[u32; 4]> {
    vec![[0x3f000000, 0x3e800000, 0xabcd1234, 0xb8003800]; n]
}
fn mov_param(dst: u32, selector: u32, c: u32, wide: bool) -> Vec<u32> {
    if wide {
        vec![0xd6020000 | dst, 0x02000000 | selector << 9 | c << 6]
    } else {
        vec![0xc8020000 | dst << 18 | c << 8 | selector]
    }
}
fn arithmetic(op: u32, dst: u32, coord: u32, src: u32, c: u32, high: bool) -> [u32; 2] {
    [
        0xd4000000 | op << 16 | dst,
        c << 6
            | u32::from(high) << 8
            | (256 + coord) << 9
            | if op == 834 {
                128 << 18
            } else {
                (256 + src) << 18
            },
    ]
}
fn run(code: &[u32], p: &[[u32; 4]; 3], ls: &[[u32; 4]], bank: usize, rb: [u8; 4]) -> Vec<u32> {
    execute(&bytes(code), p, ls, bank, rb).unwrap()
}
fn expected(p: &[[u32; 4]; 3], n: usize, values: [u32; 4]) -> Vec<u32> {
    p.as_flattened()
        .iter()
        .copied()
        .chain((0..n).flat_map(|_| values))
        .collect()
}
#[test]
fn raw_mov_selectors_components_and_encodings() {
    let p = [
        [0, 0xffffffff, 0x7fc12345, 0x80000000],
        [1, 0x7f800000, 0xdeadbeef, 0x12345678],
        [0x01020304, 0x87654321, 0xff800000, 0xfeedcafe],
    ];
    for bank in [16, 32] {
        for wide in [false, true] {
            for selector in 0..3 {
                let mut code = Vec::new();
                for c in 0..4 {
                    code.extend(mov_param(252 + c, selector, c, wide));
                }
                code.push(END);
                let slot = [1, 2, 0][selector as usize];
                assert_eq!(
                    run(&code, &p, &lanes(32), bank, [252, 253, 254, 255]),
                    expected(&p, 32, p[slot])
                );
            }
        }
    }
}
#[test]
fn all_three_arithmetic_forms_hand_known_answers() {
    let p = params();
    let ls = lanes(32);
    for (op, bank, low, high) in [
        (834, 32, 0x40000000, 0x3f000000),
        (835, 16, 0x3fc00000, 0x3f800000),
    ] {
        for (h, value) in [(false, low), (true, high)] {
            let mut code = arithmetic(op, 255, 0, 3, 0, h).to_vec();
            code.push(END);
            assert_eq!(
                run(&code, &p, &ls, bank, [255, 2, 255, 0]),
                expected(&p, 32, [value, 0xabcd1234, value, 0x3f000000])
            );
        }
    }
    for bank in [16, 32] {
        let code = [0x7e0802ff, 0x3f800000, 0xd75a0002, 0x04120200, END]; // SRC2 v4, J v1
        assert_eq!(
            run(&code, &p, &ls, bank, [2, 4, 0, 1]),
            expected(&p, 32, [0xabcd3800, 0x3f800000, 0x3f000000, 0x3e800000])
        );
    }
}
#[test]
fn nonadjacent_stages_capture_explicit_addend_and_preserve_upper() {
    for high in [false, true] {
        let p = params();
        let ls = lanes(64);
        let mut code = arithmetic(834, 8, 0, 3, 0, high).to_vec();
        code.extend([0x7e1202ff, 0xfeedbeef]); // unrelated MOV v9
        code.extend(arithmetic(858, 2, 1, 8, 0, high));
        code.push(END);
        let partial = if high { 0x3f000000 } else { 0x40000000 };
        assert_eq!(
            run(&code, &p, &ls, 32, [2, 8, 9, 2]),
            expected(&p, 64, [0xabcd3e00, partial, 0xfeedbeef, 0xabcd3e00])
        );
    }
}
#[test]
fn safe_coordinate_source_and_destination_aliases() {
    let p = params();
    let mut ls = lanes(32);
    for l in &mut ls {
        l[2] = 0x3f000000;
        l[3] = 0x3f000000;
    }
    for (dst, coord, src, expect) in [
        (2, 2, 3, 0x3f00b800),
        (3, 2, 3, 0x3f00b800),
        (2, 2, 2, 0x3f00b800),
    ] {
        // -2 * 0.5 + 0.5 = -0.5; aliases read original words.
        let mut code = arithmetic(858, dst, coord, src, 0, false).to_vec();
        code.push(END);
        assert_eq!(
            run(&code, &p, &ls, 32, [dst as u8; 4]),
            expected(&p, 32, [expect; 4])
        );
    }
    let mut code = arithmetic(835, 3, 0, 3, 0, true).to_vec();
    code.push(END);
    assert_eq!(
        run(&code, &p, &lanes(32), 16, [3; 4]),
        expected(&p, 32, [0x3f800000; 4])
    );
}
#[test]
fn untouched_halves_and_components_can_be_arbitrary() {
    let mut p = params();
    p[0] = [0x7e003c00, 0, 0xffffffff, 0x7f800000];
    p[1] = [0x7c004000, 0, 0, 0];
    p[2] = [0; 4];
    let mut code = arithmetic(834, 2, 0, 3, 0, false).to_vec();
    code.push(END);
    assert_eq!(
        run(&code, &p, &lanes(32), 32, [2; 4]),
        expected(&p, 32, [0x40000000; 4])
    );
}
#[test]
fn every_lane_checked_and_shape_rejected() {
    let mut code = arithmetic(834, 2, 0, 3, 0, false).to_vec();
    code.push(END);
    for n in [32, 64, 512] {
        assert!(execute(&bytes(&code), &params(), &lanes(n), 32, [2; 4]).is_ok());
        let mut ls = lanes(n);
        ls[n - 1][0] = 0;
        let e = execute(&bytes(&code), &params(), &ls, 32, [2; 4]).unwrap_err();
        assert_eq!(e.lane, Some(n - 1));
        assert_eq!(e.offset, Some(0));
    }
    for n in [0, 1, 31, 33, 511, 513, 544] {
        assert!(execute(&bytes(&code), &params(), &lanes(n), 32, [2; 4]).is_err());
    }
    for bank in [0, 8, 64] {
        assert!(execute(&bytes(&code), &params(), &lanes(32), bank, [2; 4]).is_err());
    }
}
#[test]
fn arithmetic_domain_rejections() {
    let p = params();
    let mut code = arithmetic(834, 2, 0, 3, 0, false).to_vec();
    code.push(END);
    for bad in [
        0, 0x80000000, 1, 0x7f800000, 0x7fc00000, 0xbf000000, 0x3f800000, 0x3d000000, 0x3f000001,
    ] {
        let mut ls = lanes(32);
        ls[17][0] = bad;
        assert!(
            execute(&bytes(&code), &p, &ls, 32, [2; 4]).is_err(),
            "coord {bad:x}"
        );
    }
    for half in [0, 0x8000, 1, 0x7c00, 0x7e00, 0x2c00, 0x4480, 0x3c01] {
        let mut badp = p;
        badp[1][0] = (badp[1][0] & 0xffff0000) | half;
        assert!(
            execute(&bytes(&code), &badp, &lanes(32), 32, [2; 4]).is_err(),
            "half {half:x}"
        );
    }
    let mut cancel = p;
    cancel[0][0] = 0x0000bc00; // 2*0.5 -1 =0
    assert!(execute(&bytes(&code), &cancel, &lanes(32), 32, [2; 4]).is_err());
}
#[test]
fn p2_src2_domain_and_zero_cancellation() {
    let mut code = arithmetic(858, 2, 1, 3, 0, false).to_vec();
    code.push(END);
    for bad in [
        0, 0x80000000, 1, 0x7f800000, 0x7fc00000, 0x41100000, 0x3b800000, 0x3f000000,
    ] {
        let mut ls = lanes(32);
        ls[3][3] = bad;
        assert!(
            execute(&bytes(&code), &params(), &ls, 32, [2; 4]).is_err(),
            "{bad:x}"
        );
    }
}
#[test]
fn profile_initialization_and_readback_rejections() {
    for (op, bank) in [(834, 16), (835, 32)] {
        let mut code = arithmetic(op, 2, 0, 3, 0, false).to_vec();
        code.push(END);
        assert!(execute(&bytes(&code), &params(), &lanes(32), bank, [2; 4]).is_err());
    }
    for (op, dst, coord, src) in [
        (834, 0, 0, 3),
        (834, 2, 9, 3),
        (835, 2, 0, 9),
        (858, 8, 1, 3),
    ] {
        let mut code = arithmetic(op, dst, coord, src, 0, false).to_vec();
        code.push(END);
        assert!(
            execute(
                &bytes(&code),
                &params(),
                &lanes(32),
                if op == 835 { 16 } else { 32 },
                [2; 4]
            )
            .is_err()
        );
    }
    let mut code = mov_param(2, 0, 0, true);
    code.push(END);
    assert!(execute(&bytes(&code), &params(), &lanes(32), 32, [2, 3, 4, 0]).is_err());
}
#[test]
fn malformed_fields_truncations_and_missing_interpolation() {
    let p = params();
    let ls = lanes(32);
    for op in [514, 834, 835, 858] {
        let base = if op == 514 {
            [0xd6020002, 0x02000000]
        } else {
            arithmetic(op, 2, 0, 3, 0, false)
        };
        for bit in 8..16 {
            let code = [base[0] | 1 << bit, base[1], END];
            assert!(
                execute(
                    &bytes(&code),
                    &p,
                    &ls,
                    if op == 835 { 16 } else { 32 },
                    [2; 4]
                )
                .is_err()
            );
        }
        for bit in [0, 1, 2, 3, 4, 5, 27, 28, 29, 30, 31] {
            let code = [base[0], base[1] | 1 << bit, END];
            assert!(
                execute(
                    &bytes(&code),
                    &p,
                    &ls,
                    if op == 835 { 16 } else { 32 },
                    [2; 4]
                )
                .is_err()
            );
        }
    }
    for code in [
        vec![END],
        vec![0x7e040280, END],
        vec![0xc80a0003, END],
        vec![0xd6020002, 0x02000600, END],
        vec![0xd6020002, 0x02000100, END],
        vec![0xd7420002, 0x04020000, END],
        vec![0xd7430002, 0x02020000, END],
        vec![0xd75a0002, 0x02020000, END],
        vec![0xc80a0000, END, END],
        vec![0xc80a0000],
    ] {
        assert!(
            execute(&bytes(&code), &p, &ls, 32, [2; 4]).is_err(),
            "{code:x?}"
        );
    }
    let code = bytes(&[0xd6020002, 0x02000000, END]);
    for n in 0..code.len() {
        assert!(execute(&code[..n], &p, &ls, 32, [2; 4]).is_err());
    }
}

#[test]
fn signed_nonconstant_coordinate_grid_all_arithmetic_forms() {
    let coordinates = [
        0x3d800000, 0x3e000000, 0x3e400000, 0x3e800000, 0x3ea00000, 0x3ec00000, 0x3ee00000,
        0x3f000000, 0x3f100000, 0x3f200000, 0x3f300000, 0x3f400000, 0x3f500000, 0x3f600000,
        0x3f700000,
    ];
    for n in [32, 64, 512] {
        for negative in [false, true] {
            for high in [false, true] {
                let half = if negative { 0xbc00 } else { 0x3c00 };
                let packed = if high {
                    half << 16 | 0x7e00
                } else {
                    0x7e00_0000 | half
                };
                let p = [[packed; 4]; 3];
                for (op, bank) in [(834, 32), (835, 16), (858, 16), (858, 32)] {
                    let mut ls = lanes(n);
                    let mut want = p.as_flattened().to_vec();
                    for (lane, l) in ls.iter_mut().enumerate() {
                        let m = (lane % 15 + 1) as u32;
                        l[0] = coordinates[lane % 15];
                        l[2] = 0xa5000000 | (lane as u32) << 16 | 0x7777;
                        l[3] = if op == 858 {
                            if negative { 0xbf800000 } else { 0x3f800000 }
                        } else {
                            packed
                        };
                        // +/-1 * m/16 +/-1: all fifteen exact mantissas, independent
                        // closed-form bits within the [1,2) exponent bin.
                        let value = if op == 858 {
                            (l[2] & 0xffff0000) | half | (m << 6)
                        } else {
                            u32::from(negative) << 31 | 0x3f800000 | (m << 19)
                        };
                        want.extend([value, value, l[0], l[3]]);
                    }
                    let mut code = arithmetic(op, 2, 0, 3, 3, high).to_vec();
                    code.push(END);
                    assert_eq!(
                        run(&code, &p, &ls, bank, [2, 2, 0, 3]),
                        want,
                        "op{op} negative{negative} high{high} n{n}"
                    );
                }
            }
        }
    }
}
#[test]
fn exact_domain_endpoint_known_answers() {
    let mut p = params();
    p[0][0] = 0x44004400;
    p[1][0] = 0x44004400;
    p[2][0] = 0x44004400;
    let mut ls = lanes(32);
    for l in &mut ls {
        l[0] = 0x3f700000;
        l[3] = 0x41000000;
    }
    let mut p1 = arithmetic(834, 2, 0, 3, 0, false).to_vec();
    p1.push(END);
    assert_eq!(
        run(&p1, &p, &ls, 32, [2; 4]),
        expected(&p, 32, [0x40f80000; 4])
    ); // 992/128 =7.75
    let mut p2 = arithmetic(858, 2, 0, 3, 0, false).to_vec();
    p2.push(END);
    assert_eq!(
        run(&p2, &p, &ls, 32, [2; 4]),
        expected(&p, 32, [0xabcd49e0; 4])
    ); //1504/128=11.75
    p[0][0] = 0xb000;
    p[1][0] = 0x3000; // -1/8, +1/8 -> (15-16)/128
    assert_eq!(
        run(&p1, &p, &ls, 32, [2; 4]),
        expected(&p, 32, [0xbc000000; 4])
    );
    p[2][0] = 0x3000;
    for l in &mut ls {
        l[0] = 0x3d800000;
        l[3] = 0xbc800000;
    } // 1/128 -2/128
    assert_eq!(
        run(&p2, &p, &ls, 32, [2; 4]),
        expected(&p, 32, [0xabcda000; 4])
    );
}
#[test]
fn p1_aliases_capture_coordinate_and_packed_addend() {
    let p = params();
    let mut ls = lanes(32);
    // v3=0.5 as FP32 also holds high half 1.75 (0x3f00).
    for l in &mut ls {
        l[3] = 0x3f000000;
    }
    for (dst, coord, source) in [(3, 3, 3), (2, 3, 3), (3, 0, 3)] {
        let mut code = arithmetic(835, dst, coord, source, 0, true).to_vec();
        code.push(END);
        assert_eq!(
            run(&code, &p, &ls, 16, [dst as u8; 4]),
            expected(&p, 32, [0x40500000; 4])
        ); //3*.5+1.75=3.25
    }
    for l in &mut ls {
        l[2] = 0x3f000000;
    }
    let mut code = arithmetic(834, 2, 2, 0, 0, false).to_vec();
    code.push(END);
    assert_eq!(
        run(&code, &p, &ls, 32, [2; 4]),
        expected(&p, 32, [0x40000000; 4])
    );
}
#[test]
fn p2_partial_word_is_propagated_into_later_numeric_reads() {
    let p = params();
    let mut ls = lanes(32);
    for l in &mut ls {
        l[2] = 0x3f800000;
        l[3] = 0x3f800000;
    }
    let mut code = arithmetic(858, 2, 1, 3, 0, false).to_vec();
    // Result v2=0x3f803800 retains original upper half but is off N/128 grid.
    code.extend(arithmetic(858, 3, 1, 2, 0, false));
    code.push(END);
    let e = execute(&bytes(&code), &p, &ls, 32, [2; 4]).unwrap_err();
    assert_eq!(e.lane, Some(0));
    assert_eq!(e.offset, Some(8));
    assert_eq!(e.reason, "P2 SRC2 outside N/128 domain");
}
#[test]
fn scalar_modifiers_literal_sources_and_instruction_count_reject() {
    let p = params();
    let ls = lanes(32);
    for words in [
        vec![0x7e040200, END],
        vec![0x7e0402f9, END],
        vec![0x7e0402fa, END],
        vec![0x7e0402ff],
        vec![0xd7420002, 0x0201fe00, END],
        vec![0xd7420002, 0x02000000, END],
        vec![0xc80a0400, END],
    ] {
        assert!(
            execute(&bytes(&words), &p, &ls, 32, [2; 4]).is_err(),
            "{words:x?}"
        );
    }
    let mut code = vec![0x7e040302; 254];
    code.extend([0xc80a0000, END]);
    assert!(execute(&bytes(&code), &p, &ls, 32, [2; 4]).is_ok());
    code.insert(0, 0x7e040302);
    assert!(execute(&bytes(&code), &p, &ls, 32, [2; 4]).is_err());
    let oversized = vec![0u8; 2052];
    assert!(execute(&oversized, &p, &ls, 32, [2; 4]).is_err());
}
