// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
const OPS: &[u32] = &[
    387, 388, 399, 400, 405, 406, 407, 408, 409, 410, 444, 445, 446, 767, 768, 769,
];
fn code(op: u32, wide: bool, d: u32, a: u32, b: u32) -> Vec<u8> {
    let words = if wide {
        vec![
            0xd4000000 | op << 16 | d,
            a | (if op >= 767 { b } else { 128 }) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7e000000 | d << 17 | (op - 384) << 9 | a]
    };
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}
#[test]
fn pair_boundaries_sources_and_lengths() {
    for &op in OPS {
        for wide in [false, true] {
            if !wide && op >= 767 {
                continue;
            }
            for d in [0, 1, 127, 254, 255] {
                for a in 0..512 {
                    let source_pair = !matches!(op, 388 | 400 | 406 | 767 | 768 | 769);
                    let dest_pair = !matches!(op, 387 | 399 | 405 | 444);
                    let ok = a >= 256 && (!source_pair || a < 511) && (!dest_pair || d < 255);
                    assert_eq!(
                        decode(Gfx1030, &code(op, wide, d, a, 510)).is_ok(),
                        ok,
                        "op={op} wide={wide} d={d} a={a}"
                    );
                }
            }
            let bytes = code(op, wide, 10, 258, 260);
            for cut in 1..bytes.len() {
                assert!(decode(Gfx1030, &bytes[..cut]).is_err());
            }
            if wide {
                for bit in (8..16).chain(59..64) {
                    let mut bad = bytes.clone();
                    bad[bit / 8] ^= 1 << (bit % 8);
                    assert!(decode(Gfx1030, &bad).is_err());
                }
                if op >= 767 {
                    assert!(decode(Gfx1030, &code(op, true, 10, 258, 511)).is_err());
                }
            }
        }
    }
}
