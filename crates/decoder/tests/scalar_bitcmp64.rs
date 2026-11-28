// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
#[test]
fn aligned_pair_and_index_domains() {
    for op in [14, 15] {
        for a in 0..256 {
            for b in [0, 1, 104, 105, 106, 127, 128, 255] {
                let bytes = (0xbf000000u32 | op << 16 | b << 8 | a).to_le_bytes();
                assert_eq!(
                    decode(Gfx1030, &bytes).is_ok(),
                    a <= 104 && a % 2 == 0 && b <= 105
                );
            }
        }
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn exact_llvm_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut rows = Vec::new();
    for (op, name) in [(14, "s_bitcmp0_b64"), (15, "s_bitcmp1_b64")] {
        for (a, b) in [(0, 0), (8, 9), (52, 105), (104, 104)] {
            rows.push((
                format!("{name} s[{a}:{}], s{b}", a + 1),
                (0xbf000000u32 | op << 16 | b << 8 | a).to_le_bytes(),
            ));
        }
    }
    let mut child = Command::new(format!("{bin}/llvm-mc"))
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
                .map(|(s, _)| format!("{s}\n"))
                .collect::<String>()
                .as_bytes(),
        )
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
        .filter_map(|l| {
            l.split_once("encoding: [").map(|(_, r)| {
                r.split(']')
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|v| u8::from_str_radix(v.trim().trim_start_matches("0x"), 16).unwrap())
                    .collect()
            })
        })
        .collect();
    assert_eq!(actual.len(), rows.len());
    for (got, (name, want)) in actual.iter().zip(rows) {
        assert_eq!(got.as_slice(), want, "{name}");
    }
}
