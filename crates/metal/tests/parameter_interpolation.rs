// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::NativeCompute;
use xenora_shader::{
    Architecture::Gfx1030, InterpolationLane, ParameterBankMode, ParameterInterpolationConfig,
    ParameterLds, compile_parameter_interpolation,
};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn half(op: u32, dst: u32, coord: u32, src: u32, component: u32, high: bool) -> [u32; 2] {
    [
        0xd4000000 | (op << 16) | dst,
        (component << 6) | (u32::from(high) << 8) | ((256 + coord) << 9) | (src << 18),
    ]
}
fn gpu() -> NativeCompute {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    NativeCompute::new().unwrap()
}
fn run(
    gpu: &NativeCompute,
    w: &[u32],
    p: &ParameterLds,
    l: &[InterpolationLane],
    bank: ParameterBankMode,
    readback: [u8; 4],
) -> Vec<[u32; 4]> {
    let code = bytes(w);
    let s = compile_parameter_interpolation(
        Gfx1030,
        &code,
        ParameterInterpolationConfig {
            bank_mode: bank,
            lane_count: l.len(),
            readback,
        },
    )
    .unwrap();
    let independent = xenora_ref::parameter_interpolation::execute(
        &code,
        &[p.p0, p.p10, p.p20],
        &l.iter()
            .map(|x| [x.i_bits, x.j_bits, x.seed_bits, x.extra_bits])
            .collect::<Vec<_>>(),
        if bank == ParameterBankMode::Banks16 {
            16
        } else {
            32
        },
        readback,
    )
    .unwrap();
    let packed = s.pack_input(p, l).unwrap();
    let raw = gpu
        .run_words(s.msl(), "xenora_parameter_interpolation", &packed)
        .unwrap();
    assert_eq!(raw, independent, "full raw prefix and lane comparison");
    s.read_output(p, &raw).unwrap()
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn arithmetic_partial_values_aliases_and_retained_high_half() {
    let gpu = gpu();
    let mut cases = 0;
    let p = ParameterLds {
        p0: [0x3c003800; 4],
        p10: [0x40003c00; 4],
        p20: [0x3c004000; 4],
    };
    for n in [32, 64, 512] {
        for bank in [ParameterBankMode::Banks16, ParameterBankMode::Banks32] {
            for high in [false, true] {
                for component in 0..4 {
                    let lanes: Vec<_> = (0..n)
                        .map(|i| InterpolationLane {
                            i_bits: (((i % 15 + 1) as f32) / 16.0).to_bits(),
                            j_bits: ((((i * 7) % 15 + 1) as f32) / 16.0).to_bits(),
                            seed_bits: 0xa5000000 | ((i as u32) << 16) | 0x1234,
                            extra_bits: 0x38003e00,
                        })
                        .collect();
                    // Both arithmetic writes alias explicit SRC2; v255 captures P1 before P2.
                    let mut w = Vec::from(half(
                        if bank == ParameterBankMode::Banks16 {
                            835
                        } else {
                            834
                        },
                        3,
                        0,
                        if bank == ParameterBankMode::Banks16 {
                            259
                        } else {
                            128
                        },
                        component,
                        high,
                    ));
                    w.push(0x7ffe0303);
                    w.extend(half(858, 3, 1, 259, component, high));
                    w.push(0xbf810000);
                    let out = run(&gpu, &w, &p, &lanes, bank, [255, 3, 2, 0]);
                    for (a, l) in out.iter().zip(&lanes) {
                        let add = if bank == ParameterBankMode::Banks16 {
                            if high { 0.5 } else { 1.5 }
                        } else if high {
                            1.0
                        } else {
                            0.5
                        };
                        let partial =
                            (if high { 2.0 } else { 1.0 }) * f32::from_bits(l.i_bits) + add;
                        let full =
                            (if high { 1.0 } else { 2.0 }) * f32::from_bits(l.j_bits) + partial;
                        let b = full.to_bits();
                        let h = ((b >> 16) & 0x8000)
                            | ((((b >> 23) & 255) - 112) << 10)
                            | ((b >> 13) & 1023);
                        assert_eq!(
                            *a,
                            [
                                partial.to_bits(),
                                (partial.to_bits() & 0xffff0000) | h,
                                l.seed_bits,
                                l.i_bits
                            ]
                        );
                    }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 48);
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn raw_mov_all_slots_components_and_encodings() {
    let gpu = gpu();
    let p = ParameterLds {
        p0: [0, 1, 0x7fc00001, 0xffffffff],
        p10: [0x80000000, 0x7f800000, 0x12345678, 0xdeadbeef],
        p20: [1, 2, 3, 4],
    };
    let l: Vec<_> = (0..32)
        .map(|i| InterpolationLane {
            i_bits: i,
            j_bits: !i,
            seed_bits: i * 3,
            extra_bits: i * 7,
        })
        .collect();
    for e64 in [false, true] {
        for selector in 0..3 {
            for component in 0..4 {
                let mut w = if e64 {
                    vec![0xd60200ff, (component << 6) | (selector << 9) | (128 << 18)]
                } else {
                    vec![0xc8020000 | (255 << 18) | (component << 8) | selector]
                };
                w.push(0xbf810000);
                let actual = run(&gpu, &w, &p, &l, ParameterBankMode::Banks16, [255, 0, 2, 3]);
                let raw = [p.p10, p.p20, p.p0][selector as usize][component as usize];
                for (out, input) in actual.iter().zip(&l) {
                    assert_eq!(*out, [raw, input.i_bits, input.seed_bits, input.extra_bits]);
                }
            }
        }
    }
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn independent_p2_src2_differs_from_old_destination() {
    let gpu = gpu();
    let p = ParameterLds {
        p0: [0; 4],
        p10: [0; 4],
        p20: [0xbc003c00; 4],
    };
    for high in [false, true] {
        let lanes: Vec<_> = (0..32)
            .map(|i| InterpolationLane {
                i_bits: 0x3e800000,
                j_bits: 0x3e000000,
                seed_bits: 0xa0000000 | ((i as u32) << 16) | 0x7e00,
                extra_bits: 0x3f000000,
            })
            .collect();
        let mut w = Vec::from(half(858, 2, 1, 259, 0, high));
        w.push(0xbf810000);
        let result = run(
            &gpu,
            &w,
            &p,
            &lanes,
            ParameterBankMode::Banks32,
            [2, 3, 0, 1],
        );
        for (out, l) in result.iter().zip(&lanes) {
            assert_eq!(
                out[0],
                (l.seed_bits & 0xffff0000) | if high { 0x3600 } else { 0x3900 }
            );
        }
        let s = compile_parameter_interpolation(
            Gfx1030,
            &bytes(&w),
            ParameterInterpolationConfig {
                bank_mode: ParameterBankMode::Banks32,
                lane_count: 32,
                readback: [2, 3, 0, 1],
            },
        )
        .unwrap();
        assert_eq!(
            gpu.run_parameter_interpolation(&s, &p, &lanes).unwrap(),
            result
        );
        let mut bad = lanes;
        bad[31].extra_bits = 0;
        assert!(gpu.run_parameter_interpolation(&s, &p, &bad).is_err());
    }
}
