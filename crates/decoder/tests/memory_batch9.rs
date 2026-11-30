// SPDX-License-Identifier: GPL-3.0-or-later
//! Original field/layout checks; expected bytes do not use production metadata.
use xenora_decoder::{Architecture::Gfx1030, decode};
const CODES: [u8; 34] = [
    235, 236, 237, 238, 239, 64, 65, 68, 69, 70, 71, 72, 73, 76, 77, 78, 79, 80, 81, 84, 85, 86,
    87, 88, 89, 92, 93, 94, 95, 3, 4, 5, 10, 11,
];
const WORDS: [u8; 34] = [
    5, 4, 5, 5, 6, 2, 3, 3, 3, 4, 2, 3, 4, 4, 4, 5, 3, 3, 4, 4, 4, 5, 3, 4, 5, 5, 5, 6, 4, 1, 2, 2,
    1, 2,
];
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch9.bin");
fn raw(op: u8, a: u8, d: u8, r: u8, s: u8) -> Vec<u8> {
    let flags = if op < 12 {
        0x1100
    } else if op < 100 {
        0x108
    } else {
        0x100
    };
    [
        0xf0000000 | u32::from(op & 127) << 18 | u32::from(op >> 7) | flags,
        u32::from(a) | u32::from(d) << 8 | u32::from(r / 4) << 16 | u32::from(s / 4) << 21,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
#[test]
fn exact_fixture_identity_and_truncation() {
    assert_eq!(FIXTURE.len(), 34 * 8);
    for (i, op) in CODES.into_iter().enumerate() {
        let bytes = raw(op, 2, 12, 0, if op < 12 { 0 } else { 16 });
        assert_eq!(&FIXTURE[i * 8..i * 8 + 8], bytes);
        let decoded = decode(Gfx1030, &bytes).unwrap();
        assert_eq!(
            decoded[0].instruction.mnemonic().to_uppercase(),
            xenora_isa::meta::identify(&bytes).unwrap().form.name
        );
        for n in 1..8 {
            assert!(decode(Gfx1030, &bytes[..n]).is_err());
        }
    }
}
#[test]
fn consumed_address_and_result_spans() {
    for (op, words) in CODES.into_iter().zip(WORDS) {
        for a in [0, 1, 2, 249, 250, 251, 252, 253, 254, 255] {
            for d in [0, 1, 2, a, 252, 253, 254, 255] {
                let valid = u16::from(a) + u16::from(words) <= 256
                    && (!(64..=95).contains(&op) || d <= 252);
                assert_eq!(
                    decode(Gfx1030, &raw(op, a, d, 0, if op < 12 { 0 } else { 16 })).is_ok(),
                    valid,
                    "op{op} a{a} d{d}"
                );
            }
        }
    }
}
#[test]
fn modifiers_and_descriptors_reject() {
    for op in CODES {
        let bytes = raw(op, 2, 12, 0, if op < 12 { 0 } else { 16 });
        for bit in [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 25,
        ] {
            let mut bad = bytes.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err(), "op{op} bit{bit}");
        }
        for r in (0..=124).step_by(4) {
            assert_eq!(
                decode(Gfx1030, &raw(op, 2, 12, r, if op < 12 { 0 } else { 16 })).is_ok(),
                r <= 96 && r % 8 == 0
            );
        }
        for s in (0..=124).step_by(4) {
            assert_eq!(
                decode(Gfx1030, &raw(op, 2, 12, 0, s)).is_ok(),
                if op < 12 { s == 0 } else { s <= 100 }
            );
        }
        for bit in 26..32 {
            let mut bad = bytes.clone();
            bad[4 + bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err());
        }
    }
    for op in [
        66, 67, 74, 75, 82, 83, 90, 91, 112, 113, 115, 116, 118, 119, 121, 122,
    ] {
        assert!(
            decode(Gfx1030, &raw(op, 2, 12, 0, 0)).is_err(),
            "unsupported packed {op}"
        );
    }
}
#[test]
#[ignore = "requires native LLVM AMDGPU assembler"]
fn llvm_exact_fixture_and_boundary_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch9.s").to_owned();
    let mut expected = FIXTURE.to_vec();
    for (op, n) in CODES.into_iter().zip(WORDS) {
        let padded = if n > 4 { 8 } else { n };
        for (a, d, r, s) in [
            (0, 0, 0, 0),
            (
                256u16 - u16::from(padded),
                if (64..=95).contains(&op) { 252 } else { 255 },
                96,
                if op < 12 { 0 } else { 100 },
            ),
        ] {
            let bytes = raw(op, a as u8, d, r, s);
            source += &format!("{}\n", decode(Gfx1030, &bytes).unwrap()[0].instruction);
            expected.extend(bytes);
        }
    }
    for wave in [32, 64] {
        let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
        let mut child = Command::new(format!("{bin}/llvm-mc"))
            .args([
                "-triple=amdgcn-amd-amdhsa",
                "-mcpu=gfx1030",
                &format!("-mattr=+wavefrontsize{wave}"),
                "--show-encoding",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = source.clone();
        let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()).unwrap());
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let got: Vec<u8> = String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once("; encoding: ["))
            .flat_map(|(_, s)| {
                s.trim_end_matches(']')
                    .split(',')
                    .map(|b| u8::from_str_radix(b.trim().trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        assert_eq!(got, expected, "wave{wave}");
    }
    eprintln!("204 exact batch9 encodings checked against LLVM, 102 per wave mode");
}
