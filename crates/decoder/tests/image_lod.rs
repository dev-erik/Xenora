// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
#[test]
fn canonical_lod_bytes_and_spans() {
    for a in [0u32, 2, 254] {
        for d in [0u32, 2, 254] {
            for r in [0u32, 8, 96] {
                for s in [0u32, 8, 100] {
                    let b = bytes(&[0xf1800308, a | (d << 8) | ((r / 4) << 16) | ((s / 4) << 21)]);
                    let op = decode(Gfx1030, &b).expect("bounded IMAGE_GET_LOD must decode");
                    assert_eq!(op[0].instruction.mnemonic(), "image_get_lod");
                    for n in 1..8 {
                        assert!(decode(Gfx1030, &b[..n]).is_err());
                    }
                }
            }
        }
    }
}
#[test]
fn rejects_extensions_and_spans() {
    for bit in (1..18).chain(25..26) {
        assert!(
            decode(Gfx1030, &bytes(&[0xf1800308 ^ (1 << bit), 0x00401002])).is_err(),
            "bit{bit}"
        );
    }
    for b in [
        0x004010ff, 0x0040ff02, 0x00411002, 0x005a1002, 0x03401002, 0x04401002, 0x80401002,
    ] {
        assert!(decode(Gfx1030, &bytes(&[0xf1800308, b])).is_err(), "{b:x}");
    }
}
#[test]
#[ignore = "requires native LLVM assembler"]
fn llvm_lod_matrix() {
    use std::{
        fmt::Write as _,
        io::Write,
        process::{Command, Stdio},
    };
    let mut assembly = String::new();
    let mut expected = vec![];
    for a in [0u32, 2, 254] {
        for d in [0u32, 2, 254] {
            for r in [0u32, 8, 96] {
                for s in [0u32, 8, 100] {
                    writeln!(assembly,"image_get_lod v[{d}:{}], v[{a}:{}], s[{r}:{}], s[{s}:{}] dmask:0x3 dim:SQ_RSRC_IMG_2D",d+1,a+1,r+7,s+3).unwrap();
                    expected.extend(bytes(&[
                        0xf1800308,
                        a | (d << 8) | ((r / 4) << 16) | ((s / 4) << 21),
                    ]));
                }
            }
        }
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
        assert_eq!(decode(Gfx1030, &actual).unwrap().len(), 81);
    }
}
