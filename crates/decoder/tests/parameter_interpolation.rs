// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn matrix() -> (String, Vec<u8>) {
    use std::fmt::Write;
    let mut asm = String::new();
    let mut expected = vec![];
    for dst in [0u32, 2, 255] {
        for attr in [0u32, 32] {
            for component in 0..4 {
                let channel = ["x", "y", "z", "w"][component as usize];
                for (selector, name) in ["p10", "p20", "p0"].iter().enumerate() {
                    for e64 in [false, true] {
                        writeln!(
                            asm,
                            "v_interp_mov_f32_e{} v{dst}, {name}, attr{attr}.{channel}",
                            if e64 { 64 } else { 32 }
                        )
                        .unwrap();
                        expected.extend(if e64 {
                            bytes(&[
                                0xd6020000 | dst,
                                attr | (component << 6) | ((selector as u32) << 9) | (128 << 18),
                            ])
                        } else {
                            bytes(&[0xc8020000
                                | (dst << 18)
                                | (attr << 10)
                                | (component << 8)
                                | selector as u32])
                        });
                    }
                }
                for (op, name) in [(834, "p1ll"), (835, "p1lv"), (858, "p2")] {
                    for source in [0u32, 2, 255] {
                        for high in [false, true] {
                            writeln!(
                                asm,
                                "v_interp_{name}_f16 v{dst}, v{source}, attr{attr}.{channel}{}{}",
                                if op == 834 {
                                    String::new()
                                } else {
                                    format!(", v{dst}")
                                },
                                if high { " high" } else { "" }
                            )
                            .unwrap();
                            expected.extend(bytes(&[
                                0xd4000000 | (op << 16) | dst,
                                attr | (component << 6)
                                    | (u32::from(high) << 8)
                                    | ((256 + source) << 9)
                                    | ((if op == 834 { 128 } else { 256 + dst }) << 18),
                            ]));
                        }
                    }
                }
            }
        }
    }
    (asm, expected)
}
#[test]
fn field_matrix_and_modifier_rejections() {
    let (_, raw) = matrix();
    let decoded = decode(Gfx1030, &raw).unwrap();
    assert_eq!(decoded.len(), 576);
    for first in [0xd6020002u32, 0xd7420002, 0xd7430002, 0xd75a0002] {
        let second = if first == 0xd6020002 {
            128 << 18
        } else if first == 0xd7420002 {
            (256 << 9) | (128 << 18)
        } else {
            (256 << 9) | (258 << 18)
        };
        let raw = bytes(&[first, second]);
        assert!(decode(Gfx1030, &raw).is_ok());
        for n in 1..8 {
            assert!(decode(Gfx1030, &raw[..n]).is_err());
        }
        for bit in 8..16 {
            assert!(decode(Gfx1030, &bytes(&[first | (1 << bit), second])).is_err());
        }
        for bit in 27..32 {
            assert!(decode(Gfx1030, &bytes(&[first, second | (1 << bit)])).is_err());
        }
        assert!(decode(Gfx1030, &bytes(&[first, second | 63])).is_err());
    }
}
#[test]
#[ignore = "requires native LLVM assembler"]
fn llvm_parameter_encoding_matrix() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let (mut asm, mut expected) = matrix();
    asm.push_str(include_str!(
        "../../../fixtures/rdna2/parameter-interpolation.s"
    ));
    expected.extend_from_slice(include_bytes!(
        "../../../fixtures/rdna2/parameter-interpolation.bin"
    ));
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
            .write_all(asm.as_bytes())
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
#[test]
fn fixture_covers_five_forms_and_end() {
    let raw = include_bytes!("../../../fixtures/rdna2/parameter-interpolation.bin");
    let decoded = decode(Gfx1030, raw).unwrap();
    assert_eq!(decoded.len(), 6);
    assert_eq!(
        decoded
            .iter()
            .map(|x| x.instruction.mnemonic())
            .collect::<Vec<_>>(),
        [
            "v_interp_mov_f32_e32",
            "v_interp_mov_f32_e64",
            "v_interp_p1ll_f16",
            "v_interp_p1lv_f16",
            "v_interp_p2_f16",
            "s_endpgm"
        ]
    );
}
