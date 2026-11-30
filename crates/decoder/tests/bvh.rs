// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn first(wide: bool) -> u32 {
    if wide { 0xf19c9f01 } else { 0xf1989f01 }
}
#[test]
fn spans_and_strict_fields() {
    for wide in [false, true] {
        let count = if wide { 12 } else { 11 };
        for address in [0u32, 2, 256 - count] {
            for data in [0u32, 2, 252] {
                for resource in [0u32, 4, 100] {
                    let a = first(wide);
                    let b = address | (data << 8) | ((resource / 4) << 16);
                    let raw = bytes(&[a, b]);
                    assert_eq!(
                        decode(Gfx1030, &raw).unwrap()[0].instruction,
                        Instruction::ImageBvh {
                            wide,
                            address: address as u8,
                            data: data as u8,
                            resource: resource as u8
                        }
                    );
                    for n in 1..8 {
                        assert!(decode(Gfx1030, &raw[..n]).is_err());
                    }
                }
            }
        }
    }
    for wide in [false, true] {
        for (a, b) in [
            (first(wide), 0x00ff),
            (first(wide), 253 << 8),
            (first(wide), 26 << 16),
        ] {
            assert!(decode(Gfx1030, &bytes(&[a, b])).is_err());
        }
        // Modifier/extension mutations, excluding opcode and encoding bits.
        for bit in (1..18).chain(25..26) {
            assert!(
                decode(Gfx1030, &bytes(&[first(wide) ^ (1 << bit), 0x1002])).is_err(),
                "first bit{bit}"
            );
        }
        for bit in 21..32 {
            assert!(
                decode(Gfx1030, &bytes(&[first(wide), 0x1002 | (1 << bit)])).is_err(),
                "second bit{bit}"
            );
        }
    }
}
#[test]
#[ignore = "requires native LLVM assembler"]
fn llvm_bvh_matrix() {
    use std::{
        fmt::Write as _,
        io::Write,
        process::{Command, Stdio},
    };
    let mut assembly = String::new();
    let mut expected = vec![];
    for wide in [false, true] {
        let count = if wide { 12 } else { 11 };
        for address in [0, 2, 256 - count] {
            for data in [0, 2, 252] {
                for resource in [0, 4, 100] {
                    writeln!(
                        assembly,
                        "image_bvh{}_intersect_ray v[{}:{}], v[{}:{}], s[{}:{}]",
                        if wide { "64" } else { "" },
                        data,
                        data + 3,
                        address,
                        address + count - 1,
                        resource,
                        resource + 3
                    )
                    .unwrap();
                    expected.extend(bytes(&[
                        first(wide),
                        address | (data << 8) | ((resource / 4) << 16),
                    ]));
                }
            }
        }
    }
    assembly.push_str(include_str!("../../../fixtures/rdna2/bvh.s"));
    expected.extend_from_slice(include_bytes!("../../../fixtures/rdna2/bvh.bin"));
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
