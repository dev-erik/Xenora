// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../ref/tests/support/mask_completion.rs"]
mod cases;
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/mask-completion.bin");
#[test]
fn exactly_ten_llvm_fixture_forms() {
    let names = [
        "s_quadmask_b32",
        "s_quadmask_b64",
        "s_andn1_wrexec_b64",
        "s_andn2_wrexec_b64",
        "s_andn1_wrexec_b32",
        "s_andn2_wrexec_b32",
        "v_cndmask_b32_e32",
        "v_cndmask_b32_e64",
        "v_add_co_ci_u32_e32",
        "v_add_co_ci_u32_e64",
    ];
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 10);
    assert_eq!(xenora_ref::decode(FIXTURE).unwrap().len(), 10);
    for (i, d) in decoded.iter().enumerate() {
        assert_eq!(d.instruction.mnemonic(), names[i]);
    }
    for (i, op) in [44, 45, 57, 58, 70, 71].into_iter().enumerate() {
        assert_eq!(
            &FIXTURE[i * 4..i * 4 + 4],
            &cases::bytes(&[cases::sop(op, 20, 16)])
        );
    }
    for (i, (a, w)) in [(false, false), (false, true), (true, false), (true, true)]
        .into_iter()
        .enumerate()
    {
        let d = &decoded[i + 6];
        assert_eq!(
            &FIXTURE[d.offset..d.offset + usize::from(d.byte_len)],
            &cases::bytes(&cases::vector(a, w, 3, 1, 2))
        );
    }
}
#[test]
fn scalar_register_bounds_and_vector_fixed_operands() {
    for op in [44, 45, 57, 58, 70, 71] {
        let pair = matches!(op, 45 | 57 | 58);
        for (d, s) in (0..128).map(|d| (d, 16)).chain((0..256).map(|s| (20, s))) {
            let valid = (8..=105).contains(&d)
                && s <= 105
                && (!pair || d % 2 == 0 && s % 2 == 0 && d <= 104 && s <= 104);
            let code = cases::bytes(&[cases::sop(op, d, s), 0xbf810000]);
            assert_eq!(decode(Gfx1030, &code).is_ok(), valid, "{op} {d} {s}");
            assert_eq!(xenora_ref::decode(&code).is_ok(), valid, "ref {op} {d} {s}");
        }
    }
    for a in [false, true] {
        for wide in [false, true] {
            for r in [0, 1, 254, 255] {
                let code = cases::bytes(&cases::vector(a, wide, r, r, r));
                assert!(matches!(
                    decode(Gfx1030, &code).unwrap()[0].instruction,
                    Instruction::VectorMask { .. }
                ));
                assert!(xenora_ref::decode(&code).is_ok());
            }
            let canonical = cases::vector(a, wide, 3, 1, 2);
            let code = cases::bytes(&canonical);
            for cut in 1..code.len() {
                assert!(decode(Gfx1030, &code[..cut]).is_err());
                assert!(xenora_ref::decode(&code[..cut]).is_err());
            }
            let mut invalid = vec![];
            if wide {
                for bit in 8..16 {
                    let mut w = canonical.clone();
                    w[0] ^= 1 << bit;
                    invalid.push(w);
                }
                for bit in 27..32 {
                    let mut w = canonical.clone();
                    w[1] ^= 1 << bit;
                    invalid.push(w);
                }
                for src in [0, 105, 107, 126, 255, 256, 511] {
                    let mut w = canonical.clone();
                    w[1] = (w[1] & !(511 << 18)) | src << 18;
                    invalid.push(w);
                }
                for field in [0, 9] {
                    for src in [0, 106, 128, 249, 250, 255] {
                        let mut w = canonical.clone();
                        w[1] = (w[1] & !(511 << field)) | src << field;
                        invalid.push(w);
                    }
                }
            } else {
                for src in [0, 106, 128, 249, 250, 255] {
                    let mut w = canonical.clone();
                    w[0] = (w[0] & !511) | src;
                    invalid.push(w);
                }
            }
            for mut w in invalid {
                w.extend([0xbf810000, 0xbf810000]);
                let code = cases::bytes(&w);
                assert!(decode(Gfx1030, &code).is_err(), "{w:x?}");
                assert!(xenora_ref::decode(&code).is_err(), "ref {w:x?}");
            }
        }
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn llvm_reassembles_exact_fixture_in_both_waves() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    for wave64 in [false, true] {
        let source = include_str!("../../../fixtures/rdna2/mask-completion.s");
        let source = if wave64 {
            source.replace("vcc_lo", "vcc")
        } else {
            source.to_owned()
        };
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
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let text = String::from_utf8(result.stdout).unwrap();
        let got: Vec<u8> = text
            .lines()
            .filter_map(|l| l.split_once("; encoding: ["))
            .flat_map(|(_, s)| {
                s.trim_end_matches(']')
                    .split(',')
                    .map(|b| u8::from_str_radix(b.trim().trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        assert_eq!(got, FIXTURE);
    }
}
