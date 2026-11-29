// SPDX-License-Identifier: GPL-3.0-or-later
//! Raw gfx1030 field checks, independent of the production decoder.
use xenora_decoder::{Architecture, decode};
fn raw(first: u32, second: u32) -> Vec<u8> {
    [first, second]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
#[test]
fn scalar_load_fields() {
    for opcode in [0u32, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
        let bytes = raw(0xf4000000 | opcode << 18 | 16 << 6, 0xfa00003c);
        let decoded = decode(Architecture::Gfx1030, &bytes).unwrap();
        assert_eq!(decoded.len(), 1);
    }
}
#[test]
fn typed_buffer_fields() {
    for opcode in 0u32..16 {
        let bytes = raw(
            0xe8001000 | (opcode & 7) << 16 | 20 << 19,
            0x80000402 | (opcode >> 3) << 21,
        );
        let decoded = decode(Architecture::Gfx1030, &bytes).unwrap();
        assert_eq!(decoded.len(), 1);
    }
}

#[test]
fn additional_ds_and_buffer_forms() {
    for op in [15u32, 47, 52, 56, 79, 111, 120, 222, 223, 254, 255] {
        let read = matches!(op, 56 | 120 | 254 | 255);
        let ret = matches!(op, 47 | 52 | 56 | 111 | 120 | 254 | 255);
        let dual = matches!(op, 15 | 47 | 56 | 79 | 111 | 120);
        let second = 2
            | if read { 0 } else { 4 << 8 }
            | if !read && (dual || op == 52) {
                8 << 16
            } else {
                0
            }
            | if ret { 12 << 24 } else { 0 };
        assert!(
            decode(Architecture::Gfx1030, &raw(0xd8000000 | op << 18, second)).is_ok(),
            "ds {op}"
        );
    }
    for op in [38u32, 39, 52, 128, 129, 130, 131, 132, 133, 134, 135] {
        assert!(
            decode(
                Architecture::Gfx1030,
                &raw(
                    0xe0001000 | op << 18 | if op == 52 { 1 << 14 } else { 0 },
                    0x80000402
                )
            )
            .is_ok(),
            "buffer {op}"
        );
    }
    assert!(
        decode(
            Architecture::Gfx1030,
            &raw(0xdc018000 | 52 << 18, 0x087d0400)
        )
        .is_ok()
    );
    assert!(
        decode(
            Architecture::Gfx1030,
            &raw(0xdc010000 | 52 << 18, 0x087d0400)
        )
        .is_err()
    );
}

#[test]
fn wide_ds_full_offset() {
    for op in [222u32, 223, 254, 255] {
        let second = 2 | if op < 254 { 4 << 8 } else { 4 << 24 };
        assert!(decode(Architecture::Gfx1030, &raw(0xd800ffff | op << 18, second)).is_ok());
    }
}

const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch6.bin");
#[test]
fn fixture_metadata_and_truncation() {
    let instructions = decode(Architecture::Gfx1030, FIXTURE).unwrap();
    assert_eq!(instructions.len(), 50);
    for (i, instruction) in instructions.iter().enumerate() {
        let bytes = &FIXTURE[i * 8..i * 8 + 8];
        let metadata = xenora_isa::meta::identify(bytes).unwrap();
        assert_eq!(
            instruction.instruction.mnemonic().to_uppercase(),
            metadata.form.name
        );
        assert_eq!(
            xenora_decoder::SEMANTIC_FORMS
                .iter()
                .filter(|f| **f == (metadata.form.name, metadata.form.family))
                .count(),
            1
        );
        for n in 0..8 {
            assert!(decode(Architecture::Gfx1030, &bytes[..n]).is_err() || n == 0);
        }
    }
}
#[test]
fn scalar_bounds_and_flags() {
    use xenora_decoder::Instruction;
    for opcode in [0u32, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
        let words = 1u32 << (opcode % 8);
        for base in (0..128u32).step_by(2) {
            for data in 0..128u32 {
                let first = 0xf4000000 | opcode << 18 | data << 6 | (base / 2);
                let got = decode(Architecture::Gfx1030, &raw(first, 0xfa00003c));
                let valid = base + if opcode >= 8 { 4 } else { 2 } <= 106
                    && (opcode < 8 || base.is_multiple_of(4))
                    && data + words <= 106
                    && data.is_multiple_of(words.min(4));
                assert_eq!(got.is_ok(), valid, "op{opcode} base{base} data{data}");
                if valid {
                    let Instruction::ScalarMemory {
                        op,
                        address,
                        data: actual,
                        offset,
                    } = got.unwrap()[0].instruction
                    else {
                        panic!()
                    };
                    assert_eq!(
                        (u32::from(address), u32::from(actual), offset),
                        (base, data, 60)
                    );
                    assert_eq!(u32::from(op.words()), words);
                    assert_eq!(u32::from(op.bytes()), words * 4);
                    assert_eq!(op.is_buffer(), opcode >= 8);
                }
            }
        }
        let first = 0xf4000400 | opcode << 18;
        for offset in [0, 4, 60, 64, 0xffffc, 0x100000, 0x1ffffc, 1, 2, 3] {
            assert_eq!(
                decode(Architecture::Gfx1030, &raw(first, 0xfa000000 | offset)).is_ok(),
                offset < 0x100000 && offset.is_multiple_of(4)
            );
        }
        for bit in [13, 14, 15, 16, 17] {
            assert!(decode(Architecture::Gfx1030, &raw(first | 1 << bit, 0xfa000000)).is_err());
        }
        for bit in 21..25 {
            assert!(decode(Architecture::Gfx1030, &raw(first, 0xfa000000 | 1 << bit)).is_err());
        }
        for soffset in 0..128 {
            assert_eq!(
                decode(Architecture::Gfx1030, &raw(first, soffset << 25)).is_ok(),
                soffset == 125
            );
        }
    }
}
#[test]
fn buffer_packing_flags_and_spans() {
    for typed in [false, true] {
        let ops: Vec<u32> = if typed {
            (0..16).collect()
        } else {
            vec![38, 39, 52, 128, 129, 130, 131, 132, 133, 134, 135]
        };
        for opcode in ops {
            let words = if typed {
                if opcode >= 8 {
                    (opcode % 4 + 2) / 2
                } else {
                    opcode % 4 + 1
                }
            } else if opcode >= 128 {
                (opcode % 4 + 2) / 2
            } else {
                1
            };
            let first = if typed {
                0xe8001000 | (opcode & 7) << 16 | 75 << 19
            } else {
                0xe0001000 | opcode << 18
            };
            let second = 0x80000002 | if typed { (opcode >> 3) << 21 } else { 0 };
            for data in [0, 3, 252, 253, 254, 255] {
                for resource in (0..128u32).step_by(4) {
                    for offset in [0, 1, 63, 4095] {
                        assert_eq!(
                            decode(
                                Architecture::Gfx1030,
                                &raw(first | offset, second | data << 8 | (resource / 4) << 16)
                            )
                            .is_ok(),
                            data + words <= 256 && resource <= 100
                        );
                    }
                }
            }
            for bit in if typed {
                vec![13, 14, 15]
            } else {
                vec![13, 15, 16, 17]
            } {
                assert!(
                    decode(
                        Architecture::Gfx1030,
                        &raw(first | 1 << bit, second | 4 << 8)
                    )
                    .is_err()
                );
            }
            for bit in if typed {
                vec![22, 23]
            } else {
                vec![21, 22, 23]
            } {
                assert!(
                    decode(
                        Architecture::Gfx1030,
                        &raw(first, second | 4 << 8 | 1 << bit)
                    )
                    .is_err()
                );
            }
            for soffset in [0u32, 1, 124, 125, 127, 129, 255] {
                assert!(
                    decode(
                        Architecture::Gfx1030,
                        &raw(first, (second & 0xffffff) | 4 << 8 | soffset << 24)
                    )
                    .is_err()
                );
            }
            if !typed {
                assert_eq!(
                    decode(Architecture::Gfx1030, &raw(first | 0x4000, second | 4 << 8)).is_ok(),
                    opcode == 52
                );
            } else {
                for format in 0..128 {
                    assert!(
                        decode(
                            Architecture::Gfx1030,
                            &raw((first & !(127 << 19)) | format << 19, second | 4 << 8)
                        )
                        .is_ok()
                    );
                }
            }
        }
    }
}
#[test]
fn ds_spans_offsets_and_unused_fields() {
    for opcode in [15u32, 47, 52, 56, 79, 111, 120, 222, 223, 254, 255] {
        let read = matches!(opcode, 56 | 120 | 254 | 255);
        let ret = read || matches!(opcode, 47 | 52 | 111);
        let dual = matches!(opcode, 15 | 47 | 56 | 79 | 111 | 120);
        let two = !read && (dual || opcode == 52);
        let words = match opcode {
            79 | 111 | 120 => 2,
            222 | 254 => 3,
            223 | 255 => 4,
            _ => 1,
        };
        for d in [0, 3, 252, 253, 254, 255] {
            for d1 in [0, 3, 254, 255] {
                for dst in [0, 3, 252, 253, 254, 255] {
                    let second = 2 | d << 8 | d1 << 16 | dst << 24;
                    let valid = (!read || d == 0)
                        && (two || d1 == 0)
                        && (ret || dst == 0)
                        && (read || d + words <= 256)
                        && (!two || d1 + words <= 256)
                        && (!ret || dst + words * if dual { 2 } else { 1 } <= 256);
                    assert_eq!(
                        decode(
                            Architecture::Gfx1030,
                            &raw(0xd8000000 | opcode << 18, second)
                        )
                        .is_ok(),
                        valid,
                        "op{opcode} d{d} d1{d1} dst{dst}"
                    );
                }
            }
        }
        let second = 2
            | if read { 0 } else { 4 << 8 }
            | if two { 8 << 16 } else { 0 }
            | if ret { 12 << 24 } else { 0 };
        let first = 0xd8000000 | opcode << 18;
        for bit in [16, 17] {
            assert!(decode(Architecture::Gfx1030, &raw(first | 1 << bit, second)).is_err());
        }
        for offset in [0, 255, 256, 65535] {
            assert_eq!(
                decode(Architecture::Gfx1030, &raw(first | offset, second)).is_ok(),
                dual || opcode >= 222 || offset < 256
            );
        }
    }
}
#[test]
#[ignore = "requires native LLVM AMDGPU assembler"]
fn llvm_fixture_and_boundary_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut expected = FIXTURE.to_vec();
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch6.s").to_string();
    // Raw boundary equations are independent of the display implementation.
    for bytes in FIXTURE.as_chunks::<8>().0 {
        let first = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let second = u32::from_le_bytes(bytes[4..].try_into().unwrap());
        for edge in [false, true] {
            let (a, b) = match first >> 26 {
                61 => {
                    let op = (first >> 18) & 255;
                    let words = 1u32 << (op % 8);
                    let data = if edge {
                        (106 - words) / words.min(4) * words.min(4)
                    } else {
                        0
                    };
                    let base = if edge {
                        if op >= 8 { 100 } else { 104 }
                    } else {
                        0
                    };
                    (
                        (first & !0x1fff) | data << 6 | (base / 2),
                        0xfa000000 | if edge { 0xffffc } else { 0 },
                    )
                }
                56 | 58 => {
                    let typed = first >> 26 == 58;
                    let op = if typed {
                        ((first >> 16) & 7) | ((second >> 18) & 8)
                    } else {
                        (first >> 18) & 255
                    };
                    let words = if typed {
                        if op >= 8 {
                            (op % 4 + 2) / 2
                        } else {
                            op % 4 + 1
                        }
                    } else if op >= 128 {
                        (op % 4 + 2) / 2
                    } else {
                        1
                    };
                    (
                        (first & !4095) | if edge { 4095 } else { 0 },
                        (second & 0xffe00000)
                            | if edge {
                                255 | (256 - words) << 8 | 25 << 16
                            } else {
                                0
                            },
                    )
                }
                54 if (first >> 18) & 255 == 20 => (first, second),
                54 => {
                    let op = (first >> 18) & 255;
                    let read = matches!(op, 56 | 120 | 254 | 255);
                    let dual = matches!(op, 15 | 47 | 56 | 79 | 111 | 120);
                    let ret = read || matches!(op, 47 | 52 | 111);
                    let two = !read && (dual || op == 52);
                    let words = match op {
                        79 | 111 | 120 => 2,
                        222 | 254 => 3,
                        223 | 255 => 4,
                        _ => 1,
                    };
                    (
                        (first & !65535)
                            | if edge {
                                if dual || op >= 222 { 65535 } else { 255 }
                            } else {
                                0
                            },
                        if edge {
                            255 | if read { 0 } else { (256 - words) << 8 }
                                | if two { (256 - words) << 16 } else { 0 }
                                | if ret {
                                    (256 - words * if dual { 2 } else { 1 }) << 24
                                } else {
                                    0
                                }
                        } else {
                            0
                        },
                    )
                }
                55 => (
                    (first & !4095) | if edge { 2047 } else { 2048 },
                    0x007d0000 | if edge { 254 | 255 << 8 | 255 << 24 } else { 0 },
                ),
                _ => unreachable!(),
            };
            let code = raw(a, b);
            let decoded = decode(Architecture::Gfx1030, &code).unwrap();
            source += &format!("{}\n", decoded[0].instruction);
            expected.extend(code);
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
        eprintln!("wave{wave}: {} exact LLVM encodings", got.len() / 8);
    }
}

#[test]
fn ds_nop_is_canonical_and_flat_csub_stays_invalid() {
    use xenora_decoder::{AtomicMemoryOp, MemorySpace};
    let first = 0xd8500000;
    let decoded = decode(Architecture::Gfx1030, &raw(first, 0)).unwrap();
    assert_eq!(decoded[0].instruction.to_string(), "ds_nop");
    let xenora_decoder::Instruction::LocalMemory { op, dst, .. } = decoded[0].instruction else {
        panic!()
    };
    assert!(op.is_nop());
    assert!(!op.is_read() && !op.is_write() && !op.returns() && !op.uses_data1());
    assert_eq!(
        (op.bytes(), op.words(), op.data_words(), op.result_words()),
        (0, 0, 0, 0)
    );
    assert_eq!(dst, None);
    for bit in 0..18 {
        assert!(decode(Architecture::Gfx1030, &raw(first | 1 << bit, 0)).is_err());
    }
    for bit in 0..32 {
        assert!(decode(Architecture::Gfx1030, &raw(first, 1 << bit)).is_err());
    }
    assert!(AtomicMemoryOp::from_opcode(MemorySpace::Flat, 52).is_none());
    for glc in [0, 1 << 16] {
        assert!(decode(Architecture::Gfx1030, &raw(0xdcd00000 | glc, 0x007d0400)).is_err());
    }
}

#[test]
fn ds_nop_cannot_complete_pending_transfers() {
    const NOP: [u32; 2] = [0xd8500000, 0];
    const END: u32 = 0xbf810000;
    const LGKM: u32 = 0xbf8cc07f;
    let input = vec![0x12345678; 24];
    let bytes = |words: &[u32]| {
        words
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        xenora_ref::execute(&bytes(&[NOP[0], NOP[1], END]), &input).unwrap(),
        input
    );
    // ds_read_b32 v3,v2; and v_mov_b32 v3,0; ds_write_b32 v2,v3.
    for issued in [
        vec![0xd8d80000, 0x03000002],
        vec![0x7e060280, 0xd8340000, 0x00000302],
    ] {
        let mut words = issued;
        words.extend(NOP);
        let mut missing_wait = words.clone();
        missing_wait.push(END);
        assert!(xenora_ref::execute(&bytes(&missing_wait), &input).is_err());
        words.extend([LGKM, END]);
        assert!(xenora_ref::execute(&bytes(&words), &input).is_ok());
    }
    // A NOP also cannot make a load destination readable before its real wait.
    assert!(
        xenora_ref::execute(
            &bytes(&[
                0xd8d80000, 0x03000002, NOP[0], NOP[1], 0x7e080303, LGKM, END
            ]),
            &input
        )
        .is_err()
    );
}
