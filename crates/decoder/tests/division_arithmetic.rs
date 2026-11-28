// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
fn code(op: u32, dst: u32, src: [u32; 3]) -> Vec<u8> {
    [
        0xd4000000 | op << 16 | if op <= 366 { 106 << 8 } else { 0 } | dst,
        src[0] | src[1] << 9 | src[2] << 18,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
#[test]
fn division_operands_modifiers_sdst_and_truncation() {
    for op in 365..=368 {
        let pair = matches!(op, 366 | 368);
        for selector in 0..512 {
            let src = if op <= 366 {
                [selector, selector, 261]
            } else {
                [selector, 259, 261]
            };
            assert_eq!(
                decode(Gfx1030, &code(op, 254, src)).is_ok(),
                selector >= 256 && (!pair || selector != 511)
            );
        }
        let src = if op <= 366 {
            [259, 259, 261]
        } else {
            [257, 259, 261]
        };
        assert_eq!(decode(Gfx1030, &code(op, 255, src)).is_ok(), !pair);
        let good = code(op, 4, src);
        for cut in 1..8 {
            assert!(decode(Gfx1030, &good[..cut]).is_err());
        }
        for bit in (8..16).chain(59..64) {
            let mut bad = good.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err());
        }
        if op <= 366 {
            assert!(decode(Gfx1030, &code(op, 4, [257, 259, 261])).is_err());
        }
    }
}

#[test]
#[ignore = "requires parent-coordinated native LLVM encoding validation"]
fn llvm_four_division_forms() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut rows = Vec::new();
    for (op, name) in [
        (365, "v_div_scale_f32"),
        (366, "v_div_scale_f64"),
        (367, "v_div_fmas_f32"),
        (368, "v_div_fmas_f64"),
    ] {
        for (dst, d, n) in [(4u32, 3u32, 5u32), (254, 254, 254), (127, 129, 131)] {
            let reg = |r: u32| {
                if matches!(op, 366 | 368) {
                    format!("v[{r}:{}]", r + 1)
                } else {
                    format!("v{r}")
                }
            };
            let flag = if op <= 366 { ", vcc" } else { "" };
            let asm = format!(
                "{name} {}{flag}, {}, {}, {}",
                reg(dst),
                reg(d),
                reg(d),
                reg(n)
            );
            rows.push((asm, code(op, dst, [d + 256, d + 256, n + 256]), name));
        }
    }
    // Wave64 spells the explicit mask destination vcc; encoding is shared.
    let mut child = Command::new(std::path::Path::new(&bin).join("llvm-mc"))
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
            "-mattr=+wavefrontsize64,-wavefrontsize32",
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
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let bytes: Vec<Vec<u8>> = text
        .lines()
        .filter_map(|l| l.split_once("; encoding: ["))
        .map(|(_, b)| {
            b.trim_end_matches(']')
                .split(',')
                .map(|v| u8::from_str_radix(v.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(bytes.len(), rows.len());
    for (got, (asm, want, name)) in bytes.iter().zip(rows) {
        assert_eq!(got, &want, "{asm}");
        assert_eq!(
            decode(Gfx1030, got).unwrap()[0].instruction.mnemonic(),
            name
        );
    }
}

#[test]
fn every_division_source_rejects_scalar_literal_and_pair_overflow() {
    for op in 365..=368 {
        for position in 0..3 {
            for selector in [0, 106, 128, 240, 249, 250, 255, 256, 510, 511] {
                let mut sources = [259, 259, 261];
                sources[position] = selector;
                let pair = matches!(op, 366 | 368);
                let supported = sources.iter().all(|&r| r >= 256 && (!pair || r < 511))
                    && (op >= 367 || sources[0] == sources[1] || sources[0] == sources[2]);
                assert_eq!(decode(Gfx1030, &code(op, 10, sources)).is_ok(), supported);
            }
        }
    }
}
