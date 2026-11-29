// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, LocalMemoryOp, decode};
// opcode, mnemonic, bytes per access, words per element, read, dual, returns, DATA1.
type Form = (u8, &'static str, u8, u8, bool, bool, bool, bool);
const OPS: &[Form] = &[
    (14, "ds_write2_b32", 4, 1, false, true, false, true),
    (16, "ds_cmpst_b32", 4, 1, false, false, false, true),
    (30, "ds_write_b8", 1, 1, false, false, false, false),
    (31, "ds_write_b16", 2, 1, false, false, false, false),
    (45, "ds_wrxchg_rtn_b32", 4, 1, false, false, true, false),
    (46, "ds_wrxchg2_rtn_b32", 4, 1, false, true, true, true),
    (48, "ds_cmpst_rtn_b32", 4, 1, false, false, true, true),
    (55, "ds_read2_b32", 4, 1, true, true, true, false),
    (64, "ds_add_u64", 8, 2, false, false, false, false),
    (65, "ds_sub_u64", 8, 2, false, false, false, false),
    (66, "ds_rsub_u64", 8, 2, false, false, false, false),
    (67, "ds_inc_u64", 8, 2, false, false, false, false),
    (68, "ds_dec_u64", 8, 2, false, false, false, false),
    (69, "ds_min_i64", 8, 2, false, false, false, false),
    (70, "ds_max_i64", 8, 2, false, false, false, false),
    (71, "ds_min_u64", 8, 2, false, false, false, false),
    (72, "ds_max_u64", 8, 2, false, false, false, false),
    (73, "ds_and_b64", 8, 2, false, false, false, false),
    (74, "ds_or_b64", 8, 2, false, false, false, false),
    (75, "ds_xor_b64", 8, 2, false, false, false, false),
    (76, "ds_mskor_b64", 8, 2, false, false, false, true),
    (77, "ds_write_b64", 8, 2, false, false, false, false),
    (78, "ds_write2_b64", 8, 2, false, true, false, true),
    (80, "ds_cmpst_b64", 8, 2, false, false, false, true),
    (96, "ds_add_rtn_u64", 8, 2, false, false, true, false),
    (97, "ds_sub_rtn_u64", 8, 2, false, false, true, false),
    (98, "ds_rsub_rtn_u64", 8, 2, false, false, true, false),
    (99, "ds_inc_rtn_u64", 8, 2, false, false, true, false),
    (100, "ds_dec_rtn_u64", 8, 2, false, false, true, false),
    (101, "ds_min_rtn_i64", 8, 2, false, false, true, false),
    (102, "ds_max_rtn_i64", 8, 2, false, false, true, false),
    (103, "ds_min_rtn_u64", 8, 2, false, false, true, false),
    (104, "ds_max_rtn_u64", 8, 2, false, false, true, false),
    (105, "ds_and_rtn_b64", 8, 2, false, false, true, false),
    (106, "ds_or_rtn_b64", 8, 2, false, false, true, false),
    (107, "ds_xor_rtn_b64", 8, 2, false, false, true, false),
    (108, "ds_mskor_rtn_b64", 8, 2, false, false, true, true),
    (109, "ds_wrxchg_rtn_b64", 8, 2, false, false, true, false),
    (110, "ds_wrxchg2_rtn_b64", 8, 2, false, true, true, true),
    (112, "ds_cmpst_rtn_b64", 8, 2, false, false, true, true),
    (118, "ds_read_b64", 8, 2, true, false, true, false),
    (119, "ds_read2_b64", 8, 2, true, true, true, false),
    (160, "ds_write_b8_d16_hi", 1, 1, false, false, false, false),
    (161, "ds_write_b16_d16_hi", 2, 1, false, false, false, false),
    (162, "ds_read_u8_d16", 1, 1, true, false, true, false),
    (163, "ds_read_u8_d16_hi", 1, 1, true, false, true, false),
    (164, "ds_read_i8_d16", 1, 1, true, false, true, false),
    (165, "ds_read_i8_d16_hi", 1, 1, true, false, true, false),
    (166, "ds_read_u16_d16", 2, 1, true, false, true, false),
    (167, "ds_read_u16_d16_hi", 2, 1, true, false, true, false),
];
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch4.bin");
fn raw(o: u8, a: u8, d: u8, d1: u8, dst: u8, off: u16) -> Vec<u8> {
    [
        0xd8000000 | (u32::from(o) << 18) | u32::from(off),
        u32::from(a) | (u32::from(d) << 8) | (u32::from(d1) << 16) | (u32::from(dst) << 24),
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
fn regs(v: u8, w: u8) -> String {
    if w == 1 {
        format!("v{v}")
    } else {
        format!("v[{v}:{}]", u16::from(v) + u16::from(w) - 1)
    }
}
fn assembly(f: Form, a: u8, d: u8, d1: u8, dst: u8, off: u16) -> String {
    let (_, n, _, w, read, dual, ret, two) = f;
    let mut args = vec![];
    if ret {
        args.push(regs(dst, w * if dual { 2 } else { 1 }));
    }
    args.push(format!("v{a}"));
    if !read {
        args.push(regs(d, w));
    }
    if two {
        args.push(regs(d1, w));
    }
    let mut s = format!("{n} {}", args.join(", "));
    if dual {
        if off & 255 != 0 {
            s += &format!(" offset0:{}", off & 255);
        }
        if off >> 8 != 0 {
            s += &format!(" offset1:{}", off >> 8);
        }
    } else if off != 0 {
        s += &format!(" offset:{off}");
    }
    s
}
#[test]
fn fixture_all_fifty_metadata_display_and_raw_bytes() {
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 50);
    let mut bytes = vec![];
    for (i, &f) in OPS.iter().enumerate() {
        let (o, _, _, _, read, dual, ret, two) = f;
        let off = if dual { 0x0701 } else { 4 };
        bytes.extend(raw(
            o,
            2,
            if read { 0 } else { 3 },
            if two { 5 } else { 0 },
            if ret { 9 } else { 0 },
            off,
        ));
        let ins = &decoded[i];
        assert_eq!((ins.offset, ins.byte_len), (i * 8, 8));
        assert_eq!(ins.instruction.to_string(), assembly(f, 2, 3, 5, 9, off));
        let meta = xenora_isa::meta::identify(&FIXTURE[i * 8..]).unwrap();
        assert_eq!(meta.form.name, ins.instruction.mnemonic().to_uppercase());
        assert!(xenora_decoder::SEMANTIC_FORMS.contains(&(meta.form.name, meta.form.family)));
    }
    assert_eq!(bytes, FIXTURE);
}
#[test]
fn operand_spans_canonical_fields_and_truncation() {
    for &f in OPS {
        let (o, _, _, w, read, dual, ret, two) = f;
        for (a, d, d1, dst) in [
            (0u8, 0u8, 0u8, 0u8),
            (255, 1, 3, 1),
            (2, 254, 254, 252),
            (2, 255, 3, 9),
            (2, 3, 255, 9),
            (2, 3, 5, 253),
            (2, 3, 5, 254),
            (2, 3, 5, 255),
        ] {
            let (d, d1, dst) = (
                if read { 0 } else { d },
                if two { d1 } else { 0 },
                if ret { dst } else { 0 },
            );
            let good = (read || u16::from(d) + u16::from(w) <= 256)
                && (!two || u16::from(d1) + u16::from(w) <= 256)
                && (!ret || u16::from(dst) + u16::from(w) * if dual { 2 } else { 1 } <= 256);
            for off in if dual {
                vec![0, 1, 0x100, 0x0101, 0x0701, 0xff00, 0x00ff, 0xffff]
            } else {
                vec![0, 1, 255]
            } {
                let bytes = raw(o, a, d, d1, dst, off);
                let result = decode(Gfx1030, &bytes);
                assert_eq!(result.is_ok(), good, "op{o} {a}/{d}/{d1}/{dst} off{off}");
                if good {
                    let instruction = result.unwrap()[0].instruction;
                    let Instruction::LocalMemory {
                        op,
                        address,
                        data,
                        data1,
                        dst: got,
                        offset,
                    } = instruction
                    else {
                        panic!()
                    };
                    assert_eq!(
                        (op.opcode(), address, data, data1, got, offset),
                        (o, a, d, d1, if ret { Some(dst) } else { None }, off)
                    );
                    assert_eq!(instruction.to_string(), assembly(f, a, d, d1, dst, off));
                }
            }
        }
        let base = raw(
            o,
            2,
            if read { 0 } else { 3 },
            if two { 5 } else { 0 },
            if ret { 9 } else { 0 },
            0,
        );
        let mut bits = vec![16, 17];
        if !dual {
            bits.extend(8..16);
        }
        if read {
            bits.extend(40..48);
        }
        if !two {
            bits.extend(48..56);
        }
        if !ret {
            bits.extend(56..64);
        }
        for bit in bits {
            let mut bad = base.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err(), "op{o} bit{bit}");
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
fn llvm_both_waves_exact_boundary_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch4.s").to_string();
    let mut expected = FIXTURE.to_vec();
    for &f in OPS {
        let (o, _, _, w, read, dual, ret, two) = f;
        for (a, d, d1, dst) in [
            (0, 0, 0, 0),
            (2, 3, 5, 9),
            (255, 1, 1, 1),
            (
                255,
                (256 - u16::from(w)) as u8,
                (256 - u16::from(w)) as u8,
                (256 - u16::from(w) * if dual { 2 } else { 1 }) as u8,
            ),
        ] {
            for off in if dual {
                vec![0, 1, 0x100, 0x0101, 0x0701, 0xff00, 0xffff]
            } else {
                vec![0, 1, 255]
            } {
                source += &format!("{}\n", assembly(f, a, d, d1, dst, off));
                expected.extend(raw(
                    o,
                    a,
                    if read { 0 } else { d },
                    if two { d1 } else { 0 },
                    if ret { dst } else { 0 },
                    off,
                ));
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
fn validated_identity_domain_and_operand_properties() {
    for code in 0..=255 {
        let old = matches!(code,0..=13 | 32..=44 | 54 | 57..=60);
        assert_eq!(
            LocalMemoryOp::from_opcode(code).is_some(),
            old || OPS.iter().any(|f| f.0 == code)
                || matches!(
                    code,
                    15 | 20 | 47 | 52 | 56 | 79 | 111 | 120 | 222 | 223 | 254 | 255
                ),
            "opcode {code}"
        );
    }
    for &(o, n, b, w, read, dual, ret, two) in OPS {
        let op = LocalMemoryOp::from_opcode(o).unwrap();
        assert_eq!(op.opcode(), o);
        assert_eq!(op.mnemonic(), n);
        assert_eq!(op.bytes(), b);
        assert_eq!(op.words(), w);
        assert_eq!(op.data_words(), if read { 0 } else { w });
        assert_eq!(
            op.result_words(),
            if ret { w * if dual { 2 } else { 1 } } else { 0 }
        );
        assert_eq!(op.is_read(), read);
        assert_eq!(op.is_write(), !read);
        assert_eq!(op.returns(), ret);
        assert_eq!(op.uses_data1(), two);
        assert_eq!(op.is_dual(), dual);
        assert_eq!(op.is_d16(), n.contains("d16"));
        assert_eq!(op.high_half(), n.ends_with("_hi"));
        assert_eq!(op.signed(), n.starts_with("ds_read_i"));
    }
    // Neighboring floating-point forms remain unsupported.
    for code in [17u8, 18, 19, 49, 50, 51, 81, 82, 83, 113, 114, 115, 168] {
        assert!(
            decode(Gfx1030, &raw(code, 2, 0, 0, 0, 0)).is_err(),
            "opcode {code}"
        );
    }
}
