// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
#[test]
fn shared_fields_and_reserved_bits() {
    for consume in [false, true] {
        for offset in [0u16, 4, 60, 65535] {
            for dst in [0u8, 2, 3, 255] {
                let a = if consume { 0xd8f40000 } else { 0xd8f80000 } | u32::from(offset);
                let b = u32::from(dst) << 24;
                let decoded = decode(Gfx1030, &bytes(&[a, b])).unwrap();
                assert_eq!(
                    decoded[0].instruction,
                    Instruction::SharedCounter {
                        consume,
                        dst,
                        offset
                    }
                );
                for len in 1..8 {
                    assert!(decode(Gfx1030, &bytes(&[a, b])[..len]).is_err());
                }
                for bit in 16..18 {
                    assert!(decode(Gfx1030, &bytes(&[a | (1 << bit), b])).is_err());
                }
                for bit in 0..24 {
                    assert!(decode(Gfx1030, &bytes(&[a, b | (1 << bit)])).is_err());
                }
            }
        }
    }
    assert_eq!(
        decode(Gfx1030, &bytes(&[0xbf8a0000])).unwrap()[0].instruction,
        Instruction::WorkgroupBarrier
    );
    for bit in 0..16 {
        assert!(decode(Gfx1030, &bytes(&[0xbf8a0000 | (1 << bit)])).is_err());
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn llvm_shared_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut assembly = String::new();
    let mut expected = vec![];
    use std::fmt::Write as _;
    for op in [61u32, 62] {
        for dst in [0, 2, 3, 255] {
            for offset in [0, 4, 60, 65535] {
                writeln!(
                    assembly,
                    "{} v{dst} offset:{offset}",
                    if op == 61 { "ds_consume" } else { "ds_append" }
                )
                .unwrap();
                expected.extend(bytes(&[0xd8000000 | (op << 18) | offset, dst << 24]));
            }
        }
    }
    assembly.push_str("s_barrier\n");
    expected.extend(bytes(&[0xbf8a0000]));
    for wave in ["+wavefrontsize32", "+wavefrontsize64"] {
        let mut child = Command::new(format!("{llvm}/llvm-mc"))
            .args([
                "-triple=amdgcn-amd-amdhsa",
                "-mcpu=gfx1030",
                "-show-encoding",
                "-mattr",
                wave,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(assembly.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let actual: Vec<u8> = String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once("encoding: ["))
            .flat_map(|(_, tail)| {
                tail.split(']')
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|s| u8::from_str_radix(s.trim().trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        assert_eq!(actual, expected);
    }
}
