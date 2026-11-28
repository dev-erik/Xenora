// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../fused_reference.rs"]
mod reference;
use xenora_shader::{Architecture::Gfx1030, compile};
// (encoding family: 2/3/4=VOP2/VOP3/VOP3P, encoded opcode, canonical opcode)
const FORMS: &[(u32, u32, u32)] = &[
    (2, 6, 262),
    (2, 13, 269),
    (2, 43, 299),
    (2, 44, 300),
    (2, 45, 301),
    (2, 54, 310),
    (2, 55, 311),
    (2, 56, 312),
    (2, 60, 316),
    (3, 262, 262),
    (3, 299, 299),
    (3, 310, 310),
    (3, 320, 320),
    (3, 331, 331),
    (3, 843, 843),
    (4, 15, 1015),
    (4, 16, 1016),
    (4, 17, 1017),
    (4, 18, 1018),
];
fn half(op: u32) -> bool {
    matches!(op, 310 | 311 | 312 | 843)
}
fn packed(op: u32) -> bool {
    matches!(op, 316 | 1015..=1018)
}
fn implicit(op: u32) -> bool {
    matches!(op, 262 | 269 | 299 | 310 | 316)
}
fn old(dst: u32, a: u32, b: u32, c: u32) -> u32 {
    match dst {
        1 => a,
        2 => b,
        3 => c,
        255 => 0x13579bdf,
        _ => panic!("bad destination"),
    }
}
fn program(form: (u32, u32, u32), dst: u32, mask: u32, b: u32, c: u32, k: u32) -> Vec<u8> {
    let (family, encoded, op) = form;
    let mut w = vec![
        0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e0402ff, b, 0x7e0602ff, c,
    ];
    if dst == 255 {
        w.extend([0x7ffe02ff, 0x13579bdf]);
    }
    w.extend([0xbefe03ff, mask]);
    match family {
        2 => {
            w.push(encoded << 25 | dst << 17 | 2 << 9 | 257);
            if matches!(op, 300 | 301 | 311 | 312) {
                w.push(k);
            }
        }
        3 => w.extend([
            0xd4000000 | encoded << 16 | dst,
            257 | 258 << 9 | (if implicit(op) { 128 } else { 259 }) << 18,
        ]),
        4 => w.extend([
            0xcc004000 | encoded << 16 | dst,
            0x1a000000 | 257 | 258 << 9,
        ]),
        _ => unreachable!(),
    }
    w.extend([
        0xbefe03c1,
        0xe0702000,
        0x80010000 | dst << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}
fn expected(op: u32, dst: u32, mask: u32, input: &[u32], b: u32, c: u32, k: u32) -> Vec<u32> {
    input
        .iter()
        .enumerate()
        .map(|(lane, &a)| {
            let previous = old(dst, a, b, c);
            if mask & (1u32 << (lane % 32)) == 0 {
                return previous;
            }
            let (x, y, z) = match op {
                300 | 311 => (a, k, b),
                301 | 312 => (a, b, k),
                _ if implicit(op) => (a, b, previous),
                _ => (a, b, c),
            };
            let result = reference::fused_value(op, x, y, z);
            if half(op) {
                (previous & 0xffff0000) | (result & 65535)
            } else {
                result
            }
        })
        .collect()
}
fn nan32(x: u32) -> bool {
    x & 0x7fffffff > 0x7f800000
}
fn nan16(x: u32) -> bool {
    x & 0x7fff > 0x7c00
}
fn compare(op: u32, mask: u32, actual: &[u32], want: &[u32]) {
    assert_eq!(actual.len(), want.len());
    for (lane, (&a, &b)) in actual.iter().zip(want).enumerate() {
        if mask & (1u32 << (lane % 32)) == 0 || op == 269 {
            assert_eq!(a, b, "inactive/integer lane={lane} op={op}");
            continue;
        }
        if half(op) {
            assert_eq!(a >> 16, b >> 16, "retained high lane={lane} op={op}");
            assert!(
                a & 65535 == b & 65535 || (nan16(a) && nan16(b)),
                "low lane={lane} op={op}: {a:08x} != {b:08x}"
            );
        } else if packed(op) {
            for shift in [0, 16] {
                let (x, y) = ((a >> shift) & 65535, (b >> shift) & 65535);
                assert!(
                    x == y || (nan16(x) && nan16(y)),
                    "packed lane={lane} half={shift} op={op}: {a:08x} != {b:08x}"
                );
            }
        } else {
            assert!(
                a == b || (nan32(a) && nan32(b)),
                "lane={lane} op={op}: {a:08x} != {b:08x}"
            );
        }
    }
}
fn aliases(gpu: Option<&xenora_metal::NativeCompute>) {
    let rows = [
        (0x3f800001, 0x3f7ffffe, 0xbf800000, 0x3f800000),
        (0xaaaa3e00, 0xbbbb3956, 0xcccc0001, 0x0001),
        (0x80007c00, 0x3c000000, 0xfc008000, 0x7c00),
        (0x7f800001, 0, 0x80000000, 0x7fc00001),
    ];
    for &form in FORMS {
        for &(a, b, c, k) in &rows {
            for dst in [1, 2, 3, 255] {
                for mask in [u32::MAX, 0x80000005, 0] {
                    let input: Vec<_> = (0..35)
                        .map(|i| if i % 2 == 0 { a } else { a ^ 0x80008000 })
                        .collect();
                    let want = expected(form.2, dst, mask, &input, b, c, k);
                    let code = program(form, dst, mask, b, c, k);
                    compare(
                        form.2,
                        mask,
                        &xenora_ref::execute(&code, &input).unwrap(),
                        &want,
                    );
                    let shader = compile(Gfx1030, &code).unwrap();
                    if let Some(gpu) = gpu {
                        compare(
                            form.2,
                            mask,
                            &gpu.run_compiled_words(&shader, &input).unwrap(),
                            &want,
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn hand_answers_and_fused_half_counterexamples() {
    for &(op, a, b, c, want) in reference::FUSED_VECTORS {
        assert_eq!(
            reference::fused_value(op, a, b, c),
            want,
            "op={op} a={a:08x} b={b:08x} c={c:08x}"
        );
    }
    // Both signs lie just beyond a half midpoint; float FMA loses the perturbation.
    assert_eq!(reference::fused_value(843, 0xbe00, 0x3956, 0x8001), 0xbc01);
    assert_eq!(reference::fused_value(843, 0x3e00, 0x3956, 0), 0x3c00);
}
#[test]
fn compiles_all_forms_aliases_masks_and_partial_wave() {
    aliases(None);
}
#[test]
fn comparison_requires_retained_high_and_inactive_bits() {
    assert!(
        std::panic::catch_unwind(|| compare(310, u32::MAX, &[0xabcd7e01], &[0x12347e00])).is_err()
    );
    assert!(std::panic::catch_unwind(|| compare(310, 0, &[0x12347e01], &[0x12347e00])).is_err());
    compare(310, u32::MAX, &[0x12347e01], &[0x12347e00]);
}
fn sweeps(gpu: &xenora_metal::NativeCompute) {
    let halves: Vec<_> = (0..65536u32).map(|h| ((65535 - h) << 16) | h).collect();
    let mut floats: Vec<_> = (0..256u32)
        .flat_map(|e| {
            [0, 1, 0x3fffff, 0x400000, 0x400001, 0x7ffffe, 0x7fffff]
                .into_iter()
                .flat_map(move |m| [e << 23 | m, 0x80000000 | e << 23 | m])
        })
        .collect();
    let mut random = 0x6193b47du32;
    for _ in 0..8192 {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        floats.push(random);
    }
    for &form in FORMS {
        let h = half(form.2) || packed(form.2);
        let companions = if h {
            [
                (0x3c003956, 0xbc000001, 0x3956),
                (0x00018000, 0x80007bff, 0x8001),
                (0x7c007d01, 0xfc007e55, 0x7c01),
                (0x3bfe3c01, 0xbc003c00, 0xbc00),
            ]
        } else {
            [
                (0x3f7ffffe, 0xbf800000, 0x3f800001),
                (0x00800000, 1, 0x3f000000),
                (0x7f800000, 0xff800000, 0x7fc00001),
                (0xbf800001, 0x3f800000, 0x80000000),
            ]
        };
        for (b, c, k) in companions {
            // dst=3 makes implicit accumulation an independently selected constant.
            let code = program(form, 3, u32::MAX, b, c, k);
            let shader = compile(Gfx1030, &code).unwrap();
            for input in (if h { &halves } else { &floats }).chunks(4096) {
                let want = expected(form.2, 3, u32::MAX, input, b, c, k);
                compare(
                    form.2,
                    u32::MAX,
                    &gpu.run_compiled_words(&shader, input).unwrap(),
                    &want,
                );
            }
        }
    }
}
#[test]
#[ignore = "requires native Metal and both validation environment variables"]
fn native_fused_packed_aliases_and_sweeps() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    // Drive the native path directly from literal hand answers too, without
    // letting an error in expected() normalize both actual and expected alike.
    for &(op, a, b, c, want) in reference::FUSED_VECTORS {
        for &form in FORMS.iter().filter(|form| form.2 == op) {
            let (source_b, literal) = match op {
                300 | 311 => (c, b),
                301 | 312 => (b, c),
                _ => (b, 0),
            };
            let shader =
                compile(Gfx1030, &program(form, 3, u32::MAX, source_b, c, literal)).unwrap();
            let retained = if half(op) { c & 0xffff0000 } else { 0 };
            let input = vec![a; 35];
            compare(
                op,
                u32::MAX,
                &gpu.run_compiled_words(&shader, &input).unwrap(),
                &[want | retained; 35],
            );
        }
    }
    aliases(Some(&gpu));
    sweeps(&gpu);
}
