// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, MemoryOp, MemorySpace, decode};
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch.bin");
// Independent AMD RDNA2 table: opcode, suffix, VGPR span, memory bytes.
const OPS: &[(u8, &str, u8, u8)] = &[
    (8, "load_ubyte", 1, 1),
    (9, "load_sbyte", 1, 1),
    (10, "load_ushort", 1, 2),
    (11, "load_sshort", 1, 2),
    (12, "load_dword", 1, 4),
    (13, "load_dwordx2", 2, 8),
    (14, "load_dwordx4", 4, 16),
    (15, "load_dwordx3", 3, 12),
    (24, "store_byte", 1, 1),
    (25, "store_byte_d16_hi", 1, 1),
    (26, "store_short", 1, 2),
    (27, "store_short_d16_hi", 1, 2),
    (28, "store_dword", 1, 4),
    (29, "store_dwordx2", 2, 8),
    (30, "store_dwordx4", 4, 16),
    (31, "store_dwordx3", 3, 12),
    (32, "load_ubyte_d16", 1, 1),
    (33, "load_ubyte_d16_hi", 1, 1),
    (34, "load_sbyte_d16", 1, 1),
    (35, "load_sbyte_d16_hi", 1, 1),
    (36, "load_short_d16", 1, 2),
    (37, "load_short_d16_hi", 1, 2),
];
fn space(seg: u8) -> MemorySpace {
    match seg {
        0 => MemorySpace::Flat,
        1 => MemorySpace::Scratch,
        2 => MemorySpace::Global,
        _ => panic!(),
    }
}
fn forms() -> impl Iterator<Item = (u8, u8, &'static str, u8, u8)> {
    [2, 0, 1].into_iter().flat_map(|s| {
        OPS.iter()
            .filter(move |x| s != 1 || x.0 <= 13)
            .map(move |&(o, n, w, b)| (s, o, n, w, b))
    })
}
fn raw(seg: u8, op: u8, address: u8, data: u8, offset: i16) -> Vec<u8> {
    let first = 0xdc000000
        | (u32::from(op) << 18)
        | (u32::from(seg) << 14)
        | (u32::from(offset as u16) & 4095);
    let second = 0x007d0000
        | u32::from(address)
        | (u32::from(data) << if (24..=31).contains(&op) { 8 } else { 24 });
    [first, second]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
fn assembly(seg: u8, name: &str, words: u8, a: u8, d: u8, offset: i16) -> String {
    let prefix = match seg {
        0 => "flat",
        1 => "scratch",
        2 => "global",
        _ => panic!(),
    };
    let addr = if seg == 1 {
        format!("v{a}")
    } else {
        format!("v[{}:{}]", a, u16::from(a) + 1)
    };
    let data = if words == 1 {
        format!("v{d}")
    } else {
        format!("v[{}:{}]", d, u16::from(d) + u16::from(words) - 1)
    };
    let operands = if name.starts_with("store") {
        format!("{addr}, {data}")
    } else {
        format!("{data}, {addr}")
    };
    format!(
        "{prefix}_{name} {operands}{}{}",
        if seg == 0 { "" } else { ", off" },
        if offset == 0 {
            String::new()
        } else {
            format!(" offset:{offset}")
        }
    )
}
#[test]
fn fixture_exact_fifty_identities_operands_and_metadata() {
    assert_eq!(FIXTURE.len(), 400);
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 50);
    for (i, (s, o, n, w, b)) in forms().enumerate() {
        let a = if s == 1 { 2 } else { 0 };
        assert_eq!(&FIXTURE[i * 8..i * 8 + 8], raw(s, o, a, 3, 0));
        assert_eq!(decoded[i].offset, i * 8);
        assert_eq!(decoded[i].byte_len, 8);
        assert_eq!(
            decoded[i].instruction.to_string(),
            assembly(s, n, w, a, 3, 0)
        );
        let Instruction::Memory {
            op,
            address,
            data,
            offset,
        } = decoded[i].instruction
        else {
            panic!()
        };
        assert_eq!(
            (op.space(), op.opcode(), address, data, offset),
            (space(s), o, a, 3, 0)
        );
        assert_eq!((op.words(), op.bytes()), (w, b));
        assert_eq!(op.is_store(), n.starts_with("store"));
        assert_eq!(op.is_d16(), n.contains("d16"));
        assert_eq!(op.high_half(), n.ends_with("_hi"));
        assert_eq!(op.signed(), n.contains("sbyte") || n.contains("sshort"));
        let name = op.mnemonic().to_uppercase();
        assert_eq!(
            xenora_decoder::SEMANTIC_FORMS
                .iter()
                .filter(|x| x.0 == name)
                .count(),
            1,
            "{name}"
        );
    }
    assert_eq!(xenora_decoder::SEMANTIC_FORMS.len(), 1405);
}
#[test]
fn exact_opcode_space_admission() {
    for s in 0..4 {
        for o in 0..128 {
            let expected = s != 3 && OPS.iter().any(|x| x.0 == o);
            let atomic = matches!(s, 0 | 2) && matches!(o, 48..=51 | 53..=61 | 80..=83);
            let addtid = s == 2 && matches!(o, 22 | 23);
            assert_eq!(
                decode(
                    Gfx1030,
                    &raw(
                        s,
                        o,
                        0,
                        if atomic || (addtid && o == 23) { 0 } else { 3 },
                        0
                    )
                )
                .is_ok(),
                expected || atomic || addtid,
                "seg{s} op{o}"
            );
            if s != 3 {
                assert_eq!(MemoryOp::from_opcode(space(s), o).is_some(), expected);
            }
        }
    }
}
#[test]
fn register_spans_offsets_and_truncation() {
    for (s, o, n, w, _) in forms() {
        let offsets: &[i16] = if s == 0 {
            &[0, 1, 2047]
        } else {
            &[-2048, -1, 0, 1, 2047]
        };
        for &offset in offsets {
            for a in [0, 1, 253, 254, 255] {
                for d in [0, 1, 252, 253, 254, 255] {
                    let bytes = raw(s, o, a, d, offset);
                    let result = decode(Gfx1030, &bytes);
                    let valid = (s == 1 || a < 255) && u16::from(d) + u16::from(w) <= 256;
                    assert_eq!(
                        result.is_ok(),
                        valid,
                        "seg{s} op{o} a{a} d{d} offset{offset}"
                    );
                    if valid {
                        let decoded = result.unwrap();
                        assert_eq!(
                            decoded[0].instruction.to_string(),
                            assembly(s, n, w, a, d, offset)
                        );
                        assert!(
                            matches!(decoded[0].instruction,Instruction::Memory{address,data,offset:x,..} if address==a&&data==d&&x==offset)
                        );
                    }
                }
            }
        }
        let bytes = raw(s, o, 0, 3, 0);
        for cut in 1..8 {
            assert!(decode(Gfx1030, &bytes[..cut]).is_err());
        }
        if s == 0 {
            for offset in [-2048, -1] {
                assert!(decode(Gfx1030, &raw(s, o, 0, 3, offset)).is_err());
            }
        }
    }
}
#[test]
fn rejects_every_modifier_reserved_bit_scalar_address_and_unused_operand() {
    for (s, o, _, _, _) in forms() {
        let base = raw(s, o, 0, 3, 0);
        for bit in [12, 13, 16, 17, 25, 55] {
            let mut bad = base.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err(), "seg{s} op{o} bit{bit}");
        }
        for scalar in 0..128u8 {
            if scalar != 125 {
                let mut bad = base.clone();
                bad[6] = scalar;
                assert!(
                    decode(Gfx1030, &bad).is_err(),
                    "seg{s} op{o} scalar{scalar}"
                );
            }
        }
        for unused in 1..=255u8 {
            let mut bad = base.clone();
            bad[if (24..=31).contains(&o) { 7 } else { 5 }] = unused;
            assert!(decode(Gfx1030, &bad).is_err());
        }
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn llvm_exact_fixture_and_boundaries_both_waves() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch.s").to_string();
    let mut expected = FIXTURE.to_vec();
    for (s, o, n, w, _) in forms() {
        let offsets: &[i16] = if s == 0 {
            &[0, 1, 2047]
        } else {
            &[-2048, -1, 0, 1, 2047]
        };
        for &offset in offsets {
            for a in [1, if s == 1 { 255 } else { 254 }] {
                let d = (256 - u16::from(w)) as u8;
                source += &format!("{}\n", assembly(s, n, w, a, d, offset));
                expected.extend(raw(s, o, a, d, offset));
            }
        }
    }
    for wave in [32, 64] {
        let mut child = Command::new(format!("{llvm}/llvm-mc"))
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
        child
            .stdin
            .take()
            .unwrap()
            .write_all(source.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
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
        assert_eq!(got, expected, "wave{wave}");
        assert_eq!(decode(Gfx1030, &got).unwrap().len(), expected.len() / 8);
        eprintln!(
            "wave{wave}: {} exact LLVM memory encodings",
            expected.len() / 8
        );
    }
}
