// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
#[allow(dead_code)]
#[path = "../../../fixtures/rdna2/normalized-packing-cases.rs"]
mod cases;
fn code(op: u32, wide: bool, dst: u32, sources: [u32; 3]) -> Vec<u8> {
    let words = if wide {
        vec![
            0xd4000000 | op << 16 | dst,
            sources[0] | sources[1] << 9 | sources[2] << 18,
        ]
    } else if cases::arity(op) == 1 {
        vec![0x7e000000 | dst << 17 | (op - 384) << 9 | sources[0]]
    } else {
        vec![(op - 256) << 25 | dst << 17 | (sources[1] - 256) << 9 | sources[0]]
    };
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}
#[test]
fn source_domains_lengths_and_modifiers() {
    for &(op, wide) in cases::FORMS {
        let arity = cases::arity(op);
        for dst in [0, 127, 128, 255] {
            let mut sources = [
                511,
                if arity >= 2 { 511 } else { 128 },
                if arity == 3 { 511 } else { 128 },
            ];
            for source in 0..512 {
                sources[0] = source;
                assert_eq!(
                    decode(Gfx1030, &code(op, wide, dst, sources)).is_ok(),
                    source >= 256,
                    "op={op}"
                );
            }
            sources[0] = 511;
            let bytes = code(op, wide, dst, sources);
            for cut in 1..bytes.len() {
                assert!(decode(Gfx1030, &bytes[..cut]).is_err());
            }
            if wide {
                for slot in 1..arity {
                    for source in 0..256 {
                        let mut changed = sources;
                        changed[slot] = source;
                        assert!(decode(Gfx1030, &code(op, true, dst, changed)).is_err());
                    }
                }
                for bit in (8..16).chain(59..64) {
                    let mut changed = bytes.clone();
                    changed[bit / 8] ^= 1 << (bit % 8);
                    assert!(decode(Gfx1030, &changed).is_err());
                }
                for slot in arity..3 {
                    let mut changed = sources;
                    changed[slot] = 256;
                    assert!(decode(Gfx1030, &code(op, true, dst, changed)).is_err());
                }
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
    for &(op, wide) in cases::FORMS {
        let index = cases::OPS.iter().position(|&x| x == op).unwrap();
        let n = cases::arity(op);
        for (dst, src) in [(0, 0), (127, 128), (128, 127), (255, 255)] {
            let mut args = format!("v{dst}, v{src}");
            for _ in 1..n {
                args.push_str(&format!(", v{src}"));
            }
            let suffix = if !cases::paired(op) {
                ""
            } else if wide {
                "_e64"
            } else {
                "_e32"
            };
            rows.push((
                format!("{}{suffix} {args}", cases::NAMES[index]),
                code(
                    op,
                    wide,
                    dst,
                    [
                        src + 256,
                        if n >= 2 { src + 256 } else { 128 },
                        if n == 3 { src + 256 } else { 128 },
                    ],
                ),
            ));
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
        .map(|(_, r)| {
            r.trim_end_matches(']')
                .split(',')
                .map(|x| u8::from_str_radix(x.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), rows.len());
    for (got, (_, want)) in actual.iter().zip(rows) {
        assert_eq!(got, &want);
    }
}
