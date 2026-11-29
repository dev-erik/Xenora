// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, BufferMemoryOp, Instruction, decode};
type Form = (u8, &'static str, u8, u8);
// Opcode, name, transfer/result words, bytes accessed.
const NEW: &[Form] = &[
    (0, "buffer_load_format_x", 1, 4),
    (1, "buffer_load_format_xy", 2, 8),
    (2, "buffer_load_format_xyz", 3, 12),
    (3, "buffer_load_format_xyzw", 4, 16),
    (4, "buffer_store_format_x", 1, 4),
    (5, "buffer_store_format_xy", 2, 8),
    (6, "buffer_store_format_xyz", 3, 12),
    (7, "buffer_store_format_xyzw", 4, 16),
    (13, "buffer_load_dwordx2", 2, 8),
    (14, "buffer_load_dwordx4", 4, 16),
    (15, "buffer_load_dwordx3", 3, 12),
    (24, "buffer_store_byte", 1, 1),
    (25, "buffer_store_byte_d16_hi", 1, 1),
    (26, "buffer_store_short", 1, 2),
    (27, "buffer_store_short_d16_hi", 1, 2),
    (29, "buffer_store_dwordx2", 2, 8),
    (30, "buffer_store_dwordx4", 4, 16),
    (31, "buffer_store_dwordx3", 3, 12),
    (32, "buffer_load_ubyte_d16", 1, 1),
    (33, "buffer_load_ubyte_d16_hi", 1, 1),
    (34, "buffer_load_sbyte_d16", 1, 1),
    (35, "buffer_load_sbyte_d16_hi", 1, 1),
    (36, "buffer_load_short_d16", 1, 2),
    (37, "buffer_load_short_d16_hi", 1, 2),
    (48, "buffer_atomic_swap", 1, 4),
    (49, "buffer_atomic_cmpswap", 1, 4),
    (50, "buffer_atomic_add", 1, 4),
    (51, "buffer_atomic_sub", 1, 4),
    (53, "buffer_atomic_smin", 1, 4),
    (54, "buffer_atomic_umin", 1, 4),
    (55, "buffer_atomic_smax", 1, 4),
    (56, "buffer_atomic_umax", 1, 4),
    (57, "buffer_atomic_and", 1, 4),
    (58, "buffer_atomic_or", 1, 4),
    (59, "buffer_atomic_xor", 1, 4),
    (60, "buffer_atomic_inc", 1, 4),
    (61, "buffer_atomic_dec", 1, 4),
    (80, "buffer_atomic_swap_x2", 2, 8),
    (81, "buffer_atomic_cmpswap_x2", 2, 8),
    (82, "buffer_atomic_add_x2", 2, 8),
    (83, "buffer_atomic_sub_x2", 2, 8),
    (85, "buffer_atomic_smin_x2", 2, 8),
    (86, "buffer_atomic_umin_x2", 2, 8),
    (87, "buffer_atomic_smax_x2", 2, 8),
    (88, "buffer_atomic_umax_x2", 2, 8),
    (89, "buffer_atomic_and_x2", 2, 8),
    (90, "buffer_atomic_or_x2", 2, 8),
    (91, "buffer_atomic_xor_x2", 2, 8),
    (92, "buffer_atomic_inc_x2", 2, 8),
    (93, "buffer_atomic_dec_x2", 2, 8),
];
const OLD: &[Form] = &[
    (8, "buffer_load_ubyte", 1, 1),
    (9, "buffer_load_sbyte", 1, 1),
    (10, "buffer_load_ushort", 1, 2),
    (11, "buffer_load_sshort", 1, 2),
    (12, "buffer_load_dword", 1, 4),
    (28, "buffer_store_dword", 1, 4),
];
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch5.bin");
fn span(f: Form) -> u8 {
    f.2 * if matches!(f.0, 49 | 81) { 2 } else { 1 }
}
fn raw(o: u8, a: u8, d: u8, r: u8, off: u16, ret: bool) -> Vec<u8> {
    [
        0xe0001000 | (u32::from(o) << 18) | (u32::from(ret) << 14) | u32::from(off),
        0x80000000 | u32::from(a) | (u32::from(d) << 8) | (u32::from(r / 4) << 16),
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
fn asm(f: Form, a: u8, d: u8, r: u8, off: u16, ret: bool) -> String {
    let regs = if span(f) == 1 {
        format!("v{d}")
    } else {
        format!("v[{d}:{}]", u16::from(d) + u16::from(span(f)) - 1)
    };
    format!(
        "{} {regs}, v{a}, s[{r}:{}], 0 offen{}{}",
        f.1,
        u16::from(r) + 3,
        if off == 0 {
            String::new()
        } else {
            format!(" offset:{off}")
        },
        if ret { " glc" } else { "" }
    )
}
#[test]
fn fifty_fixture_forms_metadata_display_and_exact_bytes() {
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 50);
    let mut expected = vec![];
    for (i, &f) in NEW.iter().enumerate() {
        let r = if f.0 < 8 { (f.0 % 4) * 4 } else { 0 };
        let ret = f.0 >= 48;
        expected.extend(raw(f.0, 2, 3, r, 16, ret));
        assert_eq!(decoded[i].instruction.to_string(), asm(f, 2, 3, r, 16, ret));
        assert_eq!((decoded[i].offset, decoded[i].byte_len), (i * 8, 8));
        let m = xenora_isa::meta::identify(&FIXTURE[i * 8..]).unwrap();
        assert_eq!(m.form.name, f.1.to_uppercase());
        assert_eq!(
            xenora_decoder::SEMANTIC_FORMS
                .iter()
                .filter(|x| **x == (m.form.name, m.form.family))
                .count(),
            1
        );
    }
    assert_eq!(expected, FIXTURE);
}
#[test]
fn all_offen_spans_resources_offsets_and_flags() {
    for &f in NEW.iter().chain(OLD) {
        for ret in [false, true] {
            for a in [0, 2, 255] {
                for d in [0, 1, 3, 252, 253, 254, 255] {
                    for r in (0..128).step_by(4) {
                        for off in [0, 1, 63, 4095] {
                            let code = raw(f.0, a, d, r, off, ret);
                            let got = decode(Gfx1030, &code);
                            let valid = (!ret || f.0 >= 48)
                                && r <= 100
                                && u16::from(d) + u16::from(span(f)) <= 256;
                            assert_eq!(
                                got.is_ok(),
                                valid,
                                "op{} a{a} d{d} r{r} off{off} ret{ret}",
                                f.0
                            );
                            if valid {
                                let instruction = got.unwrap()[0].instruction;
                                let Instruction::BufferMemory {
                                    op,
                                    address,
                                    data,
                                    resource,
                                    offset,
                                    returning,
                                } = instruction
                                else {
                                    panic!()
                                };
                                assert_eq!(
                                    (op.opcode(), address, data, resource, offset, returning),
                                    (f.0, a, d, r, off, ret)
                                );
                                assert_eq!(instruction.to_string(), asm(f, a, d, r, off, ret));
                            }
                        }
                    }
                }
            }
        }
        let base = raw(f.0, 2, 3, 0, 0, false);
        for bit in [13, 15, 16, 17, 53, 54, 55] {
            let mut bad = base.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err(), "op{} bit{bit}", f.0);
        }
        // Removing OFFEN selects no VGPR address, never a supported mode.
        let mut bad = base.clone();
        bad[1] ^= 16;
        assert!(decode(Gfx1030, &bad).is_err());
        for soff in 0..=255 {
            let mut bad = base.clone();
            bad[7] = soff;
            assert_eq!(decode(Gfx1030, &bad).is_ok(), soff == 128);
        }
        for len in 1..8 {
            assert!(decode(Gfx1030, &base[..len]).is_err());
        }
        let mut stream = 0xbf8cc07fu32.to_le_bytes().to_vec();
        stream.extend(&base[..7]);
        assert_eq!(decode(Gfx1030, &stream).unwrap_err().offset, 4);
    }
}
#[test]
#[ignore = "requires native LLVM AMDGPU assembler"]
fn llvm_all_fifty_and_legacy_offen_both_wave_modes() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch5.s").to_string();
    let mut expected = FIXTURE.to_vec();
    for &f in NEW.iter().chain(OLD) {
        for ret in if f.0 >= 48 {
            vec![false, true]
        } else {
            vec![false]
        } {
            for (a, d, r) in [
                (0, 0, 0),
                (2, 3, 12),
                (255, 1, 100),
                (255, (256 - u16::from(span(f))) as u8, 100),
            ] {
                for off in [0, 1, 4095] {
                    source += &format!("{}\n", asm(f, a, d, r, off, ret));
                    expected.extend(raw(f.0, a, d, r, off, ret));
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
fn identity_domain_and_properties() {
    for opcode in 0..=255 {
        let expected = NEW.iter().chain(OLD).any(|f| f.0 == opcode)
            || matches!(opcode, 38 | 39 | 52 | 62..=64 | 94..=96 | 128..=135);
        assert_eq!(
            BufferMemoryOp::from_opcode(opcode).is_some(),
            expected,
            "opcode {opcode}"
        );
        assert_eq!(
            decode(Gfx1030, &raw(opcode, 2, 3, 0, 0, false)).is_ok(),
            expected,
            "opcode {opcode}"
        );
    }
    for &f in NEW.iter().chain(OLD) {
        let op = BufferMemoryOp::from_opcode(f.0).unwrap();
        assert_eq!(op.opcode(), f.0);
        assert_eq!(op.mnemonic(), f.1);
        assert_eq!(op.words(), f.2);
        assert_eq!(op.bytes(), f.3);
        assert_eq!(op.data_words(), span(f));
        assert_eq!(op.is_formatted(), f.1.contains("format"));
        assert_eq!(op.is_atomic(), f.1.contains("atomic"));
        assert_eq!(op.is_store(), f.1.contains("store"));
        assert_eq!(op.is_load(), f.1.contains("load"));
        assert_eq!(op.is_d16(), f.1.contains("d16"));
        assert_eq!(op.high_half(), f.1.ends_with("_hi"));
        assert_eq!(op.signed(), matches!(f.0, 9 | 11 | 34 | 35));
    }
}
#[test]
fn legacy_idxen_forms_remain_distinct_and_other_modes_fail() {
    for &f in NEW.iter().chain(OLD) {
        for mode in [0u32, 0x2000, 0x3000] {
            let mut code = raw(f.0, 0, 3, if f.0 == 28 { 4 } else { 0 }, 0, false);
            let first = u32::from_le_bytes(code[..4].try_into().unwrap());
            code[..4].copy_from_slice(&((first & !0x3000) | mode).to_le_bytes());
            let result = decode(Gfx1030, &code);
            let legacy = OLD.iter().any(|x| x.0 == f.0) && mode == 0x2000;
            assert_eq!(result.is_ok(), legacy, "op{} mode{mode:x}", f.0);
            if legacy {
                let ins = result.unwrap()[0].instruction;
                assert!(matches!(
                    ins,
                    Instruction::BufferLoadNarrow { .. }
                        | Instruction::BufferLoadDword { .. }
                        | Instruction::BufferStoreDword { .. }
                ));
                assert!(ins.to_string().ends_with("0 idxen"));
                code[0] |= 1;
                assert!(decode(Gfx1030, &code).is_err());
            }
        }
    }
}
