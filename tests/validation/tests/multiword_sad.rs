// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
fn mov(w: &mut Vec<u32>, r: u32, v: u32) {
    w.extend([0x7e0002ff | r << 17, v]);
}
fn bytes(w: Vec<u32>) -> Vec<u8> {
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}
fn prefix() -> Vec<u32> {
    let mut w = Vec::new();
    for r in (1..=12).chain(20..=24).chain(252..=255) {
        mov(&mut w, r, 0xffffffff);
    }
    mov(&mut w, 1, 0x04030201);
    mov(&mut w, 2, 0x08070605);
    mov(&mut w, 3, 0x04000200);
    w
}
fn sad(w: &mut Vec<u32>, op: u32, dst: u32, acc: u32) {
    w.extend([
        0xd4000000 | op << 16 | dst,
        257 | 259 << 9 | (256 + acc) << 18,
    ]);
}
fn finish(w: &mut Vec<u32>, r: u32) {
    w.extend([
        0xbefe03c1,
        0xe0702000,
        0x80010000 | r << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
}
fn check_literals(gpu: Option<&xenora_metal::NativeCompute>) {
    for (op, answers) in [
        (370, vec![0x00070003, 0x000f000b]),
        (371, vec![0x0001ffff, 0x00050003]),
        (373, vec![0xffffffff, 1, 3, 5]),
    ] {
        for dst in [1, 2, 3, 7, 8, 9, 252] {
            for mask in [0, 0xaaaaaaaa, 0xffffffff] {
                for (part, &answer) in answers.iter().enumerate() {
                    let mut w = prefix();
                    w.extend([0xbefe03ff, mask]);
                    sad(&mut w, op, dst, 8);
                    let r = dst + part as u32;
                    finish(&mut w, r);
                    let code = bytes(w);
                    let old = match r {
                        1 => 0x04030201,
                        2 => 0x08070605,
                        3 => 0x04000200,
                        _ => 0xffffffff,
                    };
                    let expected: Vec<u32> = (0..35)
                        .map(|lane| {
                            if mask & (1 << (lane % 32)) != 0 {
                                answer
                            } else {
                                old
                            }
                        })
                        .collect();
                    assert_eq!(xenora_ref::execute(&code, &[0; 35]).unwrap(), expected);
                    let shader = compile(Gfx1030, &code).unwrap();
                    if let Some(gpu) = gpu {
                        assert_eq!(gpu.run_compiled_words(&shader, &[0; 35]).unwrap(), expected);
                    }
                }
            }
        }
    }
}
#[test]
fn missing_source_words_and_reserved_destination_rejected() {
    for op in [370, 371, 373] {
        let count = if op == 373 { 4 } else { 2 };
        for missing in [1, 2, 3, 8, 8 + count - 1] {
            let mut w = Vec::new();
            for r in [1, 2, 3, 8, 9, 10, 11] {
                if r != missing {
                    mov(&mut w, r, 1);
                }
            }
            sad(&mut w, op, 20, 8);
            finish(&mut w, 20);
            let code = bytes(w);
            assert!(compile(Gfx1030, &code).is_err());
            assert!(xenora_ref::execute(&code, &[0; 4]).is_err());
        }
        let mut w = prefix();
        sad(&mut w, op, 0, 8);
        finish(&mut w, 1);
        let code = bytes(w);
        assert!(compile(Gfx1030, &code).is_err());
        assert!(xenora_ref::execute(&code, &[0; 4]).is_err());
    }
}
#[test]
fn pending_words_rejected_unless_exec_empty() {
    for op in [370, 371, 373] {
        let count = if op == 373 { 4 } else { 2 };
        for pending in [2, 8 + count - 1, 20 + count - 1] {
            for mask in [0, 0x80000005, u32::MAX] {
                let mut w = prefix();
                w.extend([0xe0302000, 0x80000000 | pending << 8, 0xbefe03ff, mask]);
                sad(&mut w, op, 20, 8);
                w.extend([0xbefe03c1, 0xbf8c3f70]);
                finish(&mut w, pending);
                let code = bytes(w);
                let actual = xenora_ref::execute(&code, &[42; 35]);
                let shader = compile(Gfx1030, &code);
                if mask == 0 {
                    assert_eq!(actual.unwrap(), vec![42; 35]);
                    shader.unwrap();
                } else {
                    assert!(actual.is_err());
                    assert!(shader.is_err());
                }
            }
        }
    }
}

#[test]
fn literal_answers_overlap_wrap_and_exec_merge() {
    check_literals(None);
}

#[test]
#[ignore = "requires native Metal with API and shader validation"]
fn native_multiword_sad_literals_aliases_wrap_and_masks() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    check_literals(Some(&gpu));
}
