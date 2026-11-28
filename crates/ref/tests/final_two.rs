// SPDX-License-Identifier: GPL-3.0-or-later
// Original cases from the bounded contract and public numerical measurement
// tables in AnyPS5 PRs 501, 2046 and 2839; no emulator implementation used.
fn program(op: u32, a: u32, b: u32, c: u32, dst: u32) -> Vec<u8> {
    [
        0x7e0202ff,
        a,
        0x7e0402ff,
        b,
        0x7e0602ff,
        c,
        0xd4000000 | op << 16 | dst,
        257 | 258 << 9 | 259 << 18,
        0xe0702000,
        0x80010000 | dst << 8,
        0xbbfd0000,
        0xbf810000,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
fn check(op: u32, a: u32, b: u32, c: u32, expected: u32) {
    for dst in 1..=4 {
        let actual = xenora_ref::execute(&program(op, a, b, c, dst), &[0; 32])
            .unwrap_or_else(|e| panic!("opcode {op}: {e:?}"));
        assert_eq!(
            actual,
            vec![expected; 32],
            "op={op} a={a:08x} b={b:08x} c={c:08x} dst={dst}"
        );
    }
}
#[test]
fn decode_and_execute_final_two() {
    check(
        336,
        2f32.to_bits(),
        3f32.to_bits(),
        1f32.to_bits(),
        6f32.to_bits(),
    );
    check(350, 1.5f32.to_bits(), 1, 0x12345678, 0x12340278);
}
#[test]
fn mullit_special_priority_and_flush() {
    let one = 1f32.to_bits();
    for b in [0xff7fffff, 0xff800000, 0x7fc12345, 0xff812345] {
        check(336, 0, b, one, 0xff7fffff);
    }
    for c in [
        0, 0x80000000, 1, 0x007fffff, 0x80000001, 0xbf800000, 0xff800000, 0x7fc12345, 0xff812345,
    ] {
        check(336, 0, one, c, 0xff7fffff);
    }
    for (a, b) in [
        (0, 0x7f800000),
        (0x80000000, one),
        (0x7f812345, 0),
        (0x7f800000, 1),
        (0xbfc00000, 1),
        (1, 0x7f800000),
    ] {
        check(336, a, b, one, 0);
    }
    for a in [0x7f812345, 0xff812345, 0x7fc12345, 0xffc12345] {
        check(336, a, one, one, a | 0x00400000);
    }
    check(336, one, 0xff7ffffe, one, 0xff7ffffe);
    check(336, one, one, 0x7f800000, one);
    check(336, 0x7f7fffff, 0x40000000, one, 0x7f800000);
    check(336, 0xff7fffff, 0x40000000, one, 0xff800000);
}
#[test]
fn mullit_unbounded_exponent_rounding_boundary() {
    for (a, b, expected) in [
        (0x00800001, 0x3f7ffffe, 0x00800000),
        (0x008003e6, 0x3f7ff834, 0x00800000),
        (0x008005a8, 0x3f7ff4b0, 0x00800000),
        (0x00f80000, 0x3f042108, 0x00800000), // exact halfway, even rounds up
        (0x008005a9, 0x3f7ff4ae, 0),
        (0x00800f95, 0x3f7fe0d9, 0), // f32 subnormal rounding would give min normal
        (0x00800001, 0x3f7ffffd, 0),
        (0x00ffffff, 0x3f000000, 0),
        (0x00800000, 0x00800000, 0),
        (0x3f800001, 0x3fc00000, 0x3fc00002), // normal halfway rounds to even
    ] {
        for sign in [0, 0x80000000] {
            check(336, a | sign, b, 0x3f800000, expected | sign);
        }
    }
}
#[test]
fn packed_byte_saturation_rounding_and_selection() {
    for (a, expected) in [
        (0x7f812345, 0),
        (0xffc12345, 0),
        (0, 0),
        (0x80000000, 0),
        (1, 0),
        (0xbf800000, 0),
        (0xff800000, 0),
        (0x7f800000, 255),
        (0.5f32.to_bits(), 0),
        (1.5f32.to_bits(), 2),
        (2.5f32.to_bits(), 2),
        (0.5f32.to_bits() - 1, 0),
        (0.5f32.to_bits() + 1, 1),
        (254.5f32.to_bits(), 254),
        (254.5f32.to_bits() + 1, 255),
        (255f32.to_bits(), 255),
        (256f32.to_bits(), 255),
    ] {
        for selector in [0, 1, 2, 3, 4, 0xffffffff] {
            let shift = (selector & 3) * 8;
            check(
                350,
                a,
                selector,
                0xa17bc35d,
                (0xa17bc35d & !(255 << shift)) | expected << shift,
            );
        }
    }
}
#[test]
fn rejects_nondefault_modifiers_sources_and_truncation() {
    for op in [336, 350] {
        let base = program(op, 0x3f800000, 0x3f800000, 0x3f800000, 4);
        for bit in [8, 9, 10, 11, 12, 13, 14, 15] {
            let mut code = base.clone();
            code[24 + bit / 8] |= 1 << (bit % 8);
            assert!(xenora_ref::execute(&code, &[0; 32]).is_err());
        }
        for bit in 27..32 {
            let mut code = base.clone();
            code[28 + bit / 8] |= 1 << (bit % 8);
            assert!(xenora_ref::execute(&code, &[0; 32]).is_err());
        }
        for source in 0..3 {
            let mut code = base.clone();
            let tail = (257 | 258 << 9 | 259 << 18) & !(511u32 << (9 * source));
            code[28..32].copy_from_slice(&tail.to_le_bytes());
            assert!(xenora_ref::execute(&code, &[0; 32]).is_err());
        }
        assert!(xenora_ref::execute(&base[..28], &[0; 32]).is_err());
    }
}
