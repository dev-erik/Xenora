// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent raw gfx1030 field checks for floating memory and 1D images.
use xenora_decoder::{Architecture::Gfx1030, decode};
fn raw(first: u32, second: u32) -> Vec<u8> {
    [first, second]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
#[test]
fn floating_memory_and_image_admission() {
    for op in [62u32, 63, 64, 94, 95, 96] {
        for segment in [0, 2] {
            assert!(
                decode(
                    Gfx1030,
                    &raw(0xdc000000 | segment << 14 | op << 18, 0x007d0402)
                )
                .is_ok(),
                "atomic {segment}/{op}"
            );
        }
        assert!(
            decode(Gfx1030, &raw(0xe0001000 | op << 18, 0x80000402)).is_ok(),
            "buffer {op}"
        );
    }
    for op in [17u32, 18, 19, 21, 49, 50, 51, 81, 82, 83, 85, 113, 114, 115] {
        let ret = matches!(op,49..=51|85|113..=115);
        let cmp = matches!(op, 17 | 49 | 81 | 113);
        assert!(
            decode(
                Gfx1030,
                &raw(
                    0xd8000000 | op << 18,
                    2 | 4 << 8 | if cmp { 8 << 16 } else { 0 } | if ret { 12 << 24 } else { 0 }
                )
            )
            .is_ok(),
            "ds {op}"
        );
    }
    for op in [
        0u32, 1, 2, 9, 14, 15, 16, 17, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28,
    ] {
        let mask = if op == 16 { 3 } else { 1 };
        assert!(
            decode(
                Gfx1030,
                &raw(
                    0xf0000000 | op << 18 | mask << 8 | if op == 14 { 0 } else { 0x1000 },
                    0x402
                )
            )
            .is_ok(),
            "image {op}"
        );
    }
}

const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch7.bin");
const FLOAT: [u8; 6] = [62, 63, 64, 94, 95, 96];
const DS: [u8; 14] = [17, 18, 19, 21, 49, 50, 51, 81, 82, 83, 85, 113, 114, 115];
const IMAGE: [u8; 18] = [
    0, 1, 2, 9, 14, 15, 16, 17, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28,
];
#[test]
fn fixture_metadata_and_truncation() {
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(FIXTURE.len(), 400);
    assert_eq!(decoded.len(), 50);
    assert_eq!(xenora_decoder::SEMANTIC_FORMS.len(), 1387);
    for (bytes, instruction) in FIXTURE.as_chunks::<8>().0.iter().zip(decoded) {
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
        for n in 1..8 {
            assert!(decode(Gfx1030, &bytes[..n]).is_err());
        }
    }
}
#[test]
fn identity_properties_and_ds_spans() {
    use xenora_decoder::{
        AtomicMemoryOp, BufferMemoryOp, ImageMemoryOp, LocalMemoryOp, MemorySpace,
    };
    for code in 0..=255 {
        assert_eq!(
            ImageMemoryOp::from_opcode(code).is_some(),
            IMAGE.contains(&code) || [3, 4, 5, 10, 11, 29, 30, 31].contains(&code)
        );
    }
    for code in FLOAT {
        let w = if code >= 80 { 2 } else { 1 };
        let dw = w * if matches!(code, 62 | 94) { 2 } else { 1 };
        for space in [MemorySpace::Global, MemorySpace::Flat] {
            let op = AtomicMemoryOp::from_opcode(space, code).unwrap();
            assert_eq!((op.words(), op.data_words()), (w, dw));
        }
        assert!(AtomicMemoryOp::from_opcode(MemorySpace::Scratch, code).is_none());
        let op = BufferMemoryOp::from_opcode(code).unwrap();
        assert_eq!((op.words(), op.data_words(), op.bytes()), (w, dw, w * 4));
        assert!(op.is_atomic() && !op.is_store() && !op.is_load() && !op.is_d16());
    }
    for code in DS {
        let op = LocalMemoryOp::from_opcode(code).unwrap();
        let w: u32 = if matches!(code,81..=83|113..=115) {
            2
        } else {
            1
        };
        let ret = matches!(code,49..=51|85|113..=115);
        let cmp = matches!(code, 17 | 49 | 81 | 113);
        assert_eq!(u32::from(op.bytes()), w * 4);
        assert_eq!(u32::from(op.words()), w);
        assert_eq!(u32::from(op.data_words()), w);
        assert_eq!(u32::from(op.result_words()), if ret { w } else { 0 });
        assert_eq!(op.returns(), ret);
        assert_eq!(op.uses_data1(), cmp);
        assert!(op.is_write() && !op.is_read() && !op.is_dual() && !op.is_d16());
        for data in [0, 3, 254, 255] {
            for data1 in [0, 3, 254, 255] {
                for dst in [0, 3, 254, 255] {
                    let valid = data + w <= 256
                        && (cmp || data1 == 0)
                        && (!cmp || data1 + w <= 256)
                        && (ret || dst == 0)
                        && (!ret || dst + w <= 256);
                    assert_eq!(
                        decode(
                            Gfx1030,
                            &raw(
                                0xd8000000 | u32::from(code) << 18,
                                255 | data << 8 | data1 << 16 | dst << 24
                            )
                        )
                        .is_ok(),
                        valid,
                        "DS {code} data{data} data1{data1} dst{dst}"
                    );
                }
            }
        }
        let first = 0xd8000000 | u32::from(code) << 18;
        let second = 2 | 4 << 8 | if cmp { 8 << 16 } else { 0 } | if ret { 12 << 24 } else { 0 };
        for bit in 8..18 {
            assert!(decode(Gfx1030, &raw(first | 1 << bit, second)).is_err());
        }
        assert!(decode(Gfx1030, &raw(first | 255, second)).is_ok());
    }
}
#[test]
fn floating_atomic_spans_flags_offsets_and_returns() {
    for code in FLOAT.map(u32::from) {
        let w = if code >= 80 { 2 } else { 1 };
        let dw = w * if matches!(code, 62 | 94) { 2 } else { 1 };
        for segment in [0, 2] {
            for returning in [false, true] {
                let first =
                    0xdc000000 | segment << 14 | code << 18 | if returning { 1 << 16 } else { 0 };
                for address in [0, 254, 255] {
                    for data in [0, 252, 253, 254, 255] {
                        for dst in [0, 254, 255] {
                            let second = address | data << 8 | 125 << 16 | dst << 24;
                            let valid = address < 255
                                && data + dw <= 256
                                && if returning { dst + w <= 256 } else { dst == 0 };
                            assert_eq!(decode(Gfx1030, &raw(first, second)).is_ok(), valid);
                        }
                    }
                }
                for bit in [12, 13, 17, 25] {
                    assert!(decode(Gfx1030, &raw(first | 1 << bit, 0x007d0400)).is_err());
                }
                for offset in [0, 2047, 2048, 4095] {
                    assert_eq!(
                        decode(Gfx1030, &raw(first | offset, 0x007d0400)).is_ok(),
                        segment == 2 || offset < 2048
                    );
                }
                for saddr in [0, 1, 124, 126, 255] {
                    assert!(decode(Gfx1030, &raw(first, 0x400 | saddr << 16)).is_err());
                }
            }
        }
        for returning in [false, true] {
            let first = 0xe0001000 | code << 18 | if returning { 1 << 14 } else { 0 };
            for data in [0, 252, 253, 254, 255] {
                for resource in (0..128u32).step_by(4) {
                    assert_eq!(
                        decode(
                            Gfx1030,
                            &raw(first | 4095, 0x800000ff | data << 8 | (resource / 4) << 16)
                        )
                        .is_ok(),
                        data + dw <= 256 && resource <= 100
                    );
                }
            }
            for bit in [13, 15, 16, 17] {
                assert!(decode(Gfx1030, &raw(first | 1 << bit, 0x80000402)).is_err());
            }
            for bit in [21, 22, 23] {
                assert!(decode(Gfx1030, &raw(first, 0x80000402 | 1 << bit)).is_err());
            }
            for soffset in [0, 1, 124, 125, 129, 255] {
                assert!(decode(Gfx1030, &raw(first, 0x402 | soffset << 24)).is_err());
            }
            assert!(decode(Gfx1030, &raw(first & !0x1000, 0x80000402)).is_err());
        }
    }
}
#[test]
fn image_masks_flags_spans_and_exact_operands() {
    use xenora_decoder::{ImageMemoryOp, Instruction};
    for code in IMAGE.map(u32::from) {
        let op = ImageMemoryOp::from_opcode(code as u8).unwrap();
        assert_eq!(op.is_atomic(), code >= 15);
        assert_eq!(op.is_store(), code == 9);
        assert_eq!(op.has_mip(), matches!(code, 1 | 9));
        assert_eq!(op.words(), 1);
        assert_eq!(op.data_words(), if code == 16 { 2 } else { 1 });
        for mask in 0..16 {
            for returning in [false, true] {
                let valid_mask = match code {
                    14 => matches!(mask, 1 | 15),
                    16 => mask == 3,
                    _ => mask == 1,
                };
                let first = 0xf0000000
                    | code << 18
                    | mask << 8
                    | if code == 14 { 0 } else { 0x1000 }
                    | if returning { 1 << 13 } else { 0 };
                assert_eq!(
                    decode(Gfx1030, &raw(first, 0x402)).is_ok(),
                    valid_mask && (!returning || code >= 15)
                );
            }
        }
        let mask = if code == 16 {
            3
        } else if code == 14 {
            15
        } else {
            1
        };
        let words = if code == 16 {
            2
        } else if code == 14 {
            4
        } else {
            1
        };
        let first = 0xf0000000 | code << 18 | mask << 8 | if code == 14 { 0 } else { 0x1000 };
        for address in [0, 254, 255] {
            for data in [0, 252, 253, 254, 255] {
                for resource in (0..128u32).step_by(4) {
                    let decoded = decode(
                        Gfx1030,
                        &raw(first, address | data << 8 | (resource / 4) << 16),
                    );
                    let valid = (!matches!(code, 1 | 9) || address < 255)
                        && data + words <= 256
                        && resource <= 96
                        && resource % 8 == 0;
                    assert_eq!(
                        decoded.is_ok(),
                        valid,
                        "image{code} a{address} d{data} r{resource}"
                    );
                    if valid {
                        assert_eq!(
                            decoded.unwrap()[0].instruction,
                            Instruction::ImageMemory {
                                op,
                                address: address as u8,
                                data: data as u8,
                                resource: resource as u8,
                                dmask: mask as u8,
                                returning: false
                            }
                        );
                    }
                }
            }
        }
        for bit in [1, 2, 3, 4, 5, 6, 7, 12, 14, 15, 16, 17, 25] {
            assert!(
                decode(Gfx1030, &raw(first ^ (1 << bit), 0x402)).is_err(),
                "image{code} firstbit{bit}"
            );
        }
        for bit in 21..32 {
            assert!(
                decode(Gfx1030, &raw(first, 0x402 | 1 << bit)).is_err(),
                "image{code} secondbit{bit}"
            );
        }
    }
    // Existing DIM2D IMAGE_STORE remains the distinct legacy variant.
    assert!(matches!(
        decode(Gfx1030, &raw(0xf0201108, 0x402)).unwrap()[0].instruction,
        Instruction::ImageStore2D { .. }
    ));
}
#[test]
#[ignore = "requires native LLVM AMDGPU assembler"]
fn llvm_fixture_and_boundary_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch7.s").to_owned();
    let mut expected = FIXTURE.to_vec();
    for bytes in FIXTURE.as_chunks::<8>().0 {
        let first = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let second = u32::from_le_bytes(bytes[4..].try_into().unwrap());
        for edge in [false, true] {
            let code = (first >> 18) & 255;
            let (a, b) = match first >> 26 {
                55 => {
                    let code = code & 127;
                    let w = if code >= 80 { 2 } else { 1 };
                    let dw = w * if matches!(code, 62 | 94) { 2 } else { 1 };
                    let global = (first >> 14) & 3 == 2;
                    (
                        (first & !4095)
                            | if edge {
                                2047
                            } else if global {
                                2048
                            } else {
                                0
                            },
                        125 << 16
                            | if edge {
                                254 | (256 - dw) << 8 | (256 - w) << 24
                            } else {
                                0
                            },
                    )
                }
                56 => {
                    let w = if code >= 80 { 2 } else { 1 };
                    let dw = w * if matches!(code, 62 | 94) { 2 } else { 1 };
                    (
                        (first & !4095) | if edge { 4095 } else { 0 },
                        0x80000000
                            | if edge {
                                255 | (256 - dw) << 8 | 25 << 16
                            } else {
                                0
                            },
                    )
                }
                54 => {
                    let w = if matches!(code,81..=83|113..=115) {
                        2
                    } else {
                        1
                    };
                    let cmp = matches!(code, 17 | 49 | 81 | 113);
                    let ret = matches!(code,49..=51|85|113..=115);
                    (
                        (first & !65535) | if edge { 255 } else { 0 },
                        if edge {
                            255 | (256 - w) << 8
                                | if cmp { (256 - w) << 16 } else { 0 }
                                | if ret { (256 - w) << 24 } else { 0 }
                        } else {
                            0
                        },
                    )
                }
                60 => {
                    let w = if code == 14 {
                        4
                    } else if code == 16 {
                        2
                    } else {
                        1
                    };
                    (
                        first,
                        if edge {
                            (if matches!(code, 1 | 9) { 254 } else { 255 })
                                | (256 - w) << 8
                                | 24 << 16
                        } else {
                            0
                        },
                    )
                }
                _ => panic!("unexpected fixture family {first:08x}/{second:08x}"),
            };
            let code = raw(a, b);
            source += &format!("{}\n", decode(Gfx1030, &code).unwrap()[0].instruction);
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
        assert_eq!(got.len() / 8, 150);
        eprintln!("wave{wave}: 150 exact LLVM encodings");
    }
}
