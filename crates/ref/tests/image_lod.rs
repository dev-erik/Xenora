// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../src/image_lod.rs"]
mod image_lod;
// Pair adapter keeps the original pair assertions and also checks both duplicated
// readback slots through the public four-register ABI.
fn execute(
    code: &[u8],
    k: i32,
    clamp: [u32; 2],
    pair: [u8; 2],
) -> Result<[u32; 2], image_lod::Error> {
    image_lod::execute(code, k, clamp, [pair[0], pair[1], pair[0], pair[1]]).map(|v| {
        assert_eq!(&v[..2], &v[2..]);
        [v[0], v[1]]
    })
}
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn query(dst: u32) -> Vec<u8> {
    bytes(&[0xf1800308, 0x00400002 | dst << 8, 0xbf8c3f70, 0xbf810000])
}
#[test]
fn hand_known_answers_clamped_then_raw() {
    assert_eq!(
        execute(&query(4), -2, [0, 6], [4, 5]).unwrap(),
        [0, 0xc0000000]
    );
    assert_eq!(
        execute(&query(4), 4, [1, 3], [4, 5]).unwrap(),
        [0x40400000, 0x40800000]
    );
}

fn mov(dst: u32, src: u32) -> u32 {
    0x7e000200 | dst << 17 | (256 + src)
}
#[test]
fn all_21_numeric_cases() {
    let raw = [
        0xc0000000, 0xbf800000, 0, 0x3f800000, 0x40000000, 0x40400000, 0x40800000,
    ];
    let clamped = [
        [0, 0, 0, 0x3f800000, 0x40000000, 0x40400000, 0x40800000],
        [0, 0, 0, 0x3f800000, 0x40000000, 0x40000000, 0x40000000],
        [
            0x3f800000, 0x3f800000, 0x3f800000, 0x3f800000, 0x40000000, 0x40400000, 0x40400000,
        ],
    ];
    for (row, clamp) in [[0, 6], [0, 2], [1, 3]].into_iter().enumerate() {
        for (i, bits) in raw.into_iter().enumerate() {
            assert_eq!(
                execute(&query(4), i as i32 - 2, clamp, [4, 5]).unwrap(),
                [clamped[row][i], bits]
            );
        }
    }
}
#[test]
fn every_destination_and_coordinate_alias() {
    for dst in 2..=254 {
        assert_eq!(
            execute(&query(dst), -1, [1, 3], [dst as u8, (dst + 1) as u8]).unwrap(),
            [0x3f800000, 0xbf800000]
        );
    }
}
#[test]
fn high_coordinate_copy_and_swizzled_readback() {
    let code = bytes(&[
        mov(254, 2),
        mov(255, 3),
        0xf1800308,
        0x0040fefe,
        0xbc7d0000,
        mov(100, 255),
        mov(101, 254),
        0xbf810000,
    ]);
    assert_eq!(
        execute(&code, 4, [0, 2], [100, 101]).unwrap(),
        [0x40800000, 0x40000000]
    );
}
#[test]
fn wrong_waits_never_complete_vm() {
    for wait in [0xbf8cc07f, 0xbd7d0000, 0xbbfd0000, 0xbcfd0000] {
        let code = bytes(&[0xf1800308, 0x00400402, wait, 0xbf810000]);
        assert_eq!(
            execute(&code, 0, [0, 6], [4, 5]).unwrap_err().detail,
            "pending VM at END"
        );
        let code = bytes(&[0xf1800308, 0x00400402, wait, 0xbf8c3f70, 0xbf810000]);
        assert!(execute(&code, 0, [0, 6], [4, 5]).is_ok());
    }
}
#[test]
fn both_result_words_have_read_write_hazards() {
    for r in [4, 5] {
        for instruction in [mov(100, r), mov(r, 2)] {
            let code = bytes(&[0xf1800308, 0x00400402, instruction, 0xbf8c3f70, 0xbf810000]);
            assert!(execute(&code, 0, [0, 6], [4, 5]).is_err());
        }
    }
    let code = bytes(&[0xf1800308, 0x00400402, mov(100, 2), 0xbf8c3f70, 0xbf810000]);
    assert!(execute(&code, 0, [0, 6], [4, 5]).is_ok());
}
#[test]
fn every_noncanonical_first_word_bit_rejects() {
    for bit in 0..32 {
        let code = bytes(&[0xf1800308 ^ (1 << bit), 0x00400402, 0xbf8c3f70, 0xbf810000]);
        assert!(execute(&code, 0, [0, 6], [4, 5]).is_err(), "bit {bit}");
    }
}
#[test]
fn all_binding_and_extra_flag_bits_reject() {
    for bit in 16..32 {
        let code = bytes(&[0xf1800308, 0x00400402 ^ (1 << bit), 0xbf8c3f70, 0xbf810000]);
        assert!(execute(&code, 0, [0, 6], [4, 5]).is_err(), "bit {bit}");
    }
}
#[test]
fn coordinate_provenance_and_spans_reject() {
    for tail in [
        0x00400400, 0x00400403, 0x004004ff, 0x0040ff02, 0x00400002, 0x00400102,
    ] {
        assert!(
            execute(
                &bytes(&[0xf1800308, tail, 0xbf8c3f70, 0xbf810000]),
                0,
                [0, 6],
                [4, 5]
            )
            .is_err()
        );
    }
    for change in [mov(2, 3), 0x7e040280, 0x7e0602f2] {
        let mut code = bytes(&[change]);
        code.extend(query(4));
        assert!(execute(&code, 0, [0, 6], [4, 5]).is_err());
    }
}
#[test]
fn no_query_multiple_query_and_uninitialized_output_reject() {
    for code in [
        bytes(&[0xbf810000]),
        bytes(&[mov(4, 2), 0xbf810000]),
        bytes(&[
            0xf1800308, 0x00400402, 0xbf8c3f70, 0xf1800308, 0x00400602, 0xbf8c3f70, 0xbf810000,
        ]),
    ] {
        assert!(execute(&code, 0, [0, 6], [4, 5]).is_err());
    }
    for output in [[2, 3], [4, 100], [0, 1]] {
        assert!(execute(&query(4), 0, [0, 6], output).is_err());
    }
}
#[test]
fn malformed_code_and_noncanonical_wait_reject() {
    let code = query(4);
    for n in 0..code.len() {
        assert!(execute(&code[..n], 0, [0, 6], [4, 5]).is_err());
    }
    let mut trailing = code;
    trailing.extend(bytes(&[0xbf810000]));
    assert!(execute(&trailing, 0, [0, 6], [4, 5]).is_err());
    assert!(
        execute(
            &bytes(&[0xf1800308, 0x00400402, 0xbf8cff0f, 0xbf8c3f70, 0xbf810000]),
            0,
            [0, 6],
            [4, 5]
        )
        .is_err()
    );
}
#[test]
fn input_domain_rejects() {
    for k in [i32::MIN, -3, 5, i32::MAX] {
        assert!(execute(&query(4), k, [0, 6], [4, 5]).is_err());
    }
    for clamp in [[0, 0], [0, 7], [2, 1], [1, 6], [u32::MAX, 6]] {
        assert!(execute(&query(4), 0, clamp, [4, 5]).is_err());
    }
}
#[test]
fn inline_and_literal_moves_preserve_bits_after_completion() {
    for (source, expected) in [
        (128, 0),
        (192, 64),
        (193, u32::MAX),
        (208, 0xfffffff0),
        (240, 0x3f000000),
        (248, 0x3e22f983),
    ] {
        let code = bytes(&[
            0xf1800308,
            0x00400402,
            0xbf8c3f70,
            0x7e0c0200 | source,
            0xbf810000,
        ]);
        assert_eq!(execute(&code, 0, [0, 6], [6, 4]).unwrap(), [expected, 0]);
    }
    let code = bytes(&[
        0xf1800308, 0x00400402, 0xbf8c3f70, 0x7e0c02ff, 0xdeadbeef, 0xbf810000,
    ]);
    assert_eq!(execute(&code, 0, [0, 6], [6, 5]).unwrap(), [0xdeadbeef, 0]);
}
#[test]
fn instruction_and_byte_limits() {
    let mut words = vec![0xbf8cc07f; 253];
    words.extend([0xf1800308, 0x00400402, 0xbf8c3f70, 0xbf810000]);
    assert!(execute(&bytes(&words), 0, [0, 6], [4, 5]).is_ok());
    words.insert(0, 0xbf8cc07f);
    assert!(execute(&bytes(&words), 0, [0, 6], [4, 5]).is_err());
    assert!(execute(&vec![0; 2052], 0, [0, 6], [4, 5]).is_err());
}

#[test]
fn four_distinct_readback_registers() {
    let code = bytes(&[
        0xf1800308, 0x00400402, 0xbf8c3f70, 0x7e0c0281, 0x7e0e02f4, 0xbf810000,
    ]);
    assert_eq!(
        image_lod::execute(&code, -2, [1, 3], [4, 5, 6, 7]).unwrap(),
        [0x3f800000, 0xc0000000, 1, 0x40000000]
    );
    assert!(image_lod::execute(&code, -2, [1, 3], [4, 5, 6, 2]).is_err());
}
