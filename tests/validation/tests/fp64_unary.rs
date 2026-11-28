// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
fn code(op: u32, wide: bool, low: u32, d: u32, high: bool, mask: u32) -> Vec<u8> {
    let mut w = vec![
        0xe0302000, 0x80000200, 0xbf8c3f70, 0x7e0202ff, low, 0x7e0602ff, 0x12345678, 0x7e0802ff,
        0x9abcdef0, 0xbefe03ff, mask,
    ];
    if wide {
        w.extend([0xd4000000 | op << 16 | d, 257 | 128 << 9 | 128 << 18]);
    } else {
        w.push(0x7e000000 | d << 17 | (op - 384) << 9 | 257);
    }
    w.extend([
        0xbefe03c1,
        0xe0702000,
        0x80010000 | (d + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}
fn expected(op: u32, lo: u32, hi: u32) -> u64 {
    let bits = u64::from(lo) | (u64::from(hi) << 32);
    let x = f64::from_bits(bits);
    if x.is_nan() {
        return bits | 0x0008000000000000;
    }
    let r = match op {
        431 => 1.0 / x,
        433 => 1.0 / x.sqrt(),
        436 => x.sqrt(),
        _ => unreachable!(),
    };
    if r.is_nan() {
        0x7ff8000000000000
    } else {
        r.to_bits()
    }
}
fn run(gpu: Option<&xenora_metal::NativeCompute>) {
    let words = [
        0, 0x80000000, 0x00000001, 0x000fffff, 0x00100000, 0x3ff00000, 0x40000000, 0x40100000,
        0x7fefffff, 0x7ff00000, 0x7ff00001, 0xfff00000, 0xbff00000,
    ];
    for op in [431, 433, 436] {
        for wide in [false, true] {
            for low in [0, 1, 0xffffffff] {
                for d in [1, 2, 3] {
                    for high in [false, true] {
                        for mask in [u32::MAX, 0x55555555, 0] {
                            let bytes = code(op, wide, low, d, high, mask);
                            let actual = xenora_ref::execute(&bytes, &words).unwrap();
                            let want: Vec<_> = words
                                .iter()
                                .enumerate()
                                .map(|(i, &hi)| {
                                    if mask & (1 << i) != 0 {
                                        (expected(op, low, hi) >> if high { 32 } else { 0 }) as u32
                                    } else {
                                        match d + u32::from(high) {
                                            1 => low,
                                            2 => hi,
                                            3 => 0x12345678,
                                            4 => 0x9abcdef0,
                                            _ => unreachable!(),
                                        }
                                    }
                                })
                                .collect();
                            assert_eq!(actual, want, "op={op}");
                            let shader = compile(Gfx1030, &bytes).unwrap();
                            if let Some(gpu) = gpu {
                                assert_eq!(
                                    gpu.run_compiled_words(&shader, &words).unwrap(),
                                    want,
                                    "op={op} low={low} d={d} high={high}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn reference_boundaries_aliases_and_masks() {
    run(None);
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_fp64_unary() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    run(Some(&gpu));
    let mut input: Vec<_> = (0..2048u32)
        .flat_map(|e| [e << 20, e << 20 | 0xfffff, 0x80000000 | e << 20])
        .collect();
    let mut seed = 0xc11ab79du32;
    for _ in 0..4096 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        input.push(seed);
    }
    for op in [431, 433, 436] {
        for wide in [false, true] {
            for low in [0, 1, 0xffffffff, 0x12345678] {
                for high in [false, true] {
                    let bytes = code(op, wide, low, 3, high, u32::MAX);
                    let shader = compile(Gfx1030, &bytes).unwrap();
                    for chunk in input.chunks(4096) {
                        let want: Vec<_> = chunk
                            .iter()
                            .map(|&hi| (expected(op, low, hi) >> if high { 32 } else { 0 }) as u32)
                            .collect();
                        assert_eq!(
                            gpu.run_compiled_words(&shader, chunk).unwrap(),
                            want,
                            "op={op} low={low} high={high}"
                        );
                    }
                }
            }
        }
    }
}
