// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};
fn encoded(store: bool, reg: u32, scalar: u32, offset: i16) -> Vec<u8> {
    [
        0xdc588000 | (u32::from(store) << 18) | (u32::from(offset as u16) & 4095),
        (scalar << 16) | if store { reg << 8 } else { reg << 24 },
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
#[test]
fn operands_and_reserved_fields() {
    for store in [false, true] {
        for reg in [0, 2, 3, 8, 127, 255] {
            for scalar in [0, 2, 100] {
                for offset in [-2048, -1, 0, 1, 2047] {
                    let b = encoded(store, reg, scalar, offset);
                    assert!(
                        matches!(decode(Gfx1030,&b).unwrap()[0].instruction, Instruction::GlobalAddTid{store:s,data,saddr,offset:o} if s==store && u32::from(data)==reg && u32::from(saddr)==scalar && o==offset)
                    );
                }
            }
        }
    }
    for store in [false, true] {
        for bit in [12, 13, 16, 17, 25, 32, 39, 55]
            .into_iter()
            .chain(if store { 56..64 } else { 40..48 })
        {
            let mut b = encoded(store, 3, 0, 0);
            b[bit / 8] |= 1 << (bit % 8);
            assert!(decode(Gfx1030, &b).is_err(), "store={store} bit={bit}");
        }
        assert!(decode(Gfx1030, &encoded(store, 3, 0, 0)[..7]).is_err());
    }
}
#[test]
#[ignore = "requires native LLVM"]
fn llvm_exact_both_wave_modes() {
    use std::{
        fmt::Write as _,
        io::Write as _,
        process::{Command, Stdio},
    };
    let mut asm = String::new();
    let mut expected = vec![];
    for store in [false, true] {
        for reg in [3, 8, 127, 255] {
            for scalar in [0, 2, 100] {
                for offset in [-2048, -1, 0, 1, 1792, 1920, 2047] {
                    writeln!(
                        asm,
                        "global_{}_dword_addtid v{reg}, s[{scalar}:{}] offset:{offset}",
                        if store { "store" } else { "load" },
                        scalar + 1
                    )
                    .unwrap();
                    expected.extend(encoded(store, reg, scalar, offset));
                }
            }
        }
    }
    let llvm = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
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
            .write_all(asm.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let actual: Vec<u8> = String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once("encoding: ["))
            .flat_map(|(_, t)| {
                t.split(']')
                    .next()
                    .unwrap()
                    .split(',')
                    .map(|v| u8::from_str_radix(v.trim().trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        assert_eq!(actual, expected, "{wave}");
    }
    assert_eq!(expected.len() / 8 * 2, 336);
}
