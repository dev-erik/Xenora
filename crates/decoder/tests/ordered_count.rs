// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn bytes(a: u32, b: u32) -> Vec<u8> {
    [a, b].into_iter().flat_map(u32::to_le_bytes).collect()
}
#[test]
fn exact_operands_and_unused_fields() {
    for dst in [0, 2, 3, 8, 255] {
        for src in [0, 2, 3, 8, 255] {
            let b = bytes(0xd8fe0300, (dst << 24) | src);
            assert!(
                matches!(decode(Gfx1030,&b).unwrap()[0].instruction,Instruction::OrderedCount{dst:d,src:s,offset:768} if u32::from(d)==dst&&u32::from(s)==src)
            );
        }
    }
    for bit in [16, 17].into_iter().chain(40..56) {
        let word = 0x08000003d8fe0300u64 ^ (1 << bit);
        assert!(decode(Gfx1030, &word.to_le_bytes()).is_err(), "bit{bit}");
    }
    for n in 1..8 {
        assert!(decode(Gfx1030, &bytes(0xd8fe0300, 0x08000003)[..n]).is_err());
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn llvm_exact_ordered_count_matrix() {
    use std::{
        fmt::Write as _,
        io::Write as _,
        process::{Command, Stdio},
    };
    let mut assembly = String::new();
    let mut expected = vec![];
    for dst in [2, 3, 8, 255] {
        for src in [2, 3, 8, 255] {
            writeln!(assembly, "ds_ordered_count v{dst}, v{src} offset:768 gds").unwrap();
            expected.extend(bytes(0xd8fe0300, (dst << 24) | src));
        }
    }
    assembly.push_str(include_str!("../../../fixtures/rdna2/ordered-count.s"));
    expected.extend_from_slice(include_bytes!("../../../fixtures/rdna2/ordered-count.bin"));
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut child = Command::new(format!("{bin}/llvm-mc"))
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
            "-mattr=+wavefrontsize32",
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
        .write_all(assembly.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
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
    assert_eq!(actual.len(), 16 * 8 + 20);
}
