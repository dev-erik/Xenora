// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn bytes(a: u32, b: u32) -> Vec<u8> {
    [a, b].into_iter().flat_map(u32::to_le_bytes).collect()
}
#[test]
fn six_gws_encodings_and_reserved_fields() {
    for op in 24..=29 {
        let source = if matches!(op, 25 | 27 | 29) { 255 } else { 0 };
        let a = 0xd8020000 | (op << 18) | 1;
        let decoded = decode(Gfx1030, &bytes(a, source)).unwrap();
        assert!(matches!(decoded[0].instruction, Instruction::Gws { .. }));
        for bad in [
            bytes(a ^ 0x20000, source),
            bytes(a | 0x10000, source),
            bytes(a | 64, source),
            bytes(a, source | 0x100),
        ] {
            assert!(decode(Gfx1030, &bad).is_err());
        }
        if source == 0 {
            assert!(decode(Gfx1030, &bytes(a, 1)).is_err());
        }
    }
}

#[test]
fn llvm_fixture_exact_words_and_data_source_extremes() {
    let fixture = include_bytes!("../../../fixtures/rdna2/gws.bin");
    let words = [
        0xd8620000u32,
        0,
        0xd8660000,
        255,
        0xd86a0000,
        0,
        0xd86e0000,
        3,
        0xd8720000,
        0,
        0xd8760001,
        2,
        0xbf8cc07f,
        0xbf810000,
    ];
    let expected: Vec<_> = words.iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(fixture.as_slice(), expected);
    let lines = decode(Gfx1030, fixture).unwrap();
    assert_eq!(lines.len(), 8);
    for opcode in [25, 27, 29] {
        for src in [0, 255] {
            let a = 0xd8020000 | (opcode << 18);
            let decoded = decode(Gfx1030, &bytes(a, src)).unwrap();
            assert!(
                matches!(decoded[0].instruction,Instruction::Gws{source:Some(r),..} if u32::from(r)==src)
            );
        }
    }
    for opcode in 24..=29 {
        let a = 0xd8020000 | (opcode << 18);
        let canonical = bytes(a, 0);
        for n in 0..8 {
            assert!(decode(Gfx1030, &canonical[..n]).is_err() || n == 0);
        }
        for bit in 8..32 {
            assert!(decode(Gfx1030, &bytes(a, 1 << bit)).is_err());
        }
    }
}

#[test]
#[ignore = "requires native LLVM"]
fn llvm_gws_encoding_matrix_both_wave_flags() {
    use std::{
        fmt::Write as _,
        io::Write as _,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut assembly = String::new();
    let mut expected = vec![];
    let mut cases = 0;
    for (op, name, has_source) in [
        (24, "ds_gws_sema_release_all", false),
        (25, "ds_gws_init", true),
        (26, "ds_gws_sema_v", false),
        (27, "ds_gws_sema_br", true),
        (28, "ds_gws_sema_p", false),
        (29, "ds_gws_barrier", true),
    ] {
        for resource in [0, 1, 63] {
            let sources: &[u32] = if has_source { &[0, 1, 254, 255] } else { &[0] };
            for &source in sources {
                if has_source {
                    writeln!(assembly, "{name} v{source} offset:{resource} gds").unwrap();
                } else {
                    writeln!(assembly, "{name} offset:{resource} gds").unwrap();
                }
                let encoded = bytes(0xd8020000 | (op << 18) | resource, source);
                let line = decode(Gfx1030, &encoded).unwrap();
                let Instruction::Gws {
                    op: decoded,
                    resource: rid,
                    source: src,
                } = line[0].instruction
                else {
                    panic!("not GWS")
                };
                assert_eq!(u32::from(decoded.opcode()), op);
                assert_eq!(u32::from(rid), resource);
                assert_eq!(src.map(u32::from), has_source.then_some(source));
                expected.extend(encoded);
                cases += 1;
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
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(assembly.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let actual: Vec<u8> = String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .filter_map(|line| line.split_once("encoding: ["))
            .flat_map(|(_, tail)| {
                tail.split(']')
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|v| u8::from_str_radix(v.trim().trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        assert_eq!(actual, expected, "{wave}");
    }
    assert_eq!(cases * 2, 90);
    eprintln!("90 live LLVM/independent-word/production-decoder comparisons");
}
