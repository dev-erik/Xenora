// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn code(op: u32, d: u32, a: u32, b: u32, c: u32) -> Vec<u8> {
    [0xd4000000 | op << 16 | d, a | b << 9 | c << 18]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
#[test]
fn forms_boundaries_modifiers_and_truncation() {
    for op in [370, 371, 373] {
        let width = if op == 373 { 4 } else { 2 };
        let valid = code(op, 256 - width, 510, 511, 512 - width);
        let decoded = decode(Gfx1030, &valid).unwrap();
        assert!(
            matches!(decoded[0].instruction, Instruction::MultiwordSad { opcode, .. } if u32::from(opcode) == op)
        );
        assert!(xenora_ref::decode(&valid).is_ok());
        for cut in 1..8 {
            assert!(decode(Gfx1030, &valid[..cut]).is_err());
        }
        for bytes in [
            code(op, 257 - width, 256, 256, 256),
            code(op, 1, 511, 256, 256),
            code(op, 1, 256, 256, 513 - width),
        ] {
            assert!(decode(Gfx1030, &bytes).is_err());
            assert!(xenora_ref::decode(&bytes).is_err());
        }
        for selector in 0..256 {
            for bytes in [
                code(op, 1, selector, 256, 256),
                code(op, 1, 256, selector, 256),
                code(op, 1, 256, 256, selector),
            ] {
                assert!(decode(Gfx1030, &bytes).is_err());
                assert!(xenora_ref::decode(&bytes).is_err());
            }
        }
        for bit in (8..16).chain(59..64) {
            let mut bad = valid.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err());
            assert!(xenora_ref::decode(&bad).is_err());
        }
    }
}
