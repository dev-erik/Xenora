// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, AtomicMemoryOp, Instruction, MemorySpace, decode};
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch2.bin");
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
            .filter(move |x| s == 1 && x.0 > 13)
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

const ATOMS: &[(u8, &str, u8, u8)] = &[
    (48, "swap", 1, 1),
    (49, "cmpswap", 1, 2),
    (50, "add", 1, 1),
    (51, "sub", 1, 1),
    (53, "smin", 1, 1),
    (54, "umin", 1, 1),
    (55, "smax", 1, 1),
    (56, "umax", 1, 1),
    (57, "and", 1, 1),
    (58, "or", 1, 1),
    (59, "xor", 1, 1),
    (60, "inc", 1, 1),
    (61, "dec", 1, 1),
    (80, "swap_x2", 2, 2),
    (81, "cmpswap_x2", 2, 4),
    (82, "add_x2", 2, 2),
    (83, "sub_x2", 2, 2),
];
fn atomic_raw(s: u8, o: u8, a: u8, d: u8, dst: Option<u8>, offset: i16) -> Vec<u8> {
    [
        0xdc000000
            | (u32::from(o) << 18)
            | (u32::from(s) << 14)
            | (u32::from(dst.is_some()) << 16)
            | (u32::from(offset as u16) & 4095),
        0x007d0000 | u32::from(a) | (u32::from(d) << 8) | (u32::from(dst.unwrap_or(0)) << 24),
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
fn atomic_asm(s: u8, f: (u8, &str, u8, u8), a: u8, d: u8, dst: Option<u8>, offset: i16) -> String {
    let (_, name, w, dw) = f;
    let r = |v: u8, n: u8| {
        if n == 1 {
            format!("v{v}")
        } else {
            format!("v[{v}:{}]", u16::from(v) + u16::from(n) - 1)
        }
    };
    format!(
        "{}_atomic_{name}{} {}, {}{}{}{}",
        if s == 0 { "flat" } else { "global" },
        dst.map(|v| format!(" {},", r(v, w))).unwrap_or_default(),
        r(a, 2),
        r(d, dw),
        if s == 2 { ", off" } else { "" },
        if offset != 0 {
            format!(" offset:{offset}")
        } else {
            String::new()
        },
        if dst.is_some() { " glc" } else { "" }
    )
}
#[test]
fn fixture_fifty_names_fields_and_metadata() {
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 50);
    assert_eq!(FIXTURE.len(), 400);
    let mut expected = Vec::new();
    let mut asm = Vec::new();
    for (s, o, n, w, _) in forms() {
        expected.extend(raw(s, o, 2, 3, 0));
        asm.push(assembly(s, n, w, 2, 3, 0));
    }
    for s in [2, 0] {
        for &f in ATOMS {
            expected.extend(atomic_raw(s, f.0, 0, 3, Some(9), 0));
            asm.push(atomic_asm(s, f, 0, 3, Some(9), 0));
        }
    }
    assert_eq!(expected, FIXTURE);
    assert_eq!(asm.len(), 50);
    for (i, (d, text)) in decoded.iter().zip(asm).enumerate() {
        assert_eq!(d.offset, i * 8);
        assert_eq!(d.byte_len, 8);
        assert_eq!(d.instruction.to_string(), text);
        let name = d.instruction.mnemonic().to_uppercase();
        assert_eq!(
            xenora_decoder::SEMANTIC_FORMS
                .iter()
                .filter(|x| x.0 == name)
                .count(),
            1
        );
    }
    assert_eq!(xenora_decoder::SEMANTIC_FORMS.len(), 1382);
}
#[test]
fn atomic_opcode_admission_and_exact_operands() {
    for s in 0..4 {
        for o in 0..128 {
            let supported = (matches!(s, 0 | 2)
                && (ATOMS.iter().any(|f| f.0 == o) || matches!(o, 62..=64 | 85..=96)))
                || (s == 2 && o == 52);
            let result = decode(Gfx1030, &atomic_raw(s, o, 1, 0, Some(0), 0));
            assert_eq!(result.is_ok(), supported, "seg{s} op{o}");
            if s < 3 {
                assert_eq!(
                    AtomicMemoryOp::from_opcode(space(s), o).is_some(),
                    supported
                );
            }
        }
    }
    for s in [0, 2] {
        for &f in ATOMS {
            let (o, _, w, dw) = f;
            for dst in [
                None,
                Some(0),
                Some(1),
                Some(3),
                Some(253),
                Some(254),
                Some(255),
            ] {
                for a in [0, 1, 253, 254, 255] {
                    for d in [0, 1, 3, 252, 253, 254, 255] {
                        for offset in if s == 0 {
                            vec![0, 1, 2047]
                        } else {
                            vec![-2048, -1, 0, 1, 2047]
                        } {
                            let bytes = atomic_raw(s, o, a, d, dst, offset);
                            let result = decode(Gfx1030, &bytes);
                            let valid = a < 255
                                && u16::from(d) + u16::from(dw) <= 256
                                && dst.is_none_or(|r| u16::from(r) + u16::from(w) <= 256);
                            assert_eq!(result.is_ok(), valid, "{s} {o} {a} {d} {dst:?} {offset}");
                            if valid {
                                let instruction = result.unwrap()[0].instruction;
                                let Instruction::AtomicMemory {
                                    op,
                                    address,
                                    data,
                                    dst: got,
                                    offset: off,
                                } = instruction
                                else {
                                    panic!()
                                };
                                assert_eq!(
                                    (
                                        op.space(),
                                        op.opcode(),
                                        op.words(),
                                        op.data_words(),
                                        address,
                                        data,
                                        got,
                                        off
                                    ),
                                    (space(s), o, w, dw, a, d, dst, offset)
                                );
                                assert_eq!(
                                    instruction.to_string(),
                                    atomic_asm(s, f, a, d, dst, offset)
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn atomic_strict_flags_unused_destination_and_truncation() {
    for s in [0, 2] {
        for &(o, _, _, _) in ATOMS {
            for dst in [None, Some(3)] {
                let base = atomic_raw(s, o, 1, 3, dst, 0);
                for bit in [12, 13, 17, 25, 55] {
                    let mut bad = base.clone();
                    bad[bit / 8] ^= 1 << (bit % 8);
                    assert!(decode(Gfx1030, &bad).is_err());
                }
                for scalar in 0..128 {
                    if scalar != 125 {
                        let mut bad = base.clone();
                        bad[6] = scalar;
                        assert!(decode(Gfx1030, &bad).is_err());
                    }
                }
                if dst.is_none() {
                    for d in 1..=255 {
                        let mut bad = base.clone();
                        bad[7] = d;
                        assert!(decode(Gfx1030, &bad).is_err());
                    }
                }
                for cut in 1..8 {
                    assert!(decode(Gfx1030, &base[..cut]).is_err());
                }
                if s == 0 {
                    for off in [-2048, -1] {
                        assert!(decode(Gfx1030, &atomic_raw(s, o, 1, 3, dst, off)).is_err());
                    }
                }
            }
        }
    }
}
#[test]
fn scratch_spans_offsets_flags_and_fields() {
    for (s, o, n, w, b) in forms() {
        for a in [0, 1, 255] {
            for d in [0, 1, 252, 253, 254, 255] {
                for offset in [-2048, -1, 0, 1, 2047] {
                    let result = decode(Gfx1030, &raw(s, o, a, d, offset));
                    assert_eq!(result.is_ok(), u16::from(d) + u16::from(w) <= 256);
                    if let Ok(decoded) = result {
                        assert_eq!(
                            decoded[0].instruction.to_string(),
                            assembly(s, n, w, a, d, offset)
                        );
                        let Instruction::Memory {
                            op,
                            address,
                            data,
                            offset: off,
                        } = decoded[0].instruction
                        else {
                            panic!()
                        };
                        assert_eq!(
                            (
                                op.space(),
                                op.opcode(),
                                op.words(),
                                op.bytes(),
                                address,
                                data,
                                off
                            ),
                            (space(s), o, w, b, a, d, offset)
                        );
                    }
                }
            }
        }
        let base = raw(s, o, 2, 3, 0);
        for bit in [12, 13, 16, 17, 25, 55] {
            let mut bad = base.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err());
        }
        for val in 0..=255u8 {
            if val != 125 {
                let mut bad = base.clone();
                bad[6] = val;
                assert!(decode(Gfx1030, &bad).is_err());
            }
            if val != 0 {
                let mut bad = base.clone();
                bad[if n.starts_with("store") { 7 } else { 5 }] = val;
                assert!(decode(Gfx1030, &bad).is_err());
            }
        }
        for cut in 1..8 {
            assert!(decode(Gfx1030, &base[..cut]).is_err());
        }
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn llvm_exact_bytes_both_waves() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch2.s").to_string();
    let mut expected = FIXTURE.to_vec();
    for (s, o, n, w, _) in forms() {
        for a in [1, 255] {
            for offset in [-2048, -1, 0, 1, 2047] {
                let d = (256 - u16::from(w)) as u8;
                source += &format!("{}\n", assembly(s, n, w, a, d, offset));
                expected.extend(raw(s, o, a, d, offset));
            }
        }
    }
    for s in [0, 2] {
        for &f in ATOMS {
            for dst in [
                None,
                Some(1),
                Some(3),
                Some(256u16.wrapping_sub(u16::from(f.2)) as u8),
            ] {
                for a in [1, 254] {
                    for d in [1, 3, (256 - u16::from(f.3)) as u8] {
                        for offset in if s == 0 {
                            vec![0, 1, 2047]
                        } else {
                            vec![-2048, -1, 0, 1, 2047]
                        } {
                            source += &format!("{}\n", atomic_asm(s, f, a, d, dst, offset));
                            expected.extend(atomic_raw(s, f.0, a, d, dst, offset));
                        }
                    }
                }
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
        // Drain stdout concurrently: the boundary corpus is larger than a pipe buffer.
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
