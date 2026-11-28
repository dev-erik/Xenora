// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, DecodeErrorKind, decode};
const ROWS: [(&str, [u32; 2], usize); 3] = [
    ("v_mullit_f32", [0xd5500008, 0x040e0501], 8),
    ("v_cvt_pk_u8_f32", [0xd55e0008, 0x040e0501], 8),
    ("v_trig_preop_f64", [0xd5740008, 0x02020701], 8),
];
#[test]
fn unresolved_semantics_are_named_and_never_silently_accepted() {
    for (name, words, _) in ROWS.into_iter().take(2) {
        let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let error = decode(Gfx1030, &bytes).unwrap_err();
        assert!(
            matches!(error.kind, DecodeErrorKind::UnsupportedForm { mnemonic, detail } if mnemonic == name && detail.contains("unresolved")),
            "{error:?}"
        );
        for cut in 4..8 {
            assert!(matches!(
                decode(Gfx1030, &bytes[..cut]).unwrap_err().kind,
                DecodeErrorKind::Truncated { needed: 8, .. }
            ));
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
    let source = "v_mullit_f32 v8, v1, v2, v3\nv_cvt_pk_u8_f32 v8, v1, v2, v3\nv_trig_preop_f64 v[8:9], v[1:2], v3\n";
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
