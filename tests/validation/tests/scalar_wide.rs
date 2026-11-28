// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
const OPS: &[u16] = &[
    4, 6, 8, 12, 14, 16, 18, 20, 22, 24, 28, 30, 59, 267, 271, 273, 275, 277, 279, 281, 283, 285,
    287, 289, 291, 293, 297, 298, 530, 531,
];
fn program(op: u16, a: u64, b: u64, dst: u32, flag: bool, part: u32) -> Vec<u8> {
    let mut w = Vec::new();
    for (reg, value) in [
        (8, a as u32),
        (9, (a >> 32) as u32),
        (12, b as u32),
        (13, (b >> 32) as u32),
        (20, 0x13579bdf),
        (21, 0xfedcba98),
    ] {
        w.extend([0xbe8003ff | reg << 16, value]);
    }
    w.push(if flag { 0xbf068080 } else { 0xbf068180 });
    w.push(if op < 256 {
        0xbe800000 | dst << 16 | u32::from(op) << 8 | 8
    } else if op < 512 {
        0x80000000 | u32::from(op - 256) << 23 | dst << 16 | 12 << 8 | 8
    } else {
        0xbf000000 | u32::from(op - 512) << 16 | 12 << 8 | 8
    });
    // Snapshot SCC into an ordinary SGPR using cselect, then export one word.
    w.push(0x85188281);
    let src = if part == 2 { 24 } else { dst + part };
    w.extend([
        0x7e020200 | src,
        0xe0702000,
        0x80010100,
        0xbbfd0000,
        0xbf810000,
    ]);
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}
fn check(gpu: Option<&xenora_metal::NativeCompute>) {
    let data = [
        (0u64, 0u64),
        (u64::MAX, 63),
        (0x8000000000000001, 0x003f003f),
        (0x0123456789abcdef, 0x00400001),
        (0xaaaaaaaa55555555, 0x007f0020),
        (1 << 32, 32),
        (0x7fffffffffffffff, 0x0001003f),
        (0xfedcba9876543210, 0x001f0021),
    ];
    for &op in OPS {
        for &(a, b) in &data {
            for dst in [8, 12, 20] {
                for flag in [false, true] {
                    for part in 0..3 {
                        let code = program(op, a, b, dst, flag, part);
                        let expected = xenora_ref::execute(&code, &[0; 35]).unwrap();
                        let shader = compile(Gfx1030, &code).unwrap();
                        if let Some(gpu) = gpu {
                            assert_eq!(
                                gpu.run_compiled_words(&shader, &[0; 35]).unwrap(),
                                expected,
                                "op={op} a={a:x} b={b:x} dst={dst} flag={flag} part={part}"
                            );
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn reference_and_compile() {
    check(None);
}
#[test]
#[ignore = "requires native Metal"]
fn native_scalar_pairs() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    check(Some(&xenora_metal::NativeCompute::new().unwrap()));
}
#[test]
fn reserved_uninitialized_and_empty_conditional() {
    let mut code = program(4, 0, 0, 0, false, 0);
    assert!(compile(Gfx1030, &code).is_err());
    assert!(xenora_ref::execute(&code, &[0]).is_err());
    code = program(4, 0, 0, 20, false, 0);
    code.drain(8..16);
    assert!(compile(Gfx1030, &code).is_err());
    assert!(xenora_ref::execute(&code, &[0]).is_err());
    code = program(6, 0, 0, 20, false, 0);
    code.drain(..16);
    assert!(compile(Gfx1030, &code).is_ok());
    assert!(xenora_ref::execute(&code, &[0]).is_ok());
}

#[test]
fn fixed_pair_answers() {
    // Hand-calculated results, including SCC preservation and zero-width extraction.
    for (op, a, b, flag, lo, hi, condition) in [
        (4, 0x123456789abcdef0, 0, false, 0x9abcdef0, 0x12345678, 2),
        (6, 0x123456789abcdef0, 0, false, 0x13579bdf, 0xfedcba98, 2),
        (8, u64::MAX, 0, true, 0, 0, 2),
        (12, 1, 0, false, 0, 0x80000000, 2),
        (14, 0, 0, false, 64, 0xfedcba98, 1),
        (16, u64::MAX, 0, false, 64, 0xfedcba98, 1),
        (18, u64::MAX, 0, true, u32::MAX, 0xfedcba98, 1),
        (20, 1 << 32, 0, false, 32, 0xfedcba98, 2),
        (24, u64::MAX, 0, true, u32::MAX, 0xfedcba98, 1),
        (59, 0x80000001, 0, false, 3, 0xc0000000, 2),
        (287, 1, 63, false, 0, 0x80000000, 1),
        (291, 0x8000000000000000, 63, false, u32::MAX, u32::MAX, 1),
        (293, 63, 1, true, 0xfffffffe, u32::MAX, 1),
        (297, u64::MAX, 0, false, 0, 0, 2),
        (
            298,
            0x8000000000000000,
            0x0001003f,
            false,
            u32::MAX,
            u32::MAX,
            1,
        ),
        (530, 0x100000000, 0, false, 0x13579bdf, 0xfedcba98, 2),
        (531, 0x100000000, 0, false, 0x13579bdf, 0xfedcba98, 1),
    ] {
        for (part, expected) in [lo, hi, condition].into_iter().enumerate() {
            let code = program(op, a, b, 20, flag, part as u32);
            assert_eq!(
                xenora_ref::execute(&code, &[0]).unwrap(),
                vec![expected],
                "op={op} part={part}"
            );
        }
    }
}
