// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn code(op: u32, dst: u32, sdst: u32, a: u32, b: u32, c: u32) -> Vec<u8> {
    [
        0xd4000000 | op << 16 | sdst << 8 | dst,
        a | b << 9 | c << 18,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
#[test]
fn vop3b_vcc_pair_boundaries_and_modifiers() {
    for op in [374, 375] {
        let good = code(op, 254, 106, 511, 511, 510);
        let decoded = decode(Gfx1030, &good).unwrap();
        assert!(
            matches!(decoded[0].instruction, Instruction::Mad64 { signed, .. } if signed == (op == 375))
        );
        assert!(xenora_ref::decode(&good).is_ok());
        for cut in 1..8 {
            assert!(decode(Gfx1030, &good[..cut]).is_err());
            assert!(xenora_ref::decode(&good[..cut]).is_err());
        }
        for sdst in 0..128 {
            assert_eq!(
                decode(Gfx1030, &code(op, 2, sdst, 256, 256, 256)).is_ok(),
                sdst == 106
            );
        }
        for bad in [
            code(op, 255, 106, 256, 256, 256),
            code(op, 2, 106, 256, 256, 511),
        ] {
            assert!(decode(Gfx1030, &bad).is_err());
            assert!(xenora_ref::decode(&bad).is_err());
        }
        for selector in 0..256 {
            for bad in [
                code(op, 2, 106, selector, 256, 256),
                code(op, 2, 106, 256, selector, 256),
                code(op, 2, 106, 256, 256, selector),
            ] {
                assert!(decode(Gfx1030, &bad).is_err());
                assert!(xenora_ref::decode(&bad).is_err());
            }
        }
        for bit in [15, 59, 60, 61, 62, 63] {
            let mut bad = good.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err());
            assert!(xenora_ref::decode(&bad).is_err());
        }
    }
}
