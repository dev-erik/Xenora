// SPDX-License-Identifier: GPL-3.0-or-later
//! Original bounded sample encoding checks, independently specified from LLVM layouts.
use xenora_decoder::{Architecture::Gfx1030, decode};

const CODES: [u8; 50] = [
    32, 33, 34, 35, 36, 37, 38, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56,
    57, 58, 59, 60, 61, 62, 63, 104, 105, 106, 107, 108, 109, 110, 111, 162, 163, 170, 171, 178,
    179, 186, 187, 232, 233, 234,
];
fn raw(op: u8, address: u8, data: u8, resource: u8, sampler: u8) -> Vec<u8> {
    let first = 0xf0000100 | u32::from(op & 127) << 18 | u32::from(op >> 7);
    let second = u32::from(address)
        | u32::from(data) << 8
        | u32::from(resource / 4) << 16
        | u32::from(sampler / 4) << 21;
    [first, second]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
#[test]
fn admits_exact_fifty_sample_forms() {
    for op in CODES {
        assert!(
            decode(Gfx1030, &raw(op, 2, 12, 0, 16)).is_ok(),
            "sample opcode {op}"
        );
    }
}

// (consumed words, coordinate index, comparison index, offset index).
// Explicit 1D layouts re-derived from LLVM's intrinsic operand declarations;
// -1 denotes an absent operand. G16 has two separately padded gradient groups.
const LAYOUTS: [(u8, u8, i8, i8); 50] = [
    (1, 0, -1, -1),
    (2, 0, -1, -1),
    (3, 2, -1, -1),
    (4, 2, -1, -1),
    (2, 0, -1, -1),
    (2, 1, -1, -1),
    (3, 1, -1, -1),
    (2, 1, 0, -1),
    (3, 1, 0, -1),
    (4, 3, 0, -1),
    (5, 3, 0, -1),
    (3, 1, 0, -1),
    (3, 2, 1, -1),
    (4, 2, 1, -1),
    (2, 1, 0, -1),
    (2, 1, -1, 0),
    (3, 1, -1, 0),
    (4, 3, -1, 0),
    (5, 3, -1, 0),
    (3, 1, -1, 0),
    (3, 2, -1, 0),
    (4, 2, -1, 0),
    (2, 1, -1, 0),
    (3, 2, 1, 0),
    (4, 2, 1, 0),
    (5, 4, 1, 0),
    (6, 4, 1, 0),
    (4, 2, 1, 0),
    (4, 3, 2, 0),
    (5, 3, 2, 0),
    (3, 2, 1, 0),
    (3, 2, -1, -1),
    (4, 2, -1, -1),
    (4, 3, 0, -1),
    (5, 3, 0, -1),
    (4, 3, -1, 0),
    (5, 3, -1, 0),
    (5, 4, 1, 0),
    (6, 4, 1, 0),
    (3, 2, -1, -1),
    (4, 2, -1, -1),
    (4, 3, 0, -1),
    (5, 3, 0, -1),
    (4, 3, -1, 0),
    (5, 3, -1, 0),
    (5, 4, 1, 0),
    (6, 4, 1, 0),
    (3, 2, -1, -1),
    (4, 2, -1, -1),
    (4, 3, 0, -1),
];
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch8.bin");

#[test]
fn metadata_layouts_and_exact_identity_set() {
    use xenora_decoder::ImageSampleMemoryOp;
    for code in 0..=255 {
        assert_eq!(
            ImageSampleMemoryOp::from_opcode(code).is_some(),
            CODES.contains(&code)
                || (235..=239).contains(&code)
                || [
                    64, 65, 68, 69, 70, 71, 72, 73, 76, 77, 78, 79, 80, 81, 84, 85, 86, 87, 88, 89,
                    92, 93, 94, 95
                ]
                .contains(&code)
        );
    }
    for (code, (words, coord, cmp, offset)) in CODES.into_iter().zip(LAYOUTS) {
        let op = ImageSampleMemoryOp::from_opcode(code).unwrap();
        assert_eq!(op.opcode(), code);
        assert_eq!(op.address_words(), words, "{code}");
        assert_eq!(op.coordinate_index(), coord, "{code}");
        assert_eq!(op.comparison_index(), u8::try_from(cmp).ok(), "{code}");
        assert_eq!(op.offset_index(), u8::try_from(offset).ok(), "{code}");
        assert_eq!(op.has_offset(), offset >= 0);
        assert_eq!(op.is_comparison(), cmp >= 0);
        let bytes = raw(code, 2, 12, 0, 16);
        let meta = xenora_isa::meta::identify(&bytes).unwrap();
        assert_eq!(op.mnemonic().to_uppercase(), meta.form.name);
        assert_eq!(
            xenora_decoder::SEMANTIC_FORMS
                .iter()
                .filter(|f| **f == (meta.form.name, meta.form.family))
                .count(),
            1
        );
    }
    assert_eq!(xenora_decoder::SEMANTIC_FORMS.len(), 1401);
}

#[test]
fn fixture_fields_offsets_and_truncation() {
    use xenora_decoder::{ImageSampleMemoryOp, Instruction};
    assert_eq!(FIXTURE.len(), 400);
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 50);
    for (i, (bytes, ins)) in FIXTURE.as_chunks::<8>().0.iter().zip(decoded).enumerate() {
        assert_eq!(bytes.as_slice(), raw(CODES[i], 2, 12, 0, 16));
        assert_eq!(ins.offset, i * 8);
        assert_eq!(ins.byte_len, 8);
        assert_eq!(
            ins.instruction,
            Instruction::ImageSampleMemory {
                op: ImageSampleMemoryOp::from_opcode(CODES[i]).unwrap(),
                address: 2,
                data: 12,
                resource: 0,
                sampler: 16,
            }
        );
        for n in 1..8 {
            assert!(decode(Gfx1030, &bytes[..n]).is_err());
        }
    }
}

