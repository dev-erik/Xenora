// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
#[path = "../../shader/tests/support/interpolation_e64.rs"]
mod cases;
#[test]
fn exact_fields_and_canonical_unused_bits() {
    for second in [false, true] {
        for dst in [0, 2, 255] {
            for coordinate in [0, 1, 255] {
                for attribute in [0, 31, 32] {
                    for component in 0..4 {
                        let bytes =
                            cases::instruction(second, true, dst, coordinate, attribute, component);
                        let decoded = decode(Gfx1030, &bytes).unwrap();
                        assert_eq!(decoded[0].byte_len, 8);
                        assert!(
                            matches!(decoded[0].instruction,Instruction::Interpolate{e64:true,dst:d,coordinate:c,attribute:a,component:k,..} if (d,c,a,k)==(dst,coordinate,attribute,component))
                        );
                    }
                }
            }
        }
    }
    for attr in 33..64 {
        assert!(decode(Gfx1030, &cases::instruction(false, true, 2, 0, attr, 0)).is_err());
    }
    let bytes = cases::instruction(false, true, 2, 0, 0, 0);
    for len in 1..8 {
        assert!(decode(Gfx1030, &bytes[..len]).is_err());
    }
    for (word, bits) in [(0, 0xff00u32), (1, !0x0001feffu32)] {
        for bit in 0..32 {
            if bits & (1 << bit) != 0 {
                let mut altered = bytes.clone();
                altered[word * 4 + bit / 8] ^= 1 << (bit % 8);
                assert!(decode(Gfx1030, &altered).is_err(), "word{word} bit{bit}");
            }
        }
    }
}
#[test]
#[ignore = "requires native ARM64 LLVM"]
fn llvm_exact_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut expected = vec![];
    let mut assembly = String::new();
    use std::fmt::Write as _;
    for second in [false, true] {
        for dst in [0, 2, 255] {
            for src in [0, 1, 255] {
                for attr in [0, 31, 32] {
                    for ch in 0..4 {
                        writeln!(
                            assembly,
                            "v_interp_p{}_f32_e64 v{dst}, v{src}, attr{attr}.{}",
                            if second { 2 } else { 1 },
                            ["x", "y", "z", "w"][ch as usize]
                        )
                        .unwrap();
                        expected.push(cases::instruction(second, true, dst, src, attr, ch));
                    }
                }
            }
        }
    }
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
        // The assembly is bounded below pipe capacity; output is read by wait_with_output.
        child
            .stdin
            .take()
            .unwrap()
            .write_all(assembly.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let out = String::from_utf8(out.stdout).unwrap();
        let actual: Vec<Vec<u8>> = out
            .lines()
            .filter_map(|line| line.split_once("encoding: ["))
            .map(|(_, tail)| {
                tail.split(']')
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|s| u8::from_str_radix(s.trim().trim_start_matches("0x"), 16).unwrap())
                    .collect()
            })
            .collect();
        assert_eq!(actual, expected);
    }
    assert_eq!(expected.len(), 216);
}
