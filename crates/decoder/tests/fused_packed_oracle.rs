// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
const FORMS: &[(u32, u32, &str)] = &[
    (2, 6, "v_fmac_legacy_f32"),
    (2, 13, "v_dot4c_i32_i8"),
    (2, 43, "v_fmac_f32"),
    (2, 44, "v_fmamk_f32"),
    (2, 45, "v_fmaak_f32"),
    (2, 54, "v_fmac_f16"),
    (2, 55, "v_fmamk_f16"),
    (2, 56, "v_fmaak_f16"),
    (2, 60, "v_pk_fmac_f16"),
    (3, 262, "v_fmac_legacy_f32"),
    (3, 299, "v_fmac_f32"),
    (3, 310, "v_fmac_f16"),
    (3, 320, "v_fma_legacy_f32"),
    (3, 331, "v_fma_f32"),
    (3, 843, "v_fma_f16"),
    (4, 15, "v_pk_add_f16"),
    (4, 16, "v_pk_mul_f16"),
    (4, 17, "v_pk_min_f16"),
    (4, 18, "v_pk_max_f16"),
];
fn literal_word(op: u32) -> u32 {
    if matches!(op, 55 | 56) {
        0x3c01
    } else {
        0x12345678
    }
}
fn literal(f: u32, op: u32) -> bool {
    f == 2 && matches!(op, 44 | 45 | 55 | 56)
}
fn explicit(f: u32, op: u32) -> bool {
    f == 3 && matches!(op, 320 | 331 | 843)
}
fn code(f: u32, op: u32, d: u32, s: [u32; 3]) -> Vec<u8> {
    let w = match f {
        2 => {
            let mut w = vec![op << 25 | d << 17 | (s[1] - 256) << 9 | s[0]];
            if literal(f, op) {
                w.push(literal_word(op));
            }
            w
        }
        3 => vec![0xd4000000 | op << 16 | d, s[0] | s[1] << 9 | s[2] << 18],
        4 => vec![0xcc004000 | op << 16 | d, 0x1a000000 | s[0] | s[1] << 9],
        _ => unreachable!(),
    };
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}
#[test]
fn operand_domains_padding_lengths_and_modifiers() {
    for &(f, op, _) in FORMS {
        let sources = [257, 258, if explicit(f, op) { 259 } else { 128 }];
        for d in [0, 127, 128, 255] {
            let bytes = code(f, op, d, sources);
            let decoded = decode(Gfx1030, &bytes).unwrap();
            assert_eq!(decoded.len(), 1);
            assert_eq!(usize::from(decoded[0].byte_len), bytes.len());
            for cut in 1..bytes.len() {
                assert!(
                    decode(Gfx1030, &bytes[..cut]).is_err(),
                    "f={f} op={op} cut={cut}"
                );
            }
            let slots = if f == 2 {
                1
            } else if explicit(f, op) {
                3
            } else {
                2
            };
            for slot in 0..slots {
                for selector in 0..512 {
                    let mut s = sources;
                    s[slot] = selector;
                    assert_eq!(
                        decode(Gfx1030, &code(f, op, d, s)).is_ok(),
                        selector >= 256,
                        "f={f} op={op} slot={slot} selector={selector}"
                    );
                }
            }
            if f == 3 && !explicit(f, op) {
                for pad in [0, 127, 129, 255, 256, 511] {
                    let mut s = sources;
                    s[2] = pad;
                    assert!(decode(Gfx1030, &code(f, op, d, s)).is_err());
                }
            }
        }
        let bytes = code(f, op, 255, sources);
        let bits: Vec<usize> = match f {
            3 => (8..16).chain(59..64).collect(),
            4 => (8..16).chain(50..64).collect(),
            _ => vec![],
        };
        for bit in bits {
            let mut changed = bytes.clone();
            changed[bit / 8] ^= 1 << (bit % 8);
            assert!(
                decode(Gfx1030, &changed).is_err(),
                "f={f} op={op} modifier={bit}"
            );
        }
    }
}
#[test]
#[ignore = "requires native LLVM; strict byte-for-byte 76-row oracle"]
fn exact_llvm_encodings_four_register_configurations() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut rows = Vec::new();
    for &(f, op, name) in FORMS {
        for (d, a, b, c) in [
            (0, 0, 1, 2),
            (127, 128, 255, 0),
            (128, 127, 0, 255),
            (255, 255, 255, 255),
        ] {
            let suffix = if f == 4 || literal(f, op) || explicit(f, op) {
                ""
            } else if f == 3 {
                "_e64"
            } else {
                "_e32"
            };
            let k = literal_word(op);
            let args = if literal(f, op) {
                if matches!(op, 44 | 55) {
                    format!("v{d}, v{a}, 0x{k:x}, v{b}")
                } else {
                    format!("v{d}, v{a}, v{b}, 0x{k:x}")
                }
            } else if explicit(f, op) {
                format!("v{d}, v{a}, v{b}, v{c}")
            } else {
                format!("v{d}, v{a}, v{b}")
            };
            rows.push((
                format!("{name}{suffix} {args}"),
                code(
                    f,
                    op,
                    d,
                    [
                        a + 256,
                        b + 256,
                        if explicit(f, op) { c + 256 } else { 128 },
                    ],
                ),
            ));
        }
    }
    assert_eq!(rows.len(), 76);
    let mut child = Command::new(std::path::Path::new(&bin).join("llvm-mc"))
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
            "-show-encoding",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            rows.iter()
                .map(|r| format!("{}\n", r.0))
                .collect::<String>()
                .as_bytes(),
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let actual: Vec<Vec<u8>> = text
        .lines()
        .filter_map(|line| line.split_once("; encoding: ["))
        .map(|(_, tail)| {
            tail.trim_end_matches(']')
                .split(',')
                .map(|x| {
                    u8::from_str_radix(x.trim().strip_prefix("0x").expect("hex byte"), 16).unwrap()
                })
                .collect()
        })
        .collect();
    assert_eq!(
        actual.len(),
        rows.len(),
        "LLVM omitted or added encodings: {text}"
    );
    for (got, (assembly, want)) in actual.iter().zip(rows) {
        assert_eq!(got, &want, "{assembly}");
    }
}
