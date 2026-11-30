// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, MemoryControlOp, decode};
const FIXTURE: &[u8] = include_bytes!("../../../fixtures/rdna2/memory-batch9-extra.bin");
const RAW: &[u32] = &[
    0xf0743300, 0x402, 0xf0783100, 0x402, 0xf07c3100, 0x402, 0xdac00104, 0x400, 0xdac40104,
    0x04000000, 0xe1c40000, 0, 0xe1c80000, 0, 0xf47c0000, 0, 0xf4800000, 0, 0xbf930000, 0xbfa00001,
    0xbcfd0000, 0xbd7d0000, 0xbfa30000, 0x7e003600, 0xd59b0000, 0x02010080,
];
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
#[test]
fn exact_sixteen_identities_and_truncation() {
    assert_eq!(FIXTURE, bytes(RAW));
    let decoded = decode(Gfx1030, FIXTURE).unwrap();
    assert_eq!(decoded.len(), 16);
    for ins in decoded {
        let raw = &FIXTURE[ins.offset..ins.offset + usize::from(ins.byte_len)];
        let meta = xenora_isa::meta::identify(raw).unwrap();
        assert_eq!(
            xenora_decoder::SEMANTIC_FORMS
                .iter()
                .filter(|f| **f == (meta.form.name, meta.form.family))
                .count(),
            1
        );
        for n in 1..raw.len() {
            assert!(decode(Gfx1030, &raw[..n]).is_err());
        }
    }
}
#[test]
fn image_float_spans_masks_returns_and_reserved_fields() {
    for op in 29..=31u32 {
        let mask = if op == 29 { 3 } else { 1 };
        for returning in [false, true] {
            for data in [0, 2, 254, 255] {
                let first = 0xf0001000 | op << 18 | mask << 8 | u32::from(returning) << 13;
                let result = decode(Gfx1030, &bytes(&[first, 2 | data << 8]));
                assert_eq!(result.is_ok(), op != 29 || data != 255);
                if let Ok(ins) = result {
                    assert!(
                        matches!(ins[0].instruction,Instruction::ImageMemory{returning:r,..} if r==returning)
                    );
                }
                for bit in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 15, 16, 17, 25] {
                    assert!(
                        decode(Gfx1030, &bytes(&[first ^ (1 << bit), 0x402])).is_err(),
                        "image{op} bit{bit}"
                    );
                }
            }
        }
    }
}
#[test]
fn addtid_uses_only_offset16_and_one_data_register() {
    for store in [false, true] {
        let first = if store { 0xdac00000 } else { 0xdac40000 };
        for data in [0u32, 2, 255] {
            for offset in [0u32, 4, 260, 65535] {
                let second = data << if store { 8 } else { 24 };
                assert!(
                    matches!(decode(Gfx1030,&bytes(&[first|offset,second])).unwrap()[0].instruction,Instruction::LocalAddTid{data:d,offset:o,store:s} if u32::from(d)==data&&u32::from(o)==offset&&s==store)
                );
                for bit in 0..32 {
                    if (if store { 8..16 } else { 24..32 }).contains(&bit) {
                        continue;
                    }
                    assert!(decode(Gfx1030, &bytes(&[first | offset, second | 1 << bit])).is_err());
                }
                for bit in [16, 17] {
                    assert!(decode(Gfx1030, &bytes(&[first | offset | 1 << bit, second])).is_err());
                }
            }
        }
    }
}
#[test]
fn canonical_controls_and_immediate_admission() {
    for (raw, valid) in [
        (0xbfa00000, false),
        (0xbfa00001, true),
        (0xbfa00002, true),
        (0xbfa00003, true),
        (0xbfa00004, false),
        (0xbfa30000, true),
        (0xbfa3ffff, false),
        (0xbcfd0000, true),
        (0xbcfd0001, false),
        (0xbc800000, false),
        (0xbd7d0000, true),
        (0xbd7d0001, false),
        (0xbd000000, false),
        (0xbf930000, true),
        (0xbf930001, false),
    ] {
        assert_eq!(decode(Gfx1030, &bytes(&[raw])).is_ok(), valid, "{raw:x}");
    }
    for op in MemoryControlOp::ALL {
        let (first, second, _) = op.encoding();
        let first = first | u32::from(op == MemoryControlOp::InstPrefetch);
        let mut words = vec![first];
        words.extend(second);
        assert!(decode(Gfx1030, &bytes(&words)).is_ok());
        if second.is_some() {
            for bit in 0..32 {
                let mut bad = words.clone();
                bad[1] ^= 1 << bit;
                assert!(
                    decode(Gfx1030, &bytes(&bad)).is_err(),
                    "{op:?} secondbit{bit}"
                );
            }
        }
    }
}
#[test]
#[ignore = "requires native LLVM AMDGPU assembler"]
fn llvm_exact_extra_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut source = include_str!("../../../fixtures/rdna2/memory-batch9-extra.s").to_owned();
    let mut expected = FIXTURE.to_vec();
    let mut count = 16;
    let mut append = |w: Vec<u32>| {
        let b = bytes(&w);
        source += &format!("{}\n", decode(Gfx1030, &b).unwrap()[0].instruction);
        expected.extend(b);
        count += 1;
    };
    for op in 29..=31u32 {
        for ret in [0, 1] {
            for d in [0, 254] {
                for a in [0, 255] {
                    for r in [0, 96] {
                        append(vec![
                            0xf0001000 | op << 18 | (if op == 29 { 3 } else { 1 }) << 8 | ret << 13,
                            a | d << 8 | (r / 4) << 16,
                        ]);
                    }
                }
            }
        }
    }
    for op in [176u32, 177] {
        for d in [0, 2, 255] {
            for offset in [0, 4, 260, 65535] {
                append(vec![
                    0xd8000000 | op << 18 | offset,
                    d << if op == 176 { 8 } else { 24 },
                ]);
            }
        }
    }
    for mode in [2, 3] {
        append(vec![0xbfa00000 | mode]);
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
    assert_eq!(count, 90);
    eprintln!("{} exact extra encodings compared with LLVM", count * 2);
}
