// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn all_fifty_comparison_forms_decode() {
    let mut count = 0;
    for wide in [false, true] {
        let ops: Vec<u32> = if wide {
            (128..=135)
                .chain(192..=199)
                .chain(137..=142)
                .chain(169..=174)
                .collect()
        } else {
            (137..=142)
                .chain(169..=174)
                .chain([128, 135, 192, 199])
                .chain(1..=6)
                .collect()
        };
        for op in ops {
            let words = if wide {
                vec![0xd400006a | op << 16, 257 | 258 << 9 | 128 << 18]
            } else {
                vec![0x7c000000 | op << 17 | 2 << 9 | 257]
            };
            let code = bytes(&words);
            let decoded =
                decode(Gfx1030, &code).unwrap_or_else(|e| panic!("wide={wide} op={op}: {e}"));
            assert_eq!(decoded.len(), 1);
            assert_eq!(usize::from(decoded[0].byte_len), code.len());
            assert!(decoded[0].instruction.to_string().starts_with("v_cmp_"));
            count += 1;
        }
    }
    assert_eq!(count, 50);
}

fn forms() -> Vec<(bool, u32, String)> {
    let mut out = Vec::new();
    for wide in [false, true] {
        for (base, ty, relations) in [
            (
                128,
                "i32",
                if wide {
                    vec![0, 1, 2, 3, 4, 5, 6, 7]
                } else {
                    vec![0, 7]
                },
            ),
            (
                192,
                "u32",
                if wide {
                    vec![0, 1, 2, 3, 4, 5, 6, 7]
                } else {
                    vec![0, 7]
                },
            ),
            (136, "i16", vec![1, 2, 3, 4, 5, 6]),
            (168, "u16", vec![1, 2, 3, 4, 5, 6]),
            (0, "f32", if wide { vec![] } else { vec![1, 2, 3, 4, 5, 6] }),
        ] {
            for relation in relations {
                let name = if ty == "f32" && relation == 5 {
                    "lg"
                } else {
                    ["f", "lt", "eq", "le", "gt", "ne", "ge", "t"][relation as usize]
                };
                out.push((
                    wide,
                    base + relation,
                    format!("v_cmp_{name}_{ty}_e{}", if wide { 64 } else { 32 }),
                ));
            }
        }
    }
    out
}
fn encoding(wide: bool, op: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![0xd400006a | op << 16, a | b << 9 | 128 << 18]
    } else {
        vec![0x7c000000 | op << 17 | (b - 256) << 9 | a]
    }
}
#[test]
fn names_register_extremes_and_truncations() {
    for (wide, op, name) in forms() {
        for (a, b) in [(256, 256), (257, 258), (511, 511), (511, 256)] {
            let code = bytes(&encoding(wide, op, a, b));
            let decoded = decode(Gfx1030, &code).unwrap();
            assert_eq!(
                decoded[0].instruction.to_string(),
                format!("{name} vcc_lo, v{}, v{}", a - 256, b - 256)
            );
            for end in 1..code.len() {
                assert!(decode(Gfx1030, &code[..end]).is_err(), "{name} cut={end}");
            }
        }
    }
}
#[test]
fn vop3_rejects_every_modifier_wrong_destination_and_unused_source() {
    for (wide, op, name) in forms().into_iter().filter(|r| r.0) {
        let good = encoding(wide, op, 257, 258);
        for bit in 0..16 {
            let mut bad = good.clone();
            bad[0] ^= 1 << bit;
            assert!(
                decode(Gfx1030, &bytes(&bad)).is_err(),
                "{name} first bit={bit}"
            );
        }
        for bit in 18..32 {
            let mut bad = good.clone();
            bad[1] ^= 1 << bit;
            assert!(
                decode(Gfx1030, &bytes(&bad)).is_err(),
                "{name} second bit={bit}"
            );
        }
        for source in [
            0, 105, 106, 107, 126, 127, 128, 192, 193, 208, 240, 248, 249, 250, 254, 255,
        ] {
            for (a, b) in [(source, 258), (257, source)] {
                assert!(
                    decode(Gfx1030, &bytes(&encoding(wide, op, a, b))).is_err(),
                    "{name} src={a}/{b}"
                );
            }
        }
    }
}
#[test]
fn vopc_retains_source_domain_and_literal_length() {
    for (wide, op, name) in forms().into_iter().filter(|r| !r.0) {
        for source in [
            0, 105, 106, 107, 126, 127, 128, 192, 193, 208, 240, 248, 256, 511,
        ] {
            assert!(
                decode(Gfx1030, &bytes(&encoding(wide, op, source, 258))).is_ok(),
                "{name} src={source}"
            );
        }
        for source in [108, 125, 209, 239, 249, 250, 254] {
            assert!(
                decode(Gfx1030, &bytes(&encoding(wide, op, source, 258))).is_err(),
                "{name} src={source}"
            );
        }
        let mut literal = encoding(wide, op, 255, 258);
        assert!(decode(Gfx1030, &bytes(&literal)).is_err());
        literal.push(0x7f800001);
        let decoded = decode(Gfx1030, &bytes(&literal)).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].byte_len, 8);
    }
}
#[test]
fn unsupported_neighbors_stay_rejected_and_old_twelve_still_decode() {
    for wide in [false, true] {
        for op in [136, 143, 168] {
            assert!(decode(Gfx1030, &bytes(&encoding(wide, op, 257, 258))).is_ok());
        }
        assert!(decode(Gfx1030, &bytes(&encoding(wide, 175, 257, 258))).is_err());
    }
    for op in (129..=134).chain(193..=198) {
        assert!(decode(Gfx1030, &bytes(&encoding(false, op, 257, 258))).is_ok());
    }
}
#[test]
#[ignore = "requires native LLVM; run explicitly with the CPU oracle gate"]
fn llvm_exact_bytes_for_all_fifty_forms() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let rows = forms();
    assert_eq!(rows.len(), 50);
    let source: String = rows
        .iter()
        .map(|(_, _, name)| format!("{name} vcc_lo, v1, v2\n"))
        .collect();
    let mut child = Command::new(format!("{llvm}/llvm-mc"))
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
            "-mattr=+wavefrontsize32",
            "--show-encoding",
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
        .write_all(source.as_bytes())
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
        .map(|(_, s)| {
            s.trim_end_matches(']')
                .split(',')
                .map(|b| u8::from_str_radix(b.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), rows.len());
    for (got, (wide, op, name)) in actual.iter().zip(rows) {
        assert_eq!(got, &bytes(&encoding(wide, op, 257, 258)), "{name}");
    }
}
