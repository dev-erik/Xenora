// SPDX-License-Identifier: GPL-3.0-or-later
// Original tests derived from AMD RDNA2 ISA guide 70648, sections 3.1, 12.3
// and 13.1.3: https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn forms() -> Vec<u32> {
    [9, 10]
        .into_iter()
        .chain(36..=43)
        .chain([55, 56])
        .chain(60..=69)
        .collect()
}
fn wide(op: u32) -> bool {
    matches!(op, 10 | 36..=43 | 55 | 56)
}
fn encoding(op: u32, dst: u32, src: u32) -> u32 {
    0xbe800000 | dst << 16 | op << 8 | src
}
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn all_22_typed_forms_and_register_boundaries() {
    assert_eq!(forms().len(), 22);
    for op in forms() {
        let pairs = if wide(op) {
            vec![(8, 0), (104, 104), (16, 16)]
        } else {
            vec![(8, 0), (105, 105), (17, 17)]
        };
        for (dst, src) in pairs {
            let code = bytes(&[encoding(op, dst, src)]);
            let decoded = decode(Gfx1030, &code).unwrap();
            assert_eq!(decoded.len(), 1);
            assert_eq!(decoded[0].byte_len, 4);
            match decoded[0].instruction {
                Instruction::ScalarMask {
                    op: got,
                    dst: d,
                    src: s,
                } => {
                    assert_eq!(got.opcode(), op as u8);
                    assert_eq!(u32::from(d), dst);
                    assert_eq!(u32::from(s), src);
                }
                other => panic!("wrong typed operation: {other:?}"),
            }
            for cut in 1..4 {
                assert!(decode(Gfx1030, &code[..cut]).is_err());
            }
        }
    }
}
#[test]
fn only_plain_sgprs_and_aligned_in_range_pairs() {
    for op in forms() {
        for src in 0..=255 {
            let valid = src <= 105 && (!wide(op) || src % 2 == 0 && src <= 104);
            // Supply a literal payload so rejection cannot be due to truncation.
            let mut words = vec![encoding(op, 16, src)];
            if src == 255 {
                words.push(0);
            }
            assert_eq!(
                decode(Gfx1030, &bytes(&words)).is_ok(),
                valid,
                "op={op} src={src}"
            );
        }
        for dst in 0..=127 {
            let valid = (8..=105).contains(&dst) && (!wide(op) || dst % 2 == 0 && dst <= 104);
            assert_eq!(
                decode(Gfx1030, &bytes(&[encoding(op, dst, 16)])).is_ok(),
                valid,
                "op={op} dst={dst}"
            );
        }
    }
}
#[test]
#[ignore = "requires native LLVM; run explicitly in the CPU oracle lane"]
fn llvm_exact_bytes_for_all_22_forms() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let names = [
        "s_wqm_b32",
        "s_wqm_b64",
        "s_and_saveexec_b64",
        "s_or_saveexec_b64",
        "s_xor_saveexec_b64",
        "s_andn2_saveexec_b64",
        "s_orn2_saveexec_b64",
        "s_nand_saveexec_b64",
        "s_nor_saveexec_b64",
        "s_xnor_saveexec_b64",
        "s_andn1_saveexec_b64",
        "s_orn1_saveexec_b64",
        "s_and_saveexec_b32",
        "s_or_saveexec_b32",
        "s_xor_saveexec_b32",
        "s_andn2_saveexec_b32",
        "s_orn2_saveexec_b32",
        "s_nand_saveexec_b32",
        "s_nor_saveexec_b32",
        "s_xnor_saveexec_b32",
        "s_andn1_saveexec_b32",
        "s_orn1_saveexec_b32",
    ];
    let source: String = forms()
        .into_iter()
        .zip(names)
        .map(|(op, name)| {
            if wide(op) {
                format!("{name} s[16:17], s[20:21]\n")
            } else {
                format!("{name} s16, s20\n")
            }
        })
        .collect();
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut child = Command::new(format!("{llvm}/llvm-mc"))
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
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
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let actual: Vec<Vec<u8>> = text
        .lines()
        .filter_map(|l| l.split_once("; encoding: ["))
        .map(|(_, s)| {
            s.trim_end_matches(']')
                .split(',')
                .map(|b| u8::from_str_radix(b.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), 22);
    for (got, op) in actual.iter().zip(forms()) {
        assert_eq!(got, &bytes(&[encoding(op, 16, 20)]), "op={op}");
    }
}
