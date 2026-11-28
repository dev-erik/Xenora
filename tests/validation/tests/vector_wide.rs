// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
const OPS: [u32; 16] = [
    387, 388, 399, 400, 405, 406, 407, 408, 409, 410, 444, 445, 446, 767, 768, 769,
];
fn forms() -> impl Iterator<Item = (u32, bool)> {
    OPS.into_iter().flat_map(|op| {
        [true, false]
            .into_iter()
            .filter(move |&wide| wide || op < 767)
            .map(move |wide| (op, wide))
    })
}
fn pair_in(op: u32) -> bool {
    !matches!(op, 388 | 400 | 406 | 767..=769)
}
fn pair_out(op: u32) -> bool {
    !matches!(op, 387 | 399 | 405 | 444)
}
fn encoding(op: u32, wide: bool, dst: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            0xd4000000 | op << 16 | dst,
            (256 + a) | (if op >= 767 { 256 + b } else { 128 }) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7e000000 | dst << 17 | (op - 384) << 9 | (256 + a)]
    }
}
fn mov(words: &mut Vec<u32>, dst: u32, value: u32) {
    words.extend([0x7e0002ff | dst << 17, value]);
}
// Each projection executes the same operation and observes one destination word.
fn program(
    op: u32,
    wide: bool,
    dst: u32,
    mask: u32,
    x: u64,
    y: u64,
    high: bool,
) -> (Vec<u8>, usize) {
    let mut w = Vec::new();
    for (r, v) in [
        (1, x as u32),
        (2, (x >> 32) as u32),
        (3, y as u32),
        (4, (y >> 32) as u32),
        (5, 0x13579bdf),
        (6, 0x2468ace0),
        (254, 0x13579bdf),
        (255, 0x2468ace0),
    ] {
        mov(&mut w, r, v);
    }
    w.extend([0xbefe03ff, mask]);
    let offset = w.len() * 4;
    w.extend(encoding(op, wide, dst, 1, 3));
    w.extend([
        0xbefe03c1,
        0xe0702000,
        0x80010000 | (dst + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    (w.into_iter().flat_map(u32::to_le_bytes).collect(), offset)
}
fn old(dst: u32, x: u64, y: u64) -> u32 {
    match dst {
        1 => x as u32,
        2 => (x >> 32) as u32,
        3 => y as u32,
        4 => (y >> 32) as u32,
        5 | 254 => 0x13579bdf,
        _ => 0x2468ace0,
    }
}
fn check(gpu: Option<&xenora_metal::NativeCompute>) {
    // Literal answers, including ties, subnormals, signed zero and shift masking.
    let rows: &[(u32, u64, u64, u64)] = &[
        (387, 0x400c000000000000, 0, 3),
        (388, 0xfffffffd, 0, 0xc008000000000000),
        (399, 0x3ff0000010000000, 0, 0x3f800000),
        (400, 0x80000000, 0, 0x8000000000000000),
        (405, 0xbff0000000000000, 0, 0),
        (406, 0xffffffff, 0, 0x41efffffffe00000),
        (407, 0xbfe0000000000000, 0, 0x8000000000000000),
        (408, 0x3fe0000000000000, 0, 0x3ff0000000000000),
        (409, 0x4004000000000000, 0, 0x4000000000000000),
        (410, 0xbfe0000000000000, 0, 0xbff0000000000000),
        (444, 1, 0, (-1073i32) as u32 as u64),
        (445, 1, 0, 0x3fe0000000000000),
        (446, 0xbfd0000000000000, 0, 0x3fe8000000000000),
        (767, 65, 0x8000000000000001, 2),
        (768, 65, 0x8000000000000001, 0x4000000000000000),
        (769, 65, 0x8000000000000001, 0xc000000000000000),
        (387, 0x7ff8000000000001, 0, 0),
        (405, 0x7ff0000000000000, 0, 0xffffffff),
        (445, 0x8000000000000000, 0, 0x8000000000000000),
        (446, 0x8000000000000000, 0, 0),
        (407, 0x7ff0000000000001, 0, 0x7ff8000000000001),
    ];
    for &(op, x, y, answer) in rows {
        for (_, wide) in forms().filter(|&(o, _)| o == op) {
            for dst in [1, 2, 3, 5, 254] {
                for mask in [u32::MAX, 0x80000005, 0] {
                    for high in [false, true].into_iter().filter(|&h| !h || pair_out(op)) {
                        let (code, _) = program(op, wide, dst, mask, x, y, high);
                        let expected: Vec<u32> = (0..35)
                            .map(|lane| {
                                if mask & (1 << (lane % 32)) != 0 {
                                    (answer >> (32 * u32::from(high))) as u32
                                } else {
                                    old(dst + u32::from(high), x, y)
                                }
                            })
                            .collect();
                        assert_eq!(
                            xenora_ref::execute(&code, &[0; 35]).unwrap(),
                            expected,
                            "op={op} wide={wide} dst={dst} high={high}"
                        );
                        let shader = compile(Gfx1030, &code).unwrap();
                        if let Some(gpu) = gpu {
                            assert_eq!(
                                gpu.run_compiled_words(&shader, &[0; 35]).unwrap(),
                                expected
                            );
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn known_answers_aliases_masks_partial_wave() {
    assert_eq!(forms().count(), 29);
    check(None);
}
// Runtime data makes each compiled shader cover thousands of inputs.
fn runtime_program(op: u32, wide: bool, companion: u64, high: bool) -> Vec<u8> {
    let mut words = Vec::new();
    let input_register = if pair_in(op) { 2 } else { 1 };
    if pair_in(op) {
        mov(&mut words, 1, companion as u32);
    } else {
        mov(&mut words, 2, 0x55555555);
    }
    if op >= 767 {
        mov(&mut words, 3, companion as u32);
        mov(&mut words, 4, (companion >> 32) as u32);
    }
    words.extend([0xe0302000, 0x80000000 | input_register << 8, 0xbf8c3f70]);
    // v2 overlaps the high source word for pair inputs, and is odd-pair-adjacent.
    words.extend(encoding(op, wide, 2, 1, 3));
    words.extend([
        0xe0702000,
        0x80010000 | (2 + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}
fn sweep(gpu: Option<&xenora_metal::NativeCompute>) {
    let mut seed = 0x243f6a88u32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut high_words = Vec::new();
    for exponent in 0..2048u32 {
        for sign in [0, 0x80000000] {
            high_words.push(sign | exponent << 20 | (random() & 0xfffff));
        }
    }
    // A second batch covers mantissa boundaries, zeros, infinities, sNaNs and qNaNs,
    // followed by deterministic random words. Only companion zero needs this batch.
    let mut extra = Vec::new();
    for exponent in [0, 1, 1022, 1023, 1024, 2046, 2047] {
        for sign in [0, 0x80000000] {
            for mantissa in [0, 1, 0x7ffff, 0x80000, 0x80001, 0xffffe, 0xfffff] {
                extra.push(sign | exponent << 20 | mantissa);
            }
        }
    }
    while extra.len() < 4096 {
        extra.push(random());
    }
    let mut low_words = Vec::new();
    for exponent in 0..256u32 {
        for sign in [0, 0x80000000] {
            for mantissa in [0, 1, 0x3fffff, 0x400000, 0x400001, 0x7ffffe, 0x7fffff] {
                low_words.push(sign | exponent << 23 | mantissa);
            }
        }
    }
    while low_words.len() < 4096 {
        low_words.push(random());
    }
    let counts: Vec<u32> = (0..4096)
        .map(|i| if i < 128 { i } else { random() })
        .collect();
    let mut dispatches = 0;
    for (op, wide) in forms() {
        let companions: &[u64] = if pair_in(op) {
            &[0, 1, 0xffffffff, 0x55555555]
        } else if op >= 767 {
            &[0, u64::MAX, 0x8000000000000001, 0x55555555aaaaaaaa]
        } else {
            &[0]
        };
        for &companion in companions {
            for high in [false, true].into_iter().filter(|&h| !h || pair_out(op)) {
                let code = runtime_program(op, wide, companion, high);
                let shader = compile(Gfx1030, &code).unwrap();
                let mut batches = vec![if pair_in(op) {
                    &high_words
                } else if op >= 767 {
                    &counts
                } else {
                    &low_words
                }];
                if pair_in(op) && companion == 0 {
                    batches.push(&extra);
                }
                for batch in batches {
                    for input in batch.chunks(4096) {
                        let expected = xenora_ref::execute(&code, input).unwrap();
                        if let Some(gpu) = gpu {
                            assert_eq!(
                                gpu.run_compiled_words(&shader, input).unwrap(),
                                expected,
                                "op={op} wide={wide} companion={companion:x} high={high}"
                            );
                        }
                        dispatches += 1;
                    }
                }
            }
        }
    }
    assert_eq!(dispatches, 196);
}
#[test]
fn deterministic_all_exponents() {
    sweep(None);
}
#[test]
fn rejects_bad_fields_boundaries_and_missing_words() {
    for (op, wide) in forms() {
        let (code, offset) = program(op, wide, 5, u32::MAX, 0, 0, false);
        let reject = |bad: Vec<u8>| {
            assert!(compile(Gfx1030, &bad).is_err(), "compiler op={op}");
            assert!(
                xenora_ref::execute(&bad, &[0; 35]).is_err(),
                "reference op={op}"
            );
        };
        if wide {
            for bit in (8..16).chain(59..64) {
                let mut bad = code.clone();
                bad[offset + bit / 8] ^= 1 << (bit % 8);
                reject(bad);
            }
            for field in [1, 2] {
                if field == 1 && op >= 767 {
                    continue;
                }
                let mut bad = code.clone();
                bad[offset + 4 + field * 9 / 8] ^= 1 << (field * 9 % 8);
                reject(bad);
            }
        }
        for (dst, a, b) in [(255, 1, 3), (5, 255, 3), (5, 1, 255)] {
            if !(dst == 255 && pair_out(op) || a == 255 && pair_in(op) || b == 255 && op >= 767) {
                continue;
            }
            let mut bad = code.clone();
            let e: Vec<u8> = encoding(op, wide, dst, a, b)
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect();
            bad[offset..offset + e.len()].copy_from_slice(&e);
            reject(bad);
        }
        let mut bad = code.clone();
        bad.drain(0..8);
        reject(bad);
        if pair_in(op) {
            let mut bad = code.clone();
            bad.drain(8..16);
            reject(bad);
        }
        if op >= 767 {
            let mut bad = code.clone();
            bad.drain(24..32);
            reject(bad);
        }
        if pair_out(op) {
            let (mut bad, _) = program(op, wide, 5, 5, 0, 0, false);
            bad.drain(40..48);
            reject(bad);
        }
        let mut bad = code.clone();
        let e: Vec<u8> = encoding(op, wide, 5, 1, 3)
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        bad.truncate(offset + e.len() - 1);
        reject(bad);
        // Replace the VGPR selector by inline zero.
        let mut bad = code.clone();
        let p = offset + if wide { 4 } else { 0 };
        let mut word = u32::from_le_bytes(bad[p..p + 4].try_into().unwrap());
        word = (word & !511) | 128;
        bad[p..p + 4].copy_from_slice(&word.to_le_bytes());
        reject(bad);
    }
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_vector_wide() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    check(Some(&xenora_metal::NativeCompute::new().unwrap()));
}
#[test]
#[ignore = "requires native Metal validation; exhaustive exponent dispatches"]
fn native_vector_wide_sweep() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    sweep(Some(&xenora_metal::NativeCompute::new().unwrap()));
}

#[test]
fn empty_exec_skips_reserved_and_pending_pair_words() {
    let input: Vec<u32> = (0..35).map(|i| 0x12340000 + i).collect();
    for (op, wide) in forms() {
        // Pending destination high word, reserved destination, and pending source high word.
        for (dst, pending) in [(5, 6), (0, 6), (5, 2)] {
            if dst == 5 && pending == 6 && !pair_out(op) || pending == 2 && !pair_in(op) {
                continue;
            }
            for mask in [0, 0x80000005, u32::MAX] {
                let mut words = Vec::new();
                for reg in 1..=6 {
                    mov(&mut words, reg, 0);
                }
                // Leave the load outstanding across the vector operation. Memory itself
                // executes under full EXEC, and its result becomes visible after the wait.
                words.extend([0xe0302000, 0x80000000 | pending << 8]);
                words.extend([0xbefe03ff, mask]);
                words.extend(encoding(op, wide, dst, 1, 3));
                words.extend([
                    0xbefe03c1,
                    0xbf8c3f70,
                    0xe0702000,
                    0x80010000 | pending << 8,
                    0xbbfd0000,
                    0xbf810000,
                ]);
                let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
                let actual = xenora_ref::execute(&code, &input);
                let shader = compile(Gfx1030, &code);
                if mask == 0 {
                    assert_eq!(
                        actual.unwrap(),
                        input,
                        "op={op} dst={dst} pending={pending}"
                    );
                    shader.unwrap();
                } else {
                    assert!(actual.is_err(), "op={op} dst={dst} pending={pending}");
                    assert!(shader.is_err(), "op={op} dst={dst} pending={pending}");
                }
            }
        }
        // Empty EXEC does not bypass whole-stream pair-boundary decoding.
        for (dst, src) in [(255, 1), (5, 255)] {
            if dst == 255 && !pair_out(op) || src == 255 && !pair_in(op) {
                continue;
            }
            let mut words = vec![0xbefe03ff, 0];
            words.extend(encoding(op, wide, dst, src, 3));
            words.push(0xbf810000);
            let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            assert!(xenora_ref::decode(&code).is_err());
            assert!(compile(Gfx1030, &code).is_err());
        }
    }
}
