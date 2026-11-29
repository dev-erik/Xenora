// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/carry-completion.bin");
#[test]
fn all_seven_carry_forms_decode() {
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 7);
    assert_eq!(xenora_ref::decode(FIXTURE).unwrap().len(), 7);
    assert_eq!(
        decoded
            .iter()
            .map(|d| usize::from(d.byte_len))
            .collect::<Vec<_>>(),
        [4, 8, 4, 8, 8, 8, 8]
    );
}
#[path = "../../ref/tests/support/carry_completion.rs"]
mod cases;
#[test]
fn fixture_exact_names_opcodes_and_operands() {
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    let mut offset = 0;
    for (d, f) in decoded.iter().zip(cases::FORMS) {
        let mnemonic = f.name;
        assert_eq!(d.instruction.mnemonic(), mnemonic);
        let expected = cases::bytes(&cases::encoding(f, 3, 1, 2));
        assert_eq!(d.offset, offset);
        assert_eq!(&FIXTURE[offset..offset + expected.len()], expected);
        let suffix = if f.ci { ", vcc_lo" } else { "" };
        assert_eq!(
            d.instruction.to_string(),
            format!("{mnemonic} v3, vcc_lo, v1, v2{suffix}")
        );
        offset += expected.len();
    }
    assert_eq!(offset, FIXTURE.len());
}
#[test]
fn register_extremes_aliasing_and_truncations() {
    for f in cases::FORMS {
        for (d, a, b) in [
            (0, 0, 0),
            (255, 254, 253),
            (17, 17, 17),
            (1, 255, 1),
            (255, 1, 255),
        ] {
            let code = cases::bytes(&cases::encoding(f, d, a, b));
            let decoded = decode(Gfx1030, &code).unwrap();
            let mnemonic = f.name;
            let suffix = if f.ci { ", vcc_lo" } else { "" };
            assert_eq!(
                decoded[0].instruction.to_string(),
                format!("{mnemonic} v{d}, vcc_lo, v{a}, v{b}{suffix}")
            );
            assert!(xenora_ref::decode(&code).is_ok());
            for cut in 1..code.len() {
                assert!(decode(Gfx1030, &code[..cut]).is_err());
                assert!(xenora_ref::decode(&code[..cut]).is_err());
            }
        }
    }
}
#[test]
fn rejects_all_modifiers_noncanonical_masks_and_non_vgprs() {
    for f in cases::FORMS {
        let base = cases::encoding(f, 3, 1, 2);
        let mut bad = vec![];
        if f.wide {
            for bit in 8..16 {
                let mut w = base.clone();
                w[0] ^= 1 << bit;
                bad.push(w);
            }
            for bit in 27..32 {
                let mut w = base.clone();
                w[1] ^= 1 << bit;
                bad.push(w);
            }
            for src in 0..512 {
                if src == if f.ci { 106 } else { 128 } {
                    continue;
                }
                let mut w = base.clone();
                w[1] = (w[1] & !(511 << 18)) | (src << 18);
                bad.push(w);
            }
            for field in [0, 9] {
                for src in 0..256 {
                    let mut w = base.clone();
                    w[1] = (w[1] & !(511 << field)) | (src << field);
                    bad.push(w);
                }
            }
        } else {
            for src in 0..256 {
                let mut w = base.clone();
                w[0] = (w[0] & !511) | src;
                bad.push(w);
            }
        }
        for mut w in bad {
            // Valid trailing instructions prevent rejection of unrelated garbage
            // from disguising accidental admission of the mutated first form.
            w.extend([0xbf810000, 0xbf810000]);
            let code = cases::bytes(&w);
            assert!(decode(Gfx1030, &code).is_err(), "{} {w:x?}", f.name);
            assert!(xenora_ref::decode(&code).is_err(), "ref {} {w:x?}", f.name);
        }
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn llvm_exact_fixture_and_register_boundaries_in_both_waves() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    for wave64 in [false, true] {
        let mask = if wave64 { "vcc" } else { "vcc_lo" };
        let mut source =
            include_str!("../../../fixtures/rdna2/carry-completion.s").replace("vcc_lo", mask);
        let mut expected = FIXTURE.to_vec();
        for f in cases::FORMS {
            for (d, a, b) in [(255, 254, 253), (17, 17, 17), (1, 255, 1)] {
                let suffix = if f.ci {
                    format!(", {mask}")
                } else {
                    String::new()
                };
                source += &format!("{} v{d}, {mask}, v{a}, v{b}{suffix}\n", f.name);
                expected.extend(cases::bytes(&cases::encoding(f, d, a, b)));
            }
        }
        let mut child = Command::new(format!("{llvm}/llvm-mc"))
            .args([
                "-triple=amdgcn-amd-amdhsa",
                "-mcpu=gfx1030",
                if wave64 {
                    "-mattr=+wavefrontsize64"
                } else {
                    "-mattr=+wavefrontsize32"
                },
                "--show-encoding",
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
            .write_all(source.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout).unwrap();
        let got: Vec<u8> = text
            .lines()
            .filter_map(|l| l.split_once("; encoding: ["))
            .flat_map(|(_, s)| {
                s.trim_end_matches(']')
                    .split(',')
                    .map(|b| u8::from_str_radix(b.trim().trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        assert_eq!(got, expected, "wave64={wave64}");
    }
}
