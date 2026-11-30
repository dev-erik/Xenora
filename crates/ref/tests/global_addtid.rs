// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_ref::global_addtid::execute;
const N: usize = 1152;
const VM: u32 = 0xbf8c3f70;
const VS: u32 = 0xbbfd0000;
const END: u32 = 0xbf810000;
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn load(reg: u32, offset: i32) -> [u32; 2] {
    [0xdc588000 | (offset as u32 & 4095), reg << 24]
}
fn store(reg: u32, offset: i32) -> [u32; 2] {
    [0xdc5c8000 | (offset as u32 & 4095), reg << 8]
}
fn copy(dst: u32, src: u32) -> u32 {
    0x7e000300 | dst << 17 | src
}
fn input(frames: usize) -> Vec<u32> {
    (0..frames)
        .flat_map(|f| {
            (0..N).map(move |i| {
                if i < 1024 {
                    0x51000000 | (f as u32) << 16 | i as u32
                } else if i < 1088 {
                    0xa7000000 | (f as u32) << 16 | (i - 1024) as u32
                } else {
                    0xde000000 | (f as u32) << 16 | i as u32
                }
            })
        })
        .collect()
}
fn run(words: &[u32], data: &[u32], w: usize) -> Vec<u32> {
    execute(&bytes(words), data, w).unwrap()
}
#[test]
fn exact_boundary_loads_and_all_frame_words() {
    for w in [32, 64] {
        for frames in [1, 2, 3, 32] {
            let data = input(frames);
            for (offset, start) in [
                (-2048, 0),
                (0, 512),
                (-(4 * w as i32), 512 - w),
                ((2048 - 4 * w) as i32, 1024 - w),
            ] {
                let mut code = load(3, offset).to_vec();
                code.extend([VM, END]);
                let mut expected = data.clone();
                for f in 0..frames {
                    for lane in 0..w {
                        expected[f * N + 1024 + lane] = data[f * N + start + lane];
                    }
                }
                assert_eq!(
                    run(&code, &data, w),
                    expected,
                    "W{w} frames{frames} offset{offset}"
                );
            }
        }
    }
    let out = run(&[0xdc588000, 0x03000000, VM, END], &input(2), 64);
    assert_eq!(
        [out[1024], out[1055], out[1056], out[1087], out[N + 1056]],
        [0x51000200, 0x5100021f, 0x51000220, 0x5100023f, 0x51010220]
    );
}
#[test]
fn store_capture_survives_source_overwrite() {
    for w in [32, 64] {
        let data = input(3);
        let mut expected = data.clone();
        for f in 0..3 {
            for t in 0..w {
                expected[f * N + 512 + t] = data[f * N + 1024 + t];
                expected[f * N + 1024 + t] = 0x12345678;
            }
        }
        let code = [0xdc5c8000, 0x00000300, 0x7e0602ff, 0x12345678, VS, END];
        assert_eq!(run(&code, &data, w), expected);
    }
}
#[test]
fn read_write_alias_and_last_write_wins() {
    for w in [32, 64] {
        let data = input(2);
        let mut code = load(8, -2048).to_vec();
        code.push(VM);
        code.extend(store(8, 0));
        code.push(VS);
        code.extend(load(255, 0));
        code.push(VM);
        code.push(copy(3, 255));
        code.extend(store(2, 0));
        code.extend([VS, END]);
        let mut expected = data.clone();
        for f in 0..2 {
            for t in 0..w {
                expected[f * N + 512 + t] = t as u32;
                expected[f * N + 1024 + t] = data[f * N + t];
            }
        }
        assert_eq!(run(&code, &data, w), expected);
    }
}
#[test]
fn store_then_load_same_lowest_plane() {
    for w in [32, 64] {
        let data = input(1);
        let mut expected = data.clone();
        expected[..w].copy_from_slice(&data[1024..1024 + w]);
        let mut code = store(3, -2048).to_vec();
        code.push(VS);
        code.extend(load(3, -2048));
        code.extend([VM, END]);
        assert_eq!(run(&code, &data, w), expected);
    }
}
#[test]
fn independent_loads_and_wait_aliases() {
    for w in [32, 64] {
        for vm in [VM, 0xbc7d0000] {
            let data = input(1);
            let mut code = load(8, -2048).to_vec();
            code.extend(load(255, 0));
            code.extend([0xbf8cc07f, 0xbd7d0000, 0xbcfd0000, vm, copy(3, 255), END]);
            let mut expected = data.clone();
            expected[1024..1024 + w].copy_from_slice(&data[512..512 + w]);
            assert_eq!(run(&code, &data, w), expected);
        }
    }
}
#[test]
fn every_admitted_plane_preserves_lane_residue() {
    for w in [32, 64] {
        for plane in 0..1024 / w {
            let offset = (plane * w * 4) as i32 - 2048;
            let data = input(1);
            let mut code = store(2, offset).to_vec();
            code.extend([VS, END]);
            let mut expected = data.clone();
            for t in 0..w {
                expected[plane * w + t] = t as u32;
            }
            assert_eq!(run(&code, &data, w), expected);
        }
    }
}
#[test]
fn wrong_waits_leave_loads_and_stores_pending() {
    for wait in [VS, 0xbf8cc07f, 0xbd7d0000, 0xbcfd0000] {
        let mut code = load(3, 0).to_vec();
        code.extend([wait, END]);
        assert!(execute(&bytes(&code), &input(1), 32).is_err());
    }
    for wait in [VM, 0xbc7d0000, 0xbf8cc07f, 0xbd7d0000, 0xbcfd0000] {
        let mut code = store(3, 0).to_vec();
        code.extend([wait, END]);
        assert!(execute(&bytes(&code), &input(1), 32).is_err());
    }
}
#[test]
fn pending_hazards_reject_even_same_value_overwrites() {
    let mut cases = Vec::new();
    for after in [
        vec![copy(3, 8)],
        vec![copy(8, 3)],
        load(8, 0).to_vec(),
        store(3, 0).to_vec(),
    ] {
        let mut code = load(8, 0).to_vec();
        code.extend(after);
        code.extend([VM, VS, END]);
        cases.push(code);
    }
    for after in [load(8, 0).to_vec(), store(3, 0).to_vec()] {
        let mut code = store(3, 0).to_vec();
        code.extend(after);
        code.extend([VS, VM, END]);
        cases.push(code);
    }
    for code in cases {
        assert!(execute(&bytes(&code), &input(1), 32).is_err(), "{code:x?}");
    }
}
#[test]
fn reserved_and_uninitialized_registers_reject() {
    for r in [0, 1, 2] {
        let mut code = load(r, 0).to_vec();
        code.extend([VM, END]);
        assert!(execute(&bytes(&code), &input(1), 32).is_err());
        assert!(execute(&bytes(&[copy(r, 3), END]), &input(1), 32).is_err());
    }
    for r in [0, 1, 4, 255] {
        let mut code = store(r, 0).to_vec();
        code.extend([VS, END]);
        assert!(execute(&bytes(&code), &input(1), 32).is_err());
        assert!(execute(&bytes(&[copy(3, r), END]), &input(1), 32).is_err());
    }
}
#[test]
fn encoding_flags_unused_fields_and_scalar_base_reject() {
    for op in [22, 23] {
        let base = 0xdc008000 | op << 18;
        let second = if op == 22 { 3 << 24 } else { 3 << 8 };
        for bit in [12, 13, 14, 15, 16, 17, 25] {
            assert!(
                execute(
                    &bytes(&[base ^ (1 << bit), second, VM, VS, END]),
                    &input(1),
                    32
                )
                .is_err()
            );
        }
        for bit in 0..24 {
            if op == 23 && (8..16).contains(&bit) {
                continue;
            }
            assert!(
                execute(
                    &bytes(&[base, second | (1 << bit), VM, VS, END]),
                    &input(1),
                    32
                )
                .is_err(),
                "op{op} bit{bit}"
            );
        }
        if op == 23 {
            for bit in 24..32 {
                assert!(
                    execute(&bytes(&[base, second | (1 << bit), VS, END]), &input(1), 32).is_err()
                );
            }
        }
    }
}
#[test]
fn non_plane_offsets_reject() {
    for w in [32, 64] {
        for offset in [-2047, -4, -1, 1, 4, 2047] {
            let mut code = load(3, offset).to_vec();
            code.extend([VM, END]);
            assert!(execute(&bytes(&code), &input(1), w).is_err());
        }
    }
    let code = [0xdc588080, 3 << 24, VM, END];
    assert!(execute(&bytes(&code), &input(1), 32).is_ok());
    assert!(execute(&bytes(&code), &input(1), 64).is_err());
}
#[test]
fn frame_and_wave_bounds() {
    let code = bytes(&[0xdc588000, 3 << 24, VM, END]);
    for w in [0, 1, 31, 33, 63, 65, 128] {
        assert!(execute(&code, &input(1), w).is_err());
    }
    for size in [0, 1, 1151, 1153, 36863, 36865, 38016] {
        assert!(execute(&code, &vec![0; size], 32).is_err());
    }
}
#[test]
fn stream_boundaries_and_instruction_limit() {
    let valid = bytes(&[0xdc588000, 3 << 24, VM, END]);
    for end in 0..valid.len() {
        assert!(execute(&valid[..end], &input(1), 32).is_err());
    }
    for words in [
        vec![0x7e0602ff],
        vec![END, END],
        vec![0xbf820000, END],
        vec![0xbf8c3f71, END],
    ] {
        assert!(execute(&bytes(&words), &input(1), 32).is_err());
    }
    let mut code = vec![copy(3, 3); 253];
    code.extend([0xdc588000, 3 << 24, VM, END]);
    assert!(execute(&bytes(&code), &input(1), 32).is_ok());
    code.insert(0, copy(3, 3));
    assert!(execute(&bytes(&code), &input(1), 32).is_err());
}

