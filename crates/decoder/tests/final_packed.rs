// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
const ROWS: [(&str, [u32; 2], usize); 8] = [
    ("v_dot2c_f32_f16", [0x04100501, 0], 4),
    ("v_pk_fma_f16", [0xcc0e4008, 0x1c0e0501], 8),
    ("v_dot2_f32_f16", [0xcc134008, 0x1c0e0501], 8),
    ("v_fma_mix_f32", [0xcc200008, 0x040e0501], 8),
    ("v_fma_mixlo_f16", [0xcc210008, 0x040e0501], 8),
    ("v_fma_mixhi_f16", [0xcc220008, 0x040e0501], 8),
    ("v_div_fixup_f32", [0xd55f0008, 0x040e0501], 8),
    ("v_div_fixup_f16", [0xd75f0008, 0x040e0501], 8),
];
#[test]
fn eight_default_forms_and_truncation() {
    for (name, words, len) in ROWS {
        let bytes: Vec<_> = words
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .take(len)
            .collect();
        let decoded = decode(Gfx1030, &bytes).unwrap();
        assert!(decoded[0].instruction.to_string().starts_with(name));
        for cut in 1..len {
            assert!(decode(Gfx1030, &bytes[..cut]).is_err());
        }
        if len == 8 {
            for bit in (8..16).chain(59..64) {
                let mut changed = bytes.clone();
                changed[bit / 8] ^= 1 << (bit % 8);
                assert!(decode(Gfx1030, &changed).is_err(), "{name} bit={bit}");
            }
        }
    }
}

#[test]
#[ignore = "requires native LLVM"]
fn exact_llvm_default_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut child = Command::new("/opt/homebrew/opt/llvm/bin/llvm-mc")
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
            "--show-encoding",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let source = ROWS
        .iter()
        .map(|(n, _, _)| {
            format!(
                "{n} v8, v1, v2{}\n",
                if *n == "v_dot2c_f32_f16" { "" } else { ", v3" }
            )
        })
        .collect::<String>();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let actual: Vec<Vec<u8>> = text
        .lines()
        .filter_map(|l| l.split_once("; encoding: ["))
        .map(|(_, s)| {
            s.trim_end_matches(']')
                .split(',')
                .map(|x| u8::from_str_radix(x.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), ROWS.len());
    for (a, (n, w, len)) in actual.iter().zip(ROWS) {
        let expected: Vec<_> = w.into_iter().flat_map(u32::to_le_bytes).take(len).collect();
        assert_eq!(a, &expected, "{n}");
    }
}
