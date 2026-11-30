// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_ref::bvh::execute;
const DESC: [u32; 4] = [0, 0x80000000, 0xffffffff, 0x800003ff];
const END: u32 = 0xbf810000;
const VM: u32 = 0xbf8c3f70;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn query(wide: bool, dst: u32) -> [u32; 2] {
    [0xf1989f01 | (u32::from(wide) << 18), 2 | (dst << 8)]
}
fn program(wide: bool, dst: u32) -> Vec<u8> {
    let q = query(wide, dst);
    bytes(&[q[0], q[1], VM, END])
}
fn fixture(wide: bool) -> (Vec<u8>, Vec<[u32; 12]>) {
    let mut a = [0u32; 32];
    a[..4].copy_from_slice(&[101, 202, 303, 404]);
    // A near6, B near2, C misses despite near0, D near10.
    let bounds = [
        [6, 6, 6, 7, 7, 7],
        [2, 2, 2, 3, 3, 3],
        [-4, 0, 0, -3, 1, 1],
        [10, 10, 10, 11, 11, 11],
    ];
    for (i, b) in bounds.iter().enumerate() {
        for (j, &v) in b.iter().enumerate() {
            a[4 + 6 * i + j] = (v as f32).to_bits();
        }
    }
    let mut lane = [0; 12];
    lane[0] = 5;
    let e = if wide { 2 } else { 1 };
    lane[e] = 16f32.to_bits();
    for x in &mut lane[e + 4..e + 10] {
        *x = 1f32.to_bits();
    }
    (bytes(&a), vec![lane; 32])
}
fn outputs(out: &[u32], arena: usize) -> Vec<[u32; 4]> {
    out[4 + arena / 4..]
        .as_chunks::<16>()
        .0
        .iter()
        .map(|x| x[12..16].try_into().unwrap())
        .collect()
}
#[test]
fn static_full_buffer_known_answer() {
    for wide in [false, true] {
        let (a, l) = fixture(wide);
        let out = execute(&program(wide, 20), &DESC, &a, &l, [20, 21, 22, 23]).unwrap();
        let mut expected = DESC.to_vec();
        expected.extend(a.as_chunks::<4>().0.iter().map(|x| u32::from_le_bytes(*x)));
        for lane in l {
            expected.extend(lane);
            expected.extend([202, 101, 404, u32::MAX]);
        }
        assert_eq!(out, expected);
    }
}
#[test]
fn extent_and_direction_answers() {
    for wide in [false, true] {
        let (a, mut l) = fixture(wide);
        let e = if wide { 2 } else { 1 };
        l[0][e] = 8f32.to_bits();
        l[1][e] = 1f32.to_bits();
        let out = execute(&program(wide, 252), &DESC, &a, &l, [252, 253, 254, 255]).unwrap();
        let r = outputs(&out, a.len());
        assert_eq!(r[0], [202, 101, u32::MAX, u32::MAX]);
        assert_eq!(r[1], [u32::MAX; 4]);
    }
}
#[test]
fn wrong_wait_and_pending_hazards() {
    let (a, l) = fixture(false);
    let q = query(false, 20);
    for wait in [0xbbfd0000, 0xbd7d0000, 0xbcfd0000] {
        assert!(
            execute(
                &bytes(&[q[0], q[1], wait, END]),
                &DESC,
                &a,
                &l,
                [20, 21, 22, 23]
            )
            .is_err()
        );
    }
    for mov in [0x7e280280, 0x7e300314] {
        assert!(
            execute(
                &bytes(&[q[0], q[1], mov, VM, END]),
                &DESC,
                &a,
                &l,
                [20, 21, 22, 23]
            )
            .is_err()
        );
    }
}
#[test]
fn geometry_rejections() {
    let (a, l) = fixture(false);
    for bits in [
        f32::NAN.to_bits(),
        f32::INFINITY.to_bits(),
        0.5f32.to_bits(),
        65f32.to_bits(),
    ] {
        let mut bad = a.clone();
        bad[16..20].copy_from_slice(&bits.to_le_bytes());
        assert!(execute(&program(false, 20), &DESC, &bad, &l, [20, 21, 22, 23]).is_err());
    }
    let mut bad = a.clone();
    bad[112] = 1;
    assert!(execute(&program(false, 20), &DESC, &bad, &l, [20, 21, 22, 23]).is_err());
}
fn mov(dst: u32, src: u32) -> u32 {
    0x7e000200 | (dst << 17) | src
}
#[test]
fn moves_aliases_and_wait_variants() {
    for wide in [false, true] {
        let (a, l) = fixture(wide);
        for dst in [2, 3, 7, 10, 13, 20, 249, 252] {
            let q = query(wide, dst);
            for wait in [VM, 0xbc7d0000] {
                let code = bytes(&[
                    mov(240, 128),
                    q[0],
                    q[1],
                    mov(241, 193),
                    0xbbfd0000,
                    0xbd7d0000,
                    0xbcfd0000,
                    wait,
                    mov(100, 256 + dst),
                    END,
                ]);
                let out = execute(
                    &code,
                    &DESC,
                    &a,
                    &l,
                    [100, dst as u8 + 1, dst as u8 + 2, dst as u8 + 3],
                )
                .unwrap();
                assert_eq!(outputs(&out, a.len())[0], [202, 101, 404, u32::MAX]);
            }
        }
    }
}
#[test]
fn prequery_operand_replay_and_original_ray_preservation() {
    let (a, l) = fixture(false);
    let q = query(false, 20);
    let code = bytes(&[mov(3, 255), 8f32.to_bits(), q[0], q[1], VM, END]);
    let out = execute(&code, &DESC, &a, &l, [20, 21, 22, 23]).unwrap();
    assert_eq!(outputs(&out, a.len())[0], [202, 101, u32::MAX, u32::MAX]);
    assert_eq!(out[4 + a.len() / 4 + 1], 16f32.to_bits());
    let bad = bytes(&[mov(3, 193), q[0], q[1], VM, END]);
    assert!(execute(&bad, &DESC, &a, &l, [20, 21, 22, 23]).is_err());
}
#[test]
fn literal_and_inline_raw_readback() {
    let (a, l) = fixture(false);
    let q = query(false, 20);
    let code = bytes(&[
        q[0],
        q[1],
        VM,
        mov(30, 193),
        mov(31, 208),
        mov(32, 255),
        0x12345678,
        mov(33, 242),
        END,
    ]);
    let out = execute(&code, &DESC, &a, &l, [30, 31, 32, 33]).unwrap();
    assert_eq!(
        outputs(&out, a.len())[0],
        [u32::MAX, 0xfffffff0, 0x12345678, 0x3f800000]
    );
}
#[test]
fn mirrored_rays_and_child_permutations() {
    for wide in [false, true] {
        let (a, mut l) = fixture(wide);
        let mut words: Vec<u32> = a
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        for child in 0..4 {
            for axis in 0..3 {
                let lo = words[4 + 6 * child + axis];
                let hi = words[7 + 6 * child + axis];
                words[4 + 6 * child + axis] = hi ^ 0x80000000;
                words[7 + 6 * child + axis] = lo ^ 0x80000000;
            }
        }
        let e = if wide { 2 } else { 1 };
        for lane in &mut l {
            for v in &mut lane[e + 4..e + 10] {
                *v = 0xbf800000;
            }
        }
        let mirrored = bytes(&words);
        let out = execute(&program(wide, 20), &DESC, &mirrored, &l, [20, 21, 22, 23]).unwrap();
        assert_eq!(outputs(&out, a.len())[0], [202, 101, 404, u32::MAX]);
        let (a, l) = fixture(wide);
        let old: Vec<u32> = a
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        for order in [[3, 2, 1, 0], [1, 3, 0, 2], [2, 0, 3, 1]] {
            let mut perm = old.clone();
            for (i, &j) in order.iter().enumerate() {
                perm[i] = old[j];
                perm[4 + 6 * i..10 + 6 * i].copy_from_slice(&old[4 + 6 * j..10 + 6 * j]);
            }
            assert_eq!(
                outputs(
                    &execute(
                        &program(wide, 20),
                        &DESC,
                        &bytes(&perm),
                        &l,
                        [20, 21, 22, 23]
                    )
                    .unwrap(),
                    a.len()
                )[0],
                [202, 101, 404, u32::MAX]
            );
        }
    }
}
#[test]
fn relocated_node_and_maximum_shapes() {
    for n in [32, 64, 96, 128] {
        let (a, l) = fixture(true);
        let mut arena = vec![0xa5; 4096];
        arena[3968..].copy_from_slice(&a);
        let mut lanes = vec![l[0]; n];
        for lane in &mut lanes {
            lane[0] = (3968 / 8) | 5;
        }
        let out = execute(&program(true, 20), &DESC, &arena, &lanes, [20, 21, 22, 23]).unwrap();
        assert_eq!(out.len(), 4 + 1024 + 16 * n);
        assert!(
            outputs(&out, 4096)
                .iter()
                .all(|r| *r == [202, 101, 404, u32::MAX])
        );
    }
}
#[test]
fn all_lane_domain_and_pointer_rejections() {
    for wide in [false, true] {
        let (a, l) = fixture(wide);
        let e = if wide { 2 } else { 1 };
        for (slot, value) in [
            (0, 4),
            (0, 21),
            (0, u32::MAX),
            (e, 0),
            (e, 129f32.to_bits()),
            (e + 1, 65f32.to_bits()),
            (e + 4, 0),
            (e + 7, 0xbf800000),
        ] {
            let mut bad = l.clone();
            bad[31][slot] = value;
            assert!(
                execute(&program(wide, 20), &DESC, &a, &bad, [20, 21, 22, 23]).is_err(),
                "{wide} {slot} {value}"
            );
        }
        let mut bad = l.clone();
        bad[31][if wide { 1 } else { 11 }] = 1;
        assert!(execute(&program(wide, 20), &DESC, &a, &bad, [20, 21, 22, 23]).is_err());
    }
}
#[test]
fn tangent_ties_sentinel_and_reversed_bounds() {
    let (a, l) = fixture(false);
    let words: Vec<u32> = a
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    for kind in 0..4 {
        let mut bad = words.clone();
        match kind {
            0 => {
                bad[4..10].copy_from_slice(&words[10..16]);
            }
            1 => {
                bad[4] = 7f32.to_bits();
            }
            2 => bad[0] = u32::MAX,
            _ => {
                bad[4] = 7f32.to_bits();
                bad[5] = 6f32.to_bits();
                bad[6] = 6f32.to_bits();
                bad[7] = 8f32.to_bits();
            }
        }
        assert!(
            execute(
                &program(false, 20),
                &DESC,
                &bytes(&bad),
                &l,
                [20, 21, 22, 23]
            )
            .is_err(),
            "{kind}"
        );
    }
}
#[test]
fn descriptor_and_shape_rejections() {
    let (a, l) = fixture(false);
    let code = program(false, 20);
    for word in 0..4 {
        for bit in 0..32 {
            let mut d = DESC;
            d[word] ^= 1 << bit;
            assert!(execute(&code, &d, &a, &l, [20, 21, 22, 23]).is_err());
        }
    }
    for n in [0, 1, 31, 33, 129] {
        assert!(execute(&code, &DESC, &a, &vec![l[0]; n], [20, 21, 22, 23]).is_err());
    }
    for n in [0, 64, 127, 129, 4097, 4160] {
        assert!(execute(&code, &DESC, &vec![0; n], &l, [20, 21, 22, 23]).is_err());
    }
}
#[test]
fn raw_encoding_and_termination_rejections() {
    let (a, l) = fixture(false);
    let q = query(false, 20);
    for bit in 0..32 {
        if bit == 18 {
            continue;
        }
        let code = bytes(&[q[0] ^ (1 << bit), q[1], VM, END]);
        assert!(
            execute(&code, &DESC, &a, &l, [20, 21, 22, 23]).is_err(),
            "first {bit}"
        );
    }
    for bit in 0..32 {
        if (8..16).contains(&bit) {
            continue;
        }
        assert!(
            execute(
                &bytes(&[q[0], q[1] ^ (1 << bit), VM, END]),
                &DESC,
                &a,
                &l,
                [20, 21, 22, 23]
            )
            .is_err(),
            "second {bit}"
        );
    }
    for code in [
        vec![],
        bytes(&[END]),
        bytes(&[mov(20, 128), END]),
        bytes(&[q[0]]),
        bytes(&[q[0], q[1], VM]),
        bytes(&[q[0], q[1], VM, END, END]),
        bytes(&[q[0], q[1], VM, q[0], q[1], VM, END]),
        bytes(&[mov(20, 255)]),
    ] {
        assert!(execute(&code, &DESC, &a, &l, [20, 21, 22, 23]).is_err());
    }
    let code = program(false, 20);
    for n in 1..code.len() {
        assert!(execute(&code[..n], &DESC, &a, &l, [20, 21, 22, 23]).is_err());
    }
}
#[test]
fn reserved_uninitialized_and_all_pending_words() {
    let (a, l) = fixture(false);
    for dst in [0, 1, 253, 254, 255] {
        let q = query(false, dst);
        assert!(execute(&bytes(&[q[0], q[1], VM, END]), &DESC, &a, &l, [2, 3, 4, 5]).is_err());
    }
    for r in [0, 1, 14, 255] {
        assert!(execute(&program(false, 20), &DESC, &a, &l, [r, 21, 22, 23]).is_err());
    }
    let q = query(false, 20);
    for r in 20..24 {
        for m in [mov(30, 256 + r), mov(r, 128)] {
            assert!(
                execute(
                    &bytes(&[q[0], q[1], m, VM, END]),
                    &DESC,
                    &a,
                    &l,
                    [20, 21, 22, 23]
                )
                .is_err()
            );
        }
    }
}
#[test]
fn instruction_budget() {
    let (a, l) = fixture(false);
    let q = query(false, 20);
    for (n, ok) in [(253, true), (254, false)] {
        let mut words = vec![mov(30, 128); n];
        words.extend([q[0], q[1], VM, END]);
        assert_eq!(
            execute(&bytes(&words), &DESC, &a, &l, [20, 21, 22, 23]).is_ok(),
            ok
        );
    }
}

#[test]
fn rejects_unadmitted_packed_expcnt_wait_even_with_later_vm_wait() {
    let (arena, lanes) = fixture(false);
    let q = query(false, 20);
    let code = bytes(&[q[0], q[1], 0xbf8cff0f, VM, END]);
    let error = execute(&code, &DESC, &arena, &lanes, [20, 21, 22, 23]).unwrap_err();
    assert_eq!(error.detail, "unsupported instruction");
}
