// SPDX-License-Identifier: GPL-3.0-or-later
//! Original exact-byte oracle for the five bounded multiword VOP3/VOP3B forms.
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};

#[test]
#[ignore = "requires native LLVM; encoding evidence only, semantic acceptance pending"]
fn exact_llvm_multiword_sad_and_mad64() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut rows = Vec::new();
    let reg = |r: u32, width: u32| {
        if width == 1 {
            format!("v{r}")
        } else {
            format!("v[{r}:{}]", r + width - 1)
        }
    };
    for (op, name) in [
        (370, "v_qsad_pk_u16_u8"),
        (371, "v_mqsad_pk_u16_u8"),
        (373, "v_mqsad_u32_u8"),
        (374, "v_mad_u64_u32"),
        (375, "v_mad_i64_i32"),
    ] {
        let mad = op >= 374;
        let width = if op == 373 { 4 } else { 2 };
        for (dst, a, b, c) in [
            (0, 0, 2, 4),
            (127, 129, 128, 131),
            (128, 127, 129, 127),
            (256 - width, if mad { 255 } else { 254 }, 255, 256 - width),
        ] {
            let asm = format!(
                "{name} {}, {}{}, {}, {}",
                reg(dst, width),
                if mad { "vcc_lo, " } else { "" },
                reg(a, if mad { 1 } else { 2 }),
                reg(b, 1),
                reg(c, width)
            );
            let words = [
                0xd4000000 | op << 16 | (if mad { 106 << 8 } else { 0 }) | dst,
                (256 + a) | (256 + b) << 9 | (256 + c) << 18,
            ];
            let want: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let instruction = if mad {
                Instruction::Mad64 {
                    signed: op == 375,
                    dst: dst as u8,
                    src0: a as u8,
                    src1: b as u8,
                    src2: c as u8,
                }
            } else {
                Instruction::MultiwordSad {
                    opcode: op as u16,
                    dst: dst as u8,
                    src0: a as u8,
                    src1: b as u8,
                    src2: c as u8,
                }
            };
            rows.push((asm, want, instruction));
        }
    }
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
                .map(|byte| u8::from_str_radix(byte.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), rows.len());
    for (got, (asm, want, instruction)) in actual.iter().zip(rows) {
        assert_eq!(got, &want, "{asm}");
        let decoded = decode(Gfx1030, got).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].offset, 0);
        assert_eq!(decoded[0].byte_len, 8);
        assert_eq!(decoded[0].instruction, instruction, "{asm}");
        assert!(xenora_ref::decode(got).is_ok(), "{asm}");
    }
}
