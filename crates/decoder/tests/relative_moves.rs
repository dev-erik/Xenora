// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}
#[test]
fn decodes_fifteen_forms_and_m0_setup() {
    for k in [46, 47, 48, 49, 73] {
        let d = decode(Gfx1030, &bytes(&[0xbe94000a | k << 8])).unwrap();
        assert_eq!(d[0].byte_len, 4);
    }
    for k in [66, 67, 68, 72, 101, 104] {
        decode(Gfx1030, &bytes(&[0x7e020102 | k << 9])).unwrap();
    }
    for k in [450, 451, 452, 456] {
        decode(
            Gfx1030,
            &bytes(&[0xd4000001 | k << 16, 258 | 128 << 9 | 128 << 18]),
        )
        .unwrap();
    }
    decode(Gfx1030, &bytes(&[0xbefc03ff, 0x00040002])).unwrap();
}
#[test]
fn rejects_modifiers_nonregister_sources_and_truncation() {
    for words in [
        vec![0x7e028480],
        vec![0xbe942f0b],
        vec![0xd5c20001],
        vec![0xd5c28001, 258 | 128 << 9 | 128 << 18],
        vec![0xd5c20001, 258],
    ] {
        assert!(decode(Gfx1030, &bytes(&words)).is_err());
    }
}

#[test]
fn explicit_subset_restrictions() {
    // Scalar constants/special registers are not addressable relative-source operands.
    for k in [46, 47, 48, 49, 73] {
        for source in [106, 124, 128, 255] {
            assert!(decode(Gfx1030, &bytes(&[0xbe940000 | k << 8 | source, 0])).is_err());
        }
        assert!(decode(Gfx1030, &bytes(&[0xbefc000a | k << 8])).is_err());
    }
    for k in [47, 49] {
        for (d, s) in [(11, 10), (10, 11), (105, 104), (104, 105)] {
            assert!(decode(Gfx1030, &bytes(&[0xbe800000 | d << 16 | k << 8 | s])).is_err());
        }
    }
    for k in [66, 67, 68, 72, 101, 104] {
        // SGPR, inline constant, literal, SDWA, DPP16 and DPP8 selectors.
        for source in [8, 128, 255, 249, 250, 233] {
            assert!(decode(Gfx1030, &bytes(&[0x7e020000 | k << 9 | source, 0])).is_err());
        }
    }
    for k in [450, 451, 452, 456] {
        let first = 0xd4000001 | k << 16;
        let second = 258 | 128 << 9 | 128 << 18;
        for bit in 8..16 {
            assert!(decode(Gfx1030, &bytes(&[first | 1 << bit, second])).is_err());
        }
        for bit in 27..32 {
            assert!(decode(Gfx1030, &bytes(&[first, second | 1 << bit])).is_err());
        }
        for shift in [9, 18] {
            for operand in [0, 129, 255, 511] {
                assert!(
                    decode(
                        Gfx1030,
                        &bytes(&[first, (second & !(511 << shift)) | operand << shift])
                    )
                    .is_err()
                );
            }
        }
        for source in [8, 128, 255] {
            assert!(decode(Gfx1030, &bytes(&[first, (second & !511) | source, 0])).is_err());
        }
        let encoded = bytes(&[first, second]);
        for cut in 1..encoded.len() {
            assert!(decode(Gfx1030, &encoded[..cut]).is_err());
        }
    }
}

#[test]
#[ignore = "requires native LLVM; exact assembly oracle, no GPU"]
fn exact_llvm_fifteen_forms_four_register_configurations() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    use xenora_isa::Instruction;
    let mut rows: Vec<(String, Vec<u8>, Instruction)> = Vec::new();
    for (k, name, pair) in [
        (46, "s_movrels_b32", false),
        (47, "s_movrels_b64", true),
        (48, "s_movreld_b32", false),
        (49, "s_movreld_b64", true),
        (73, "s_movrelsd_2_b32", false),
    ] {
        for (d, s) in [(8, 10), (20, 30), (104, 102), (12, 12)] {
            let operand = |r: u32| {
                if pair {
                    format!("s[{r}:{}]", r + 1)
                } else {
                    format!("s{r}")
                }
            };
            rows.push((
                format!("{name} {}, {}", operand(d), operand(s)),
                bytes(&[0xbe800000 | d << 16 | k << 8 | s]),
                Instruction::ScalarRelative {
                    opcode: k as u8,
                    dst: d as u8,
                    src: s as u8,
                },
            ));
        }
    }
    for (k, name, wide) in [
        (66, "v_movreld_b32_e32", false),
        (67, "v_movrels_b32_e32", false),
        (68, "v_movrelsd_b32_e32", false),
        (72, "v_movrelsd_2_b32_e32", false),
        (101, "v_swap_b32", false),
        (104, "v_swaprel_b32", false),
        (66, "v_movreld_b32_e64", true),
        (67, "v_movrels_b32_e64", true),
        (68, "v_movrelsd_b32_e64", true),
        (72, "v_movrelsd_2_b32_e64", true),
    ] {
        for (d, s) in [(1, 2), (127, 128), (255, 254), (9, 9)] {
            let words = if wide {
                vec![
                    0xd4000000 | (k + 384) << 16 | d,
                    (256 + s) | 128 << 9 | 128 << 18,
                ]
            } else {
                vec![0x7e000000 | d << 17 | k << 9 | (256 + s)]
            };
            rows.push((
                format!("{name} v{d}, v{s}"),
                bytes(&words),
                Instruction::VectorRelative {
                    opcode: k as u8,
                    wide,
                    dst: d as u8,
                    src: s as u8,
                },
            ));
        }
    }
    assert_eq!(rows.len(), 60);
    let llvm_bin =
        std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut child = Command::new(std::path::Path::new(&llvm_bin).join("llvm-mc"))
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
    let assembly = rows
        .iter()
        .map(|r| format!("{}\n", r.0))
        .collect::<String>();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(assembly.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = String::from_utf8(result.stdout).unwrap();
    let actual: Vec<Vec<u8>> = output
        .lines()
        .filter_map(|line| line.split_once("; encoding: ["))
        .map(|(_, tail)| {
            tail.split(']')
                .next()
                .unwrap()
                .split(',')
                .map(|v| u8::from_str_radix(v.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), 60, "{output}");
    for ((assembly, expected, instruction), actual) in rows.iter().zip(actual) {
        assert_eq!(&actual, expected, "{assembly}");
        let decoded = decode(Gfx1030, &actual).unwrap();
        assert_eq!(decoded.len(), 1, "{assembly}");
        assert_eq!(usize::from(decoded[0].byte_len), actual.len(), "{assembly}");
        assert_eq!(&decoded[0].instruction, instruction, "{assembly}");
        let reference = xenora_ref::decode(&actual).unwrap();
        let expected_op = match *instruction {
            Instruction::ScalarRelative { opcode, dst, src } => {
                xenora_ref::Op::ScalarRelative(opcode, dst, src)
            }
            Instruction::VectorRelative {
                opcode, dst, src, ..
            } => xenora_ref::Op::VectorRelative(opcode, dst, src),
            _ => unreachable!(),
        };
        assert_eq!(reference[0].op, expected_op, "{assembly}");
        assert_eq!(reference[0].byte_len, actual.len(), "{assembly}");
    }
}