#[test]
fn arbitrary_u32_payloads_are_not_float_converted() {
    for value in [
        0, 0x80000000, 0x7f800000, 0x7fc01234, 0xffffffff, 0x00000001,
    ] {
        for w in [32, 64] {
            let data = input(1);
            let mut expected = data.clone();
            for lane in 0..w {
                expected[lane] = value;
                expected[1024 + lane] = value;
            }
            let code = [
                0x7ffe02ff, value, 0xdc5c8800, 0x0000ff00, VS, 0xdc588800, 0x03000000, VM, END,
            ];
            assert_eq!(run(&code, &data, w), expected);
        }
    }
}
#[test]
fn rejection_reasons_distinguish_encoding_binding_and_hazards() {
    for (words, at, detail) in [
        (
            vec![0xdc589000, 3 << 24, VM, END],
            0,
            "noncanonical GLOBAL ADDTID format or flags",
        ),
        (
            vec![0xdc588000, (3 << 24) | 0x20000, VM, END],
            0,
            "only synthetic s[0:1] base is admitted",
        ),
        (
            vec![0xdc588004, 3 << 24, VM, END],
            0,
            "offset is not a whole-wave plane",
        ),
        (
            vec![0xdc588000, 8 << 24, copy(3, 8), VM, END],
            8,
            "MOV source uninitialized, reserved or pending",
        ),
        (
            vec![0xdc588000, 8 << 24, END],
            8,
            "END with pending memory traffic",
        ),
        (
            vec![0xdc5c8000, 3 << 8, 0xdc588000, 8 << 24, VS, VM, END],
            8,
            "memory instruction before VS0",
        ),
    ] {
        let err = execute(&bytes(&words), &input(1), 32).unwrap_err();
        assert_eq!(err.offset, at);
        assert_eq!(err.detail, detail);
    }
}
#[test]
fn inline_constants_and_register_self_alias() {
    for (operand, value) in [
        (128, 0),
        (192, 64),
        (193, u32::MAX),
        (208, 0xfffffff0),
        (240, 0x3f000000),
        (248, 0x3e22f983),
    ] {
        let data = input(1);
        let mut expected = data.clone();
        for lane in 0..32 {
            expected[512 + lane] = value;
            expected[1024 + lane] = value;
        }
        let code = [
            0x7e060200 | operand,
            copy(3, 3),
            0xdc5c8000,
            3 << 8,
            VS,
            END,
        ];
        assert_eq!(run(&code, &data, 32), expected);
    }
}

#[test]
fn end_only_and_mov_only_require_an_addtid_operation() {
    for wave in [32, 64] {
        for words in [vec![END], vec![copy(3, 2), END]] {
            let err = execute(&bytes(&words), &input(1), wave).unwrap_err();
            assert_eq!(err.offset, 0);
            assert_eq!(err.detail, "at least one GLOBAL ADDTID operation required");
        }
    }
}
