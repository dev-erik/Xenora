// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn bytes(first: u32, second: u32) -> Vec<u8> {
    [first, second]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
#[test]
fn decodes_trig_pair_and_rejects_nondefault_fields() {
    let first = 0xd5740008;
    let second = 0x02020701;
    let code = bytes(first, second);
    let result = decode(Gfx1030, &code).unwrap();
    assert!(matches!(
        result[0].instruction,
        Instruction::VectorWide {
            opcode: 372,
            dst: 8,
            src0: 1,
            src1: 3,
            wide: true
        }
    ));
    assert_eq!(
        result[0].instruction.to_string(),
        "v_trig_preop_f64 v[8:9], v[1:2], v3"
    );
    for bit in 8..16 {
        assert!(decode(Gfx1030, &bytes(first | 1 << bit, second)).is_err());
    }
    for bit in 27..32 {
        assert!(decode(Gfx1030, &bytes(first, second | 1 << bit)).is_err());
    }
    for cut in 1..8 {
        assert!(decode(Gfx1030, &code[..cut]).is_err());
    }
    assert!(decode(Gfx1030, &bytes(0xd57400ff, second)).is_err());
    assert!(decode(Gfx1030, &bytes(first, (second & !511) | 511)).is_err());
    assert!(decode(Gfx1030, &bytes(first, second & !(511 << 9))).is_err());
}
