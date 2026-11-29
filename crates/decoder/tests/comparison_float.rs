// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn all_fifty_comparison_forms_decode() {
    assert_eq!(forms().len(), 50);
    for (wide, op, name) in forms() {
        let code = bytes(&encoding(wide, op, 257, 258));
        let decoded = decode(Gfx1030, &code).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(decoded.len(), 1);
        assert_eq!(usize::from(decoded[0].byte_len), code.len());
    }
}

fn forms() -> Vec<(bool, u32, String)> {
    let mut out = Vec::new();
    for wide in [false, true] {
        let ops: Vec<u32> = if wide {
            (0..=15).chain(200..=206).chain([239]).collect()
        } else {
            [0].into_iter()
                .chain(7..=15)
                .chain(200..=207)
                .chain(232..=239)
                .collect()
        };
        for op in ops {
            let relation = if op < 16 {
                op
            } else if op < 208 {
                op - 200
            } else {
                op - 224
            };
            let name = [
                "f", "lt", "eq", "le", "gt", "lg", "ge", "o", "u", "nge", "nlg", "ngt", "nle",
                "neq", "nlt", "tru",
            ][relation as usize];
            out.push((
                wide,
                op,
                format!(
                    "v_cmp_{name}_{}_e{}",
                    if op < 16 { "f32" } else { "f16" },
                    if wide { 64 } else { 32 }
                ),
            ));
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
    for (wide, op, name) in forms().into_iter().filter(|r| !r.0 && r.1 < 16) {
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
fn unsupported_neighbors_and_half_sources_stay_rejected() {
    for wide in [false, true] {
        for op in [231, 207, 232, 233, 234, 235, 236, 237, 238] {
            assert!(decode(Gfx1030, &bytes(&encoding(wide, op, 257, 258))).is_ok());
        }
        for op in [16, 208, 240] {
            assert!(
                decode(Gfx1030, &bytes(&encoding(wide, op, 257, 258))).is_err(),
                "wide={wide} op={op}"
            );
        }
    }
    for (wide, op, name) in forms().into_iter().filter(|r| !r.0 && r.1 >= 200) {
        for source in 0..256 {
            let mut words = encoding(wide, op, source, 258);
            if source == 255 {
                words.push(0);
            }
            assert!(
                decode(Gfx1030, &bytes(&words)).is_err(),
                "{name} source={source}"
            );
        }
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