#[test]
fn rejects_extensions_dimensions_masks_and_reserved_bits() {
    for code in CODES {
        let bytes = raw(code, 2, 12, 0, 16);
        // All first-word non-opcode fields must remain zero except DMASK bit zero.
        for bit in [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 25,
        ] {
            let mut changed = bytes.clone();
            changed[bit / 8] ^= 1 << (bit % 8);
            assert!(
                decode(Gfx1030, &changed).is_err(),
                "opcode {code} first bit {bit}"
            );
        }
        for bit in 26..32 {
            let mut changed = bytes.clone();
            changed[4 + bit / 8] ^= 1 << (bit % 8);
            assert!(
                decode(Gfx1030, &changed).is_err(),
                "opcode {code} second bit {bit}"
            );
        }
    }
}

#[test]
fn consumed_spans_descriptor_boundaries_and_overlap() {
    use xenora_decoder::Instruction;
    for (code, (words, _, _, _)) in CODES.into_iter().zip(LAYOUTS) {
        for address in [0, 1, 2, 248, 250, 251, 252, 253, 254, 255] {
            for data in [0, 1, 2, address, 255] {
                let result = decode(Gfx1030, &raw(code, address, data, 96, 100));
                assert_eq!(
                    result.is_ok(),
                    u16::from(address) + u16::from(words) <= 256,
                    "{code} addr{address} data{data}"
                );
                if let Ok(ins) = result {
                    assert!(
                        matches!(ins[0].instruction, Instruction::ImageSampleMemory { address:a, data:d, resource:96, sampler:100,.. } if a==address && d==data)
                    );
                }
            }
        }
        for resource in (0..=124).step_by(4) {
            assert_eq!(
                decode(Gfx1030, &raw(code, 2, 12, resource, 16)).is_ok(),
                resource <= 96 && resource % 8 == 0
            );
        }
        for sampler in (0..=124).step_by(4) {
            assert_eq!(
                decode(Gfx1030, &raw(code, 2, 12, 0, sampler)).is_ok(),
                sampler <= 100
            );
        }
    }
}

#[test]
fn legacy_lz_remains_separate_and_final_g16_forms_decode() {
    use xenora_decoder::Instruction;
    // Existing 2D four-channel legacy LZ encoding is unchanged.
    let mut bytes = raw(39, 2, 12, 0, 16);
    let first = u32::from_le_bytes(bytes[..4].try_into().unwrap()) | 0xe00 | 8;
    bytes[..4].copy_from_slice(&first.to_le_bytes());
    assert!(matches!(
        decode(Gfx1030, &bytes).unwrap()[0].instruction,
        Instruction::ImageSampleLz { .. }
    ));
    assert!(decode(Gfx1030, &raw(39, 2, 12, 0, 16)).is_err());
    for code in 235..=239 {
        assert!(decode(Gfx1030, &raw(code, 2, 12, 0, 16)).is_ok());
    }
}

#[test]
#[ignore = "requires native LLVM AMDGPU assembler"]
fn llvm_three_hundred_exact_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch8.s").to_owned();
    let mut expected = FIXTURE.to_vec();
    for (code, (words, _, _, _)) in CODES.into_iter().zip(LAYOUTS) {
        let padded = if words > 4 { 8 } else { words };
        for (address, data, resource, sampler) in
            [(0, 0, 0, 0), (256u16 - u16::from(padded), 255, 96, 100)]
        {
            let bytes = raw(code, address as u8, data, resource, sampler);
            source += &format!("{}\n", decode(Gfx1030, &bytes).unwrap()[0].instruction);
            expected.extend(bytes);
        }
    }
    let mut total = 0;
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
        for bytes in got.as_chunks::<8>().0 {
            let ins = decode(Gfx1030, bytes).unwrap();
            assert_eq!(
                ins[0].instruction.mnemonic().to_uppercase(),
                xenora_isa::meta::identify(bytes).unwrap().form.name
            );
        }
        total += got.len() / 8;
    }
    assert_eq!(total, 300);
    eprintln!("300 exact sample encodings compared with LLVM (150 per wave mode)");
}
