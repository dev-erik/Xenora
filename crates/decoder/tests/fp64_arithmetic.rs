// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
fn code(dst: u32, a: u32, b: u32) -> Vec<u8> {
    [0xd5680000 | dst, a | b << 9 | 128 << 18]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
#[test]
fn ldexp_pair_and_single_word_domains() {
    for field in 0..512 {
        assert_eq!(
            decode(Gfx1030, &code(254, field, 511)).is_ok(),
            (256..511).contains(&field)
        );
        assert_eq!(
            decode(Gfx1030, &code(254, 510, field)).is_ok(),
            field >= 256
        );
    }
    assert!(decode(Gfx1030, &code(255, 257, 259)).is_err());
    let valid = code(2, 257, 259);
    let got = decode(Gfx1030, &valid).unwrap();
    assert_eq!(got[0].byte_len, 8);
    assert_eq!(got[0].instruction.mnemonic(), "v_ldexp_f64");
    for cut in 1..8 {
        assert!(decode(Gfx1030, &valid[..cut]).is_err());
    }
    for bit in (8..16).chain(59..64) {
        let mut bad = valid.clone();
        bad[bit / 8] ^= 1 << (bit % 8);
        assert!(decode(Gfx1030, &bad).is_err());
    }
    let mut bad = valid;
    bad[6] ^= 4; // noncanonical unused SRC2
    assert!(decode(Gfx1030, &bad).is_err());
}

fn arithmetic_code(op: u32, dst: u32, src: [u32; 3]) -> Vec<u8> {
    [
        0xd4000000 | op << 16 | dst,
        src[0] | src[1] << 9 | src[2] << 18,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
#[test]
fn arithmetic_pair_domains_modifiers_and_lengths() {
    for op in [332, 352, 356, 357, 358, 359] {
        let sources = [257, 259, if matches!(op, 332 | 352) { 261 } else { 128 }];
        for position in 0..if matches!(op, 332 | 352) { 3 } else { 2 } {
            for selector in 0..512 {
                let mut src = sources;
                src[position] = selector;
                assert_eq!(
                    decode(Gfx1030, &arithmetic_code(op, 254, src)).is_ok(),
                    (256..511).contains(&selector),
                    "op={op} pos={position} src={selector}"
                );
            }
        }
        assert!(decode(Gfx1030, &arithmetic_code(op, 255, sources)).is_err());
        let valid = arithmetic_code(op, 2, sources);
        for cut in 1..8 {
            assert!(decode(Gfx1030, &valid[..cut]).is_err());
        }
        for bit in (8..16).chain(59..64) {
            let mut bad = valid.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            assert!(decode(Gfx1030, &bad).is_err());
        }
        if !matches!(op, 332 | 352) {
            assert!(decode(Gfx1030, &arithmetic_code(op, 2, [257, 259, 261])).is_err());
        }
    }
}

#[test]
#[ignore = "requires parent-coordinated native LLVM oracle run"]
fn llvm_fp64_seven_forms() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let mut rows = Vec::new();
    for (op, name) in [
        (332, "v_fma_f64"),
        (352, "v_div_fixup_f64"),
        (356, "v_add_f64"),
        (357, "v_mul_f64"),
        (358, "v_min_f64"),
        (359, "v_max_f64"),
        (360, "v_ldexp_f64"),
    ] {
        for (dst, a, b, c) in [
            (2u32, 1u32, 3u32, 5u32),
            (254, 254, 254, 254),
            (128, 127, 129, 131),
        ] {
            let pair = |r: u32| format!("v[{r}:{}]", r + 1);
            let mut asm = format!(
                "{name} {}, {}, {}",
                pair(dst),
                pair(a),
                if op == 360 { format!("v{b}") } else { pair(b) }
            );
            if matches!(op, 332 | 352) {
                asm.push_str(&format!(", {}", pair(c)));
            }
            // LLVM uses selector 128 (inline zero) in the unused source field.
            // The bounded decoder also accepts zero padding; neither is read.
            let sources = [
                a + 256,
                b + 256,
                if matches!(op, 332 | 352) {
                    c + 256
                } else {
                    128
                },
            ];
            rows.push((asm, arithmetic_code(op, dst, sources), name));
        }
    }
    let assembly = rows
        .iter()
        .map(|r| format!("{}\n", r.0))
        .collect::<String>();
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
        .write_all(assembly.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let encodings: Vec<Vec<u8>> = text
        .lines()
        .filter_map(|line| line.split_once("; encoding: ["))
        .map(|(_, bytes)| {
            bytes
                .trim_end_matches(']')
                .split(',')
                .map(|x| u8::from_str_radix(x.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(encodings.len(), rows.len());
    for (got, (asm, expected, name)) in encodings.iter().zip(rows) {
        assert_eq!(got, &expected, "{asm}");
        let decoded = decode(Gfx1030, got).unwrap();
        assert_eq!(decoded[0].instruction.mnemonic(), name);
        assert_eq!(decoded[0].byte_len, 8);
    }
}
