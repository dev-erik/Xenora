// SPDX-License-Identifier: GPL-3.0-or-later
//! Original public-ISA encoding oracle, independent of production opcode helpers.
//! 13 unary operations in e32/e64 plus three e64 shifts: 29 forms, 116 LLVM rows.
use xenora_decoder::{Architecture::Gfx1030, Instruction, decode};

const OPS: &[(u16, &str)] = &[
    (387, "v_cvt_i32_f64"),
    (388, "v_cvt_f64_i32"),
    (399, "v_cvt_f32_f64"),
    (400, "v_cvt_f64_f32"),
    (405, "v_cvt_u32_f64"),
    (406, "v_cvt_f64_u32"),
    (407, "v_trunc_f64"),
    (408, "v_ceil_f64"),
    (409, "v_rndne_f64"),
    (410, "v_floor_f64"),
    (444, "v_frexp_exp_i32_f64"),
    (445, "v_frexp_mant_f64"),
    (446, "v_fract_f64"),
    (767, "v_lshlrev_b64"),
    (768, "v_lshrrev_b64"),
    (769, "v_ashrrev_i64"),
];
fn pair_input(op: u16) -> bool {
    !matches!(op, 388 | 400 | 406 | 767 | 768 | 769)
}
fn pair_output(op: u16) -> bool {
    !matches!(op, 387 | 399 | 405 | 444)
}
fn code(op: u16, wide: bool, dst: u8, a: u16, b: u16) -> Vec<u8> {
    let words = if wide {
        vec![
            0xd4000000 | u32::from(op) << 16 | u32::from(dst),
            u32::from(a) | u32::from(b) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7e000000 | u32::from(dst) << 17 | u32::from(op - 384) << 9 | u32::from(a)]
    };
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}
fn configs(op: u16) -> [(u8, u8, u8); 4] {
    [
        (0, 0, 2),
        (127, 127, 129),
        (128, 129, 127),
        (
            if pair_output(op) { 254 } else { 255 },
            if pair_input(op) { 254 } else { 255 },
            254,
        ),
    ]
}
fn check(op: u16, wide: bool, dst: u8, a: u8, b: u8, bytes: &[u8]) {
    let got = decode(Gfx1030, bytes).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].offset, 0);
    assert_eq!(got[0].byte_len, if wide { 8 } else { 4 });
    assert_eq!(
        got[0].instruction,
        Instruction::VectorWide {
            opcode: op,
            wide,
            dst,
            src0: a,
            src1: if op >= 767 { b } else { 128 },
        }
    );
}
#[test]
fn vector_wide_fields_pair_bounds_and_lengths() {
    let mut rows = 0;
    for &(op, _) in OPS {
        for wide in [false, true] {
            if op >= 767 && !wide {
                continue;
            }
            for (dst, a, b) in configs(op) {
                let bytes = code(
                    op,
                    wide,
                    dst,
                    u16::from(a) + 256,
                    if op >= 767 { u16::from(b) + 256 } else { 128 },
                );
                check(op, wide, dst, a, b, &bytes);
                for cut in 1..bytes.len() {
                    assert!(decode(Gfx1030, &bytes[..cut]).is_err());
                }
                rows += 1;
            }
            // Odd pairs are deliberately valid; only pair starts at 255 overflow.
            for src in 0..512 {
                let bytes = code(op, wide, 127, src, if op >= 767 { 383 } else { 128 });
                assert_eq!(
                    decode(Gfx1030, &bytes).is_ok(),
                    src >= 256 && (!pair_input(op) || src < 511),
                    "op={op} wide={wide} src={src}"
                );
            }
            for dst in [254, 255] {
                assert_eq!(
                    decode(
                        Gfx1030,
                        &code(op, wide, dst, 383, if op >= 767 { 383 } else { 128 })
                    )
                    .is_ok(),
                    !pair_output(op) || dst < 255
                );
            }
            if op >= 767 {
                for src in 0..512 {
                    assert_eq!(
                        decode(Gfx1030, &code(op, true, 127, 511, src)).is_ok(),
                        (256..511).contains(&src)
                    );
                }
            }
        }
    }
    assert_eq!(rows, 116);
}
#[test]
#[ignore = "requires native LLVM"]
fn exact_llvm_encodings_116_rows() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let reg = |n: u8, pair: bool| {
        if pair {
            format!("v[{}:{}]", n, u16::from(n) + 1)
        } else {
            format!("v{n}")
        }
    };
    let mut rows = Vec::new();
    for &(op, name) in OPS {
        for wide in [false, true] {
            if op >= 767 && !wide {
                continue;
            }
            for (dst, a, b) in configs(op) {
                let suffix = if op >= 767 {
                    ""
                } else if wide {
                    "_e64"
                } else {
                    "_e32"
                };
                let mut asm = format!(
                    "{name}{suffix} {}, {}",
                    reg(dst, pair_output(op)),
                    reg(a, pair_input(op))
                );
                if op >= 767 {
                    asm.push_str(&format!(", {}", reg(b, true)));
                }
                rows.push((
                    asm,
                    code(
                        op,
                        wide,
                        dst,
                        u16::from(a) + 256,
                        if op >= 767 { u16::from(b) + 256 } else { 128 },
                    ),
                    op,
                    wide,
                    dst,
                    a,
                    b,
                ));
            }
        }
    }
    assert_eq!(rows.len(), 116);
    let mut child = Command::new(std::path::Path::new(&bin).join("llvm-mc"))
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
            "-show-encoding",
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
        .write_all(
            rows.iter()
                .map(|r| format!("{}\n", r.0))
                .collect::<String>()
                .as_bytes(),
        )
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
        .map(|(_, r)| {
            r.trim_end_matches(']')
                .split(',')
                .map(|x| u8::from_str_radix(x.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), 116);
    for (got, (asm, want, op, wide, dst, a, b)) in actual.iter().zip(rows) {
        assert_eq!(got, &want, "{asm}");
        check(op, wide, dst, a, b, got);
    }
}
