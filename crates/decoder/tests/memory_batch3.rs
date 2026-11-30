// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{
    Architecture::Gfx1030, AtomicMemoryOp, Instruction, LocalMemoryOp, MemorySpace, decode,
};
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch3.bin");
const DS: &[(u8, &str)] = &[
    (0, "ds_add_u32"),
    (1, "ds_sub_u32"),
    (2, "ds_rsub_u32"),
    (3, "ds_inc_u32"),
    (4, "ds_dec_u32"),
    (5, "ds_min_i32"),
    (6, "ds_max_i32"),
    (7, "ds_min_u32"),
    (8, "ds_max_u32"),
    (9, "ds_and_b32"),
    (10, "ds_or_b32"),
    (11, "ds_xor_b32"),
    (12, "ds_mskor_b32"),
    (13, "ds_write_b32"),
    (32, "ds_add_rtn_u32"),
    (33, "ds_sub_rtn_u32"),
    (34, "ds_rsub_rtn_u32"),
    (35, "ds_inc_rtn_u32"),
    (36, "ds_dec_rtn_u32"),
    (37, "ds_min_rtn_i32"),
    (38, "ds_max_rtn_i32"),
    (39, "ds_min_rtn_u32"),
    (40, "ds_max_rtn_u32"),
    (41, "ds_and_rtn_b32"),
    (42, "ds_or_rtn_b32"),
    (43, "ds_xor_rtn_b32"),
    (44, "ds_mskor_rtn_b32"),
    (54, "ds_read_b32"),
    (57, "ds_read_i8"),
    (58, "ds_read_u8"),
    (59, "ds_read_i16"),
    (60, "ds_read_u16"),
];
const ATOMS: &[&str] = &[
    "smin", "umin", "smax", "umax", "and", "or", "xor", "inc", "dec",
];
fn raw(first: u32, second: u32) -> Vec<u8> {
    [first, second]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
fn ds_raw(o: u8, a: u8, d: u8, d1: u8, dst: u8, offset: u8) -> Vec<u8> {
    raw(
        0xd8000000 | (u32::from(o) << 18) | u32::from(offset),
        u32::from(a) | (u32::from(d) << 8) | (u32::from(d1) << 16) | (u32::from(dst) << 24),
    )
}
fn ds_asm(o: u8, name: &str, a: u8, d: u8, d1: u8, dst: u8, offset: u8) -> String {
    format!(
        "{name}{} v{a}{}{}{}",
        if o >= 32 {
            format!(" v{dst},")
        } else {
            String::new()
        },
        if o < 54 {
            format!(", v{d}")
        } else {
            String::new()
        },
        if matches!(o, 12 | 44) {
            format!(", v{d1}")
        } else {
            String::new()
        },
        if offset != 0 {
            format!(" offset:{offset}")
        } else {
            String::new()
        }
    )
}
#[test]
fn all_fifty_fixture_forms() {
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 50);
    let asm: Vec<_> = include_str!("../../../fixtures/rdna2/memory-batch3.s")
        .lines()
        .filter(|l| l.starts_with("global_") || l.starts_with("flat_") || l.starts_with("ds_"))
        .collect();
    for (i, (d, expected)) in decoded.iter().zip(asm).enumerate() {
        assert_eq!(d.offset, i * 8);
        assert_eq!(d.byte_len, 8);
        let identified = xenora_isa::meta::identify(&FIXTURE[i * 8..]).unwrap();
        assert!(
            xenora_decoder::SEMANTIC_FORMS
                .contains(&(identified.form.name, identified.form.family))
        );
        assert_eq!(d.instruction.to_string(), expected);
        assert_eq!(
            xenora_decoder::SEMANTIC_FORMS
                .iter()
                .filter(|f| f.0 == d.instruction.mnemonic().to_uppercase())
                .count(),
            1
        );
    }
}
#[test]
fn raw_ds_boundaries_and_canonical_fields() {
    for &(o, n) in DS {
        for v in [0, 1, 2, 3, 254, 255] {
            for offset in [0, 1, 63, 64, 255] {
                let d = if o < 54 { v } else { 0 };
                let d1 = if matches!(o, 12 | 44) { v } else { 0 };
                let dst = if o >= 32 { v } else { 0 };
                let bytes = ds_raw(o, v, d, d1, dst, offset);
                let decoded = decode(Gfx1030, &bytes).unwrap();
                let Instruction::LocalMemory {
                    op,
                    address,
                    data,
                    data1,
                    dst: got,
                    offset: off,
                } = decoded[0].instruction
                else {
                    panic!()
                };
                assert_eq!(
                    (op.opcode(), address, data, data1, got, off),
                    (
                        o,
                        v,
                        d,
                        d1,
                        if o >= 32 { Some(dst) } else { None },
                        u16::from(offset)
                    )
                );
                assert_eq!(
                    decoded[0].instruction.to_string(),
                    ds_asm(o, n, v, d, d1, dst, offset)
                );
            }
        }
        let base = ds_raw(
            o,
            2,
            if o < 54 { 3 } else { 0 },
            if matches!(o, 12 | 44) { 4 } else { 0 },
            if o >= 32 { 9 } else { 0 },
            0,
        );
        let mut forbidden: Vec<usize> = (8..18).collect();
        if o >= 54 {
            forbidden.extend(40..48);
        }
        if !matches!(o, 12 | 44) {
            forbidden.extend(48..56);
        }
        if o < 32 {
            forbidden.extend(56..64);
        }
        for bit in forbidden {
            let mut bad = base.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err(), "{n} bit{bit}");
        }
        for len in 1..8 {
            assert!(decode(Gfx1030, &base[..len]).is_err());
        }
    }
}
#[test]
fn raw_wide_atomic_modes_and_spans() {
    for seg in [0u32, 2] {
        for (i, n) in ATOMS.iter().enumerate() {
            for ret in [false, true] {
                for v in [0u8, 1, 3, 254, 255] {
                    let first =
                        0xdc000000 | ((85 + i as u32) << 18) | (seg << 14) | (u32::from(ret) << 16);
                    let second = 0x007d0000
                        | u32::from(v)
                        | (u32::from(v) << 8)
                        | (if ret { u32::from(v) << 24 } else { 0 });
                    let bytes = raw(first, second);
                    let result = decode(Gfx1030, &bytes);
                    assert_eq!(result.is_ok(), v < 255, "seg{seg} {n} {v} ret{ret}");
                    if v < 255 {
                        for bit in [12, 13, 17, 25, 55] {
                            let mut bad = bytes.clone();
                            bad[bit / 8] ^= 1 << (bit % 8);
                            assert!(decode(Gfx1030, &bad).is_err());
                        }
                        if !ret {
                            assert!(decode(Gfx1030, &raw(first, second | (1 << 24))).is_err());
                        }
                        for len in 1..8 {
                            assert!(decode(Gfx1030, &bytes[..len]).is_err());
                        }
                    }
                }
            }
        }
    }
}
#[test]
#[ignore = "requires native LLVM AMDGPU assembler"]
fn llvm_all_fifty_and_ds_boundaries() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch3.s").to_string();
    let mut expected = FIXTURE.to_vec();
    for &(o, n) in DS {
        for v in [0, 1, 255] {
            for offset in [0, 1, 255] {
                let d = if o < 54 { v } else { 0 };
                let d1 = if matches!(o, 12 | 44) { v } else { 0 };
                let dst = if o >= 32 { v } else { 0 };
                source += &format!("{}\n", ds_asm(o, n, v, d, d1, dst, offset));
                expected.extend(ds_raw(o, v, d, d1, dst, offset));
            }
        }
    }
    for seg in [0u32, 2] {
        for (i, n) in ATOMS.iter().enumerate() {
            for ret in [false, true] {
                for (a, d, dst) in [(0u8, 3u8, 9u8), (1, 1, 1), (254, 254, 254)] {
                    for offset in if seg == 0 {
                        vec![0i16, 1, 2047]
                    } else {
                        vec![-2048, -1, 0, 1, 2047]
                    } {
                        let prefix = if seg == 0 { "flat" } else { "global" };
                        let text = format!(
                            "{prefix}_atomic_{n}_x2{} v[{a}:{}], v[{d}:{}]{}{}{}",
                            if ret {
                                format!(" v[{dst}:{}],", u16::from(dst) + 1)
                            } else {
                                String::new()
                            },
                            u16::from(a) + 1,
                            u16::from(d) + 1,
                            if seg == 2 { ", off" } else { "" },
                            if offset != 0 {
                                format!(" offset:{offset}")
                            } else {
                                String::new()
                            },
                            if ret { " glc" } else { "" }
                        );
                        let bytes = raw(
                            0xdc000000
                                | ((85 + i as u32) << 18)
                                | (seg << 14)
                                | (u32::from(ret) << 16)
                                | (u32::from(offset as u16) & 4095),
                            0x007d0000
                                | u32::from(a)
                                | (u32::from(d) << 8)
                                | if ret { u32::from(dst) << 24 } else { 0 },
                        );
                        let decoded = decode(Gfx1030, &bytes).unwrap();
                        assert_eq!(decoded[0].instruction.to_string(), text);
                        let Instruction::AtomicMemory {
                            op,
                            address,
                            data,
                            dst: got,
                            offset: off,
                        } = decoded[0].instruction
                        else {
                            panic!()
                        };
                        assert_eq!(
                            (
                                op.opcode(),
                                op.words(),
                                op.data_words(),
                                address,
                                data,
                                got,
                                off
                            ),
                            (
                                85 + i as u8,
                                2,
                                2,
                                a,
                                d,
                                if ret { Some(dst) } else { None },
                                offset
                            )
                        );
                        source += &format!("{text}\n");
                        expected.extend(bytes);
                    }
                }
            }
        }
    }
    for wave in [32, 64] {
        let llvm =
            std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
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
        let text = String::from_utf8(out.stdout).unwrap();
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
        eprintln!("wave{wave}: {} exact LLVM encodings", got.len() / 8);
    }
}

