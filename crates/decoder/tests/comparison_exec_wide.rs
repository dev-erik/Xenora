// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn all_fifty_comparison_forms_decode() {
    assert_eq!(forms().len(), 50);
    for (wide, op, name) in named_forms() {
        let code = bytes(&encoding(wide, op, 257, 258));
        let decoded = decode(Gfx1030, &code).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            decoded[0].instruction.to_string(),
            format!("{name} v[1:2], {}", if op == 184 { "v2" } else { "v[2:3]" })
        );
        assert_eq!(decoded.len(), 1);
        assert_eq!(usize::from(decoded[0].byte_len), code.len());
    }
}

fn forms() -> Vec<(bool, u32)> {
    [false, true]
        .into_iter()
        .flat_map(|wide| (48..=63).chain(176..=184).map(move |op| (wide, op)))
        .collect()
}
fn named_forms() -> Vec<(bool, u32, String)> {
    forms()
        .into_iter()
        .map(|(wide, op)| {
            let (domain, relation) = if op == 184 {
                ("f64", "class")
            } else if op >= 176 {
                (
                    "i64",
                    ["f", "lt", "eq", "le", "gt", "ne", "ge", "t"][(op - 176) as usize],
                )
            } else {
                (
                    "f64",
                    [
                        "f", "lt", "eq", "le", "gt", "lg", "ge", "o", "u", "nge", "nlg", "ngt",
                        "nle", "neq", "nlt", "tru",
                    ][(op - 48) as usize],
                )
            };
            (
                wide,
                op,
                format!("v_cmpx_{relation}_{domain}_e{}", if wide { 64 } else { 32 }),
            )
        })
        .collect()
}
fn encoding(wide: bool, op: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![0xd400007e | op << 16, a | b << 9 | 128 << 18]
    } else {
        vec![0x7c000000 | op << 17 | (b - 256) << 9 | a]
    }
}
#[test]
fn register_extremes_and_truncations() {
    for (wide, op, name) in named_forms() {
        for (a, b) in [(256, 256), (257, 258), (510, 510), (259, 257)] {
            let code = bytes(&encoding(wide, op, a, b));
            let _decoded = decode(Gfx1030, &code).unwrap();
            for end in 1..code.len() {
                assert!(decode(Gfx1030, &code[..end]).is_err(), "{name} cut={end}");
            }
        }
    }
}
#[test]
fn vop3_rejects_every_modifier_wrong_destination_and_unused_source() {
    for (wide, op, name) in named_forms().into_iter().filter(|r| r.0) {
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
fn vgpr_only_sources() {
    for (wide, op, name) in named_forms() {
        for source in 0..256 {
            let mut words = encoding(wide, op, source, 259);
            if source == 255 {
                words.push(0);
            }
            assert!(
                decode(Gfx1030, &bytes(&words)).is_err(),
                "{name} src={source}"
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
    let rows = named_forms();
    assert_eq!(rows.len(), 50);
    let source: String = rows
        .iter()
        .map(|(_, op, name)| {
            format!(
                "{name} v[1:2], {}\n",
                if *op == 184 { "v3" } else { "v[3:4]" }
            )
        })
        .collect();
    for attr in ["-mattr=+wavefrontsize32", "-mattr=+wavefrontsize64"] {
        let mut child = Command::new(format!("{llvm}/llvm-mc"))
            .args([
                "-triple=amdgcn-amd-amdhsa",
                "-mcpu=gfx1030",
                attr,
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
        for (got, (wide, op, name)) in actual.iter().zip(rows.clone()) {
            assert_eq!(got, &bytes(&encoding(wide, op, 257, 259)), "{name}");
        }
    }
}

#[test]
fn fixture_has_exactly_fifty_exec_forms() {
    let fixture = include_bytes!("../../../fixtures/rdna2/comparison-exec-wide.bin");
    let decoded = decode(Gfx1030, fixture).unwrap();
    assert_eq!(decoded.len(), 51); // 50 comparisons, then S_ENDPGM.
    assert_eq!(decoded[50].instruction.to_string(), "s_endpgm");
    let mut actual: Vec<Vec<u8>> = decoded[..50]
        .iter()
        .map(|inst| {
            let start = inst.offset;
            fixture[start..start + usize::from(inst.byte_len)].to_vec()
        })
        .collect();
    let mut expected: Vec<Vec<u8>> = forms()
        .into_iter()
        .map(|(wide, op)| bytes(&encoding(wide, op, 257, 259)))
        .collect();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected);
}

#[test]
fn pair_overflow_and_class_single_mask() {
    for (wide, op, name) in named_forms() {
        assert!(
            decode(Gfx1030, &bytes(&encoding(wide, op, 511, 258))).is_err(),
            "{name}"
        );
        assert_eq!(
            decode(Gfx1030, &bytes(&encoding(wide, op, 510, 511))).is_ok(),
            op == 184,
            "{name}"
        );
        for (a, b) in [(257, 257), (257, 258), (258, 257), (510, 510)] {
            assert!(
                decode(Gfx1030, &bytes(&encoding(wide, op, a, b))).is_ok(),
                "{name}"
            );
        }
    }
}
