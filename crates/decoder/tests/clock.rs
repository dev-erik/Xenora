// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
#[test]
fn realtime_pairs_and_reserved_fields() {
    for dst in (0u32..=104).step_by(2) {
        let raw = bytes(&[0xf4940000 | (dst << 6), 0]);
        assert_eq!(
            decode(Gfx1030, &raw).unwrap()[0].instruction,
            Instruction::ScalarClock {
                realtime: true,
                dst: dst as u8
            }
        );
        for n in 1..8 {
            assert!(decode(Gfx1030, &raw[..n]).is_err());
        }
    }
    for dst in 0u32..128 {
        if dst % 2 != 0 || dst > 104 {
            assert!(decode(Gfx1030, &bytes(&[0xf4940000 | (dst << 6), 0])).is_err());
        }
    }
    for bit in (0..6).chain(13..18) {
        assert!(decode(Gfx1030, &bytes(&[0xf4940080 | (1 << bit), 0])).is_err());
    }
    for bit in 0..32 {
        assert!(decode(Gfx1030, &bytes(&[0xf4940080, 1 << bit])).is_err());
    }
    assert!(decode(Gfx1030, &bytes(&[0xf4900080, 0])).is_err()); // MEMTIME remains unsupported.
}
#[test]
#[ignore = "requires native LLVM assembler"]
fn llvm_realtime_matrix() {
    use std::{
        fmt::Write as _,
        io::Write,
        process::{Command, Stdio},
    };
    let mut assembly = String::new();
    let mut expected = vec![];
    for dst in (0u32..=104).step_by(2) {
        writeln!(assembly, "s_memrealtime s[{dst}:{}]", dst + 1).unwrap();
        expected.extend(bytes(&[0xf4940000 | (dst << 6), 0]));
    }
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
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
            .flat_map(|(_, s)| {
                s.split(']')
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|b| u8::from_str_radix(b.trim().trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        assert_eq!(actual, expected);
    }
}