#[test]
fn validated_identity_domains_and_properties() {
    for code in 0..=255 {
        let local = LocalMemoryOp::from_opcode(code);
        assert_eq!(
            local.is_some(),
            DS.iter().any(|f| f.0 == code)
                || matches!(
                    code,
                    15 | 17..=21 | 47 | 49..=52 | 56 | 79 | 81..=83 | 85 | 111 | 113..=115 | 120 | 222 | 223 | 254 | 255
                )
                || matches!(code,14 | 16 | 30 | 31 | 45 | 46 | 48 | 55 | 64..=78 | 80 | 96..=110 | 112 | 118 | 119 | 160..=167),
            "DS {code}"
        );
        if let Some(op) = local.filter(|_| DS.iter().any(|f| f.0 == code)) {
            let name = DS.iter().find(|f| f.0 == code).unwrap().1;
            assert_eq!(op.mnemonic(), name);
            assert_eq!(
                op.bytes(),
                if name.ends_with("i8") || name.ends_with("u8") {
                    1
                } else if name.ends_with("i16") || name.ends_with("u16") {
                    2
                } else {
                    4
                }
            );
            assert_eq!(op.is_read(), name.contains("read"));
            assert_eq!(op.is_write(), !name.contains("read"));
            assert_eq!(op.returns(), name.contains("read") || name.contains("rtn"));
            assert_eq!(op.uses_data1(), name.contains("mskor"));
        }
        for space in [MemorySpace::Global, MemorySpace::Flat, MemorySpace::Scratch] {
            let expected = (space != MemorySpace::Scratch
                && matches!(code,48..=51|53..=64|80..=83|85..=96))
                || (space == MemorySpace::Global && code == 52);
            assert_eq!(AtomicMemoryOp::from_opcode(space, code).is_some(), expected);
        }
    }
}
#[test]
fn wide_atomic_independent_invalid_spans_segments_and_offsets() {
    for code in 85..=93 {
        for seg in [0u32, 2] {
            let first = 0xdc000000 | (code << 18) | (seg << 14) | (1 << 16);
            for (a, d, dst) in [(255, 3, 9), (0, 255, 9), (0, 3, 255)] {
                assert!(
                    decode(
                        Gfx1030,
                        &raw(first, 0x007d0000 | a | (d << 8) | (dst << 24))
                    )
                    .is_err()
                );
            }
            for scalar in 0..128 {
                if scalar != 125 {
                    assert!(
                        decode(Gfx1030, &raw(first, (scalar << 16) | (3 << 8) | (9 << 24)))
                            .is_err()
                    );
                }
            }
            if seg == 0 {
                assert!(decode(Gfx1030, &raw(first | 2048, 0x097d0300)).is_err());
            }
        }
        for seg in [1u32, 3] {
            assert!(
                decode(
                    Gfx1030,
                    &raw(0xdc000000 | (code << 18) | (seg << 14), 0x007d0300)
                )
                .is_err()
            );
        }
    }
    // LDS consume is now admitted by the dedicated shared compiler; GDS remains excluded.
    assert!(decode(Gfx1030, &raw(0xd8000000 | (61 << 18), 0)).is_ok());
    assert!(decode(Gfx1030, &raw(0xd8000000 | (61 << 18) | (1 << 16), 0)).is_err());
}
