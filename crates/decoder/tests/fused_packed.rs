// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
#[test]
fn nineteen_default_forms_decode() {
    let mut forms = Vec::new();
    for op in [6, 13, 43, 44, 45, 54, 55, 56, 60] {
        let mut w = vec![op << 25 | 8 << 17 | 2 << 9 | 257];
        if matches!(op, 44 | 45 | 55 | 56) {
            w.push(0x3f800000);
        }
        forms.push(w);
    }
    for op in [262, 299, 310, 320, 331, 843] {
        forms.push(vec![
            0xd4000000 | op << 16 | 8,
            257 | 258 << 9
                | (if matches!(op, 262 | 299 | 310) {
                    128
                } else {
                    259
                }) << 18,
        ]);
    }
    for op in [15, 16, 17, 18] {
        forms.push(vec![0xcc004000 | op << 16 | 8, 0x1a000000 | 257 | 258 << 9]);
    }
    assert_eq!(forms.len(), 19);
    for words in forms {
        let bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        assert!(decode(Gfx1030, &bytes).is_ok(), "{bytes:02x?}");
        for cut in 1..bytes.len() {
            assert!(decode(Gfx1030, &bytes[..cut]).is_err());
        }
    }
}
