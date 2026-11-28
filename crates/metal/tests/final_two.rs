// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(feature = "gpu-tests")]
//! Original tests from AMD's RDNA2 instruction descriptions and public measurement
//! prose/data, not external emulator code. Fixed RNE, FP32 input/output FTZ, IEEE=1.
//! https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture
//! https://github.com/boykopovar/AnyPS5/pull/501
//! https://github.com/boykopovar/AnyPS5/pull/2046
//! https://github.com/boykopovar/AnyPS5/pull/2839
//! The last report supersedes the earlier exact-product tininess rule.

use xenora_shader::{Architecture::Gfx1030, compile};
type Row = (u32, [u32; 3], u32);

// Independently selected literal rows. Neither Xenora evaluator supplies answers.
const LITERALS: &[Row] = &[
    (336, [0x40000000, 0x40400000, 0x3f800000], 0x40c00000),
    (336, [0xc0000000, 0x40400000, 0x7f800000], 0xc0c00000),
    (336, [0x3f800000, 0xff7ffffe, 0x3f800000], 0xff7ffffe),
    (336, [0xff7fffff, 0x3f800000, 0x3f800000], 0xff7fffff),
    (336, [0, 0xff7fffff, 0x3f800000], 0xff7fffff),
    (336, [0, 0xff800000, 0x3f800000], 0xff7fffff),
    (336, [0, 0x7f812345, 0x3f800000], 0xff7fffff),
    (336, [0x7f812345, 0, 0], 0xff7fffff),
    (336, [0x7f812345, 0, 0x3f800000], 0),
    (336, [0x80000000, 0x7f800000, 0x3f800000], 0),
    (336, [0x7f800000, 0x80000001, 0x3f800000], 0),
    (336, [0x807fffff, 0x7f800000, 0x3f800000], 0),
    (336, [0, 0x3f800000, 0x007fffff], 0xff7fffff),
    (336, [0x40000000, 0x40400000, 0x00800000], 0x40c00000),
    (336, [0x40000000, 0x40400000, 0x80000000], 0xff7fffff),
    (336, [0x40000000, 0x40400000, 0xff800001], 0xff7fffff),
    (336, [0x7f812345, 0x40000000, 0x3f800000], 0x7fc12345),
    (336, [0xff854321, 0x40000000, 0x3f800000], 0xffc54321),
    (336, [0xffc12345, 0x40000000, 0x3f800000], 0xffc12345),
    (336, [0x7f7fffff, 0x40000000, 0x3f800000], 0x7f800000),
    (336, [0xff7fffff, 0x40000000, 0x3f800000], 0xff800000),
    (336, [0x3f800001, 0x3fc00000, 0x3f800000], 0x3fc00002),
    (336, [0x00800001, 0x3f7ffffe, 0x3f800000], 0x00800000),
    (336, [0x80800001, 0x3f7ffffe, 0x3f800000], 0x80800000),
    (336, [0x00800f95, 0x3f7fe0d9, 0x3f800000], 0),
    (336, [0x80800f95, 0x3f7fe0d9, 0x3f800000], 0x80000000),
    (336, [0x00f80000, 0x3f042108, 0x3f800000], 0x00800000),
    (336, [0x80f80000, 0x3f042108, 0x3f800000], 0x80800000),
    (336, [0x00ffffff, 0x3f000000, 0x3f800000], 0),
    (336, [0x00800000, 0x80800000, 0x3f800000], 0x80000000),
    (350, [0x3fc00000, 0, 0xa193e75b], 0xa193e702),
    (350, [0x3fc00000, 1, 0xa193e75b], 0xa193025b),
    (350, [0x3fc00000, 2, 0xa193e75b], 0xa102e75b),
    (350, [0x3fc00000, 3, 0xa193e75b], 0x0293e75b),
    (350, [0x3fc00000, 4, 0xa193e75b], 0xa193e702),
    (350, [0x3fc00000, 0xffffffff, 0xa193e75b], 0x0293e75b),
    (350, [0x7f812345, 2, 0xa193e75b], 0xa100e75b),
    (350, [0xff800000, 3, 0xa193e75b], 0x0093e75b),
    (350, [0x7f800000, 1, 0xa193e75b], 0xa193ff5b),
    (350, [0x437f0000, 0, 0xa193e75b], 0xa193e7ff),
    (350, [0x3f000000, 0, 0xa193e75b], 0xa193e700),
    (350, [0x3f000001, 0, 0xa193e75b], 0xa193e701),
    (350, [0x40200000, 0, 0xa193e75b], 0xa193e702),
    (350, [0x437e8000, 0, 0xa193e75b], 0xa193e7fe),
    (350, [0x437e8001, 0, 0xa193e75b], 0xa193e7ff),
    // Selector and seed are raw words: FP32 FTZ must never touch them.
    (350, [0x3fc00000, 1, 0x007fffff], 0x007f02ff),
    (350, [0x3fc00000, 0x80000001, 0x7f812345], 0x7f810245),
];

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn program(op: u32, args: [u32; 3], dst: u32, mask: u32) -> Vec<u8> {
    let mut words = Vec::new();
    for (i, value) in args.into_iter().chain([0xa5b6c7d8]).enumerate() {
        words.extend([0x7e0002ff | (i as u32 + 1) << 17, value]);
    }
    words.extend([
        0xbefe03ff,
        mask,
        0xd4000000 | op << 16 | dst,
        257 | 258 << 9 | 259 << 18,
        0xbefe03c1,
        0xe0702000,
        0x80010000 | dst << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    bytes(&words)
}

// Host standard-library rounding gives an independent conversion algorithm.
fn packed_reference([bits, selector, seed]: [u32; 3]) -> u32 {
    let x = f32::from_bits(bits);
    let byte = if x.is_nan() || x <= 0.0 {
        0
    } else if x >= 255.0 {
        255
    } else {
        x.round_ties_even() as u32
    };
    let shift = (selector & 3) * 8;
    (seed & !(255 << shift)) | (byte << shift)
}

// Exact binary32 products fit in binary64's 53-bit significand. Quantize that
// exact product to 24 bits while its exponent is still unbounded, then apply FTZ.
// This is deliberately a host-f64 construction, not the production integer path.
fn lighting_reference(args: [u32; 3]) -> u32 {
    let [a, b, c] = args.map(|bits| {
        let x = f32::from_bits(bits);
        if x.is_subnormal() {
            0.0f32.copysign(x)
        } else {
            x
        }
    });
    if b == -f32::MAX || b == f32::NEG_INFINITY || b.is_nan() || c <= 0.0 || c.is_nan() {
        return 0xff7fffff;
    }
    if a == 0.0 || b == 0.0 {
        return 0;
    }
    if a.is_nan() {
        return args[0] | 0x00400000;
    }
    let product = f64::from(a) * f64::from(b);
    if product.is_infinite() {
        return (product as f32).to_bits();
    }
    let magnitude = product.abs();
    let exponent = ((magnitude.to_bits() >> 52) & 2047) as i32 - 1023;
    let unit = 2.0f64.powi(exponent - 23);
    let rounded = (magnitude / unit).round_ties_even() * unit;
    if rounded < f64::from(f32::MIN_POSITIVE) {
        return if product.is_sign_negative() {
            0x80000000
        } else {
            0
        };
    }
    ((rounded.copysign(product)) as f32).to_bits()
}

#[test]
fn independent_host_oracles_and_guest_reference_match_literal_rows() {
    for &(op, args, expected) in LITERALS {
        let host = if op == 336 {
            lighting_reference(args)
        } else {
            packed_reference(args)
        };
        assert_eq!(host, expected, "host op={op} args={args:08x?}");
        assert_eq!(
            xenora_ref::execute(&program(op, args, 4, u32::MAX), &[0; 32]).unwrap(),
            vec![expected; 32],
            "guest op={op} args={args:08x?}"
        );
    }
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn native_compute_literal_results_and_reference_agreement() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    // 47 literal shaders, each checks every lane of two guest waves.
    for &(op, args, expected) in LITERALS {
        let code = program(op, args, 4, u32::MAX);
        let shader = compile(Gfx1030, &code).unwrap();
        let wanted = vec![expected; 64];
        assert_eq!(xenora_ref::execute(&code, &[0; 64]).unwrap(), wanted);
        assert_eq!(
            gpu.run_words(&shader.msl, xenora_shader::ENTRY_POINT, &[0; 64])
                .unwrap(),
            wanted,
            "op={op} args={args:08x?}"
        );
    }
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn native_compute_aliases_preserve_inactive_lanes() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for (op, args, expected) in [
        (336, [0x00800f95, 0x3f7fe0d9, 0x3f800000], 0),
        (350, [0x3fc00000, 0xffffffff, 0xa193e75b], 0x0293e75b),
    ] {
        for dst in 1..=3 {
            for mask in [0, 0x80000001, 0x55555555] {
                let code = program(op, args, dst, mask);
                let shader = compile(Gfx1030, &code).unwrap();
                let wanted: Vec<_> = (0..64)
                    .map(|i| {
                        if (mask >> (i % 32)) & 1 != 0 {
                            expected
                        } else {
                            args[dst as usize - 1]
                        }
                    })
                    .collect();
                assert_eq!(xenora_ref::execute(&code, &[0; 64]).unwrap(), wanted);
                assert_eq!(
                    gpu.run_words(&shader.msl, xenora_shader::ENTRY_POINT, &[0; 64])
                        .unwrap(),
                    wanted,
                    "op={op} dst={dst} EXEC={mask:08x}"
                );
            }
        }
    }
}

fn runtime_rows() -> Vec<Row> {
    let mut rows = LITERALS.to_vec();
    // Every halfway from .5 through 254.5 and both adjacent binary32 values,
    // every destination byte, wrapped selectors, asymmetric old bytes.
    for integer in 0..255 {
        let halfway = (integer as f32 + 0.5).to_bits();
        for bits in [halfway - 1, halfway, halfway + 1] {
            for selector in [0, 1, 2, 3, 4, 5, 0xfffffffe, 0xffffffff] {
                let args = [bits, selector, 0xa193e75b];
                rows.push((350, args, packed_reference(args)));
            }
        }
    }
    // Every exact byte value in every position, with retained NaN/subnormal seeds.
    for byte in 0..=255 {
        for selector in 0..4 {
            let args = [
                (byte as f32).to_bits(),
                selector,
                [0x007fffff, 0x80000001, 0x7f812345, 0xffc54321][selector as usize],
            ];
            rows.push((350, args, packed_reference(args)));
        }
    }
    // Deterministic raw-word sampling spans the entire input bit domain; no
    // range-limited float generator can hide NaNs, infinities or signed denormals.
    let mut state = 0x6d2b79f5u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for _ in 0..4096 {
        let args = [next(), next(), next()];
        rows.push((350, args, packed_reference(args)));
    }
    // All signs/exponents, plus NaN payload extremes and signed zeros.
    for sign in [0, 0x80000000] {
        for exponent in 0..=255 {
            for fraction in [0, 1, 0x3fffff, 0x400000, 0x7fffff] {
                let args = [sign | exponent << 23 | fraction, exponent, next()];
                rows.push((350, args, packed_reference(args)));
            }
        }
    }
    let special = [
        0, 0x80000000, 1, 0x807fffff, 0x00800000, 0x3f800000, 0xbf800000, 0x40000000, 0xff7ffffe,
        0xff7fffff, 0x7f7fffff, 0x7f800000, 0xff800000, 0x7f800001, 0xff812345, 0x7fc12345,
        0xffc54321,
    ];
    for a in special {
        for b in special {
            for c in special {
                let args = [a, b, c];
                rows.push((336, args, lighting_reference(args)));
            }
        }
    }
    for _ in 0..2048 {
        let args = [next(), next(), 0x3f800000];
        rows.push((336, args, lighting_reference(args)));
    }
    // Probe both neighbors of the reported exact halfway and non-tie traps,
    // swapping multiplicands and independently changing both product signs.
    for (a, b) in [
        (0x00800001u32, 0x3f7ffffe),
        (0x00800f95, 0x3f7fe0d9),
        (0x00f80000, 0x3f042108),
        (0x3f800001, 0x3fc00000),
    ] {
        for left in [a - 1, a, a + 1] {
            for right in [b - 1, b, b + 1] {
                for sa in [0, 0x80000000] {
                    for sb in [0, 0x80000000] {
                        for [a, b] in [[left | sa, right | sb], [right | sb, left | sa]] {
                            let args = [a, b, 0x3f800000];
                            rows.push((336, args, lighting_reference(args)));
                        }
                    }
                }
            }
        }
    }
    rows
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn generated_helper_runtime_bits_match_independent_host_oracles() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let shader = compile(Gfx1030, &program(336, [0x3f800000; 3], 4, u32::MAX)).unwrap();
    // Follow trig_preop.rs: use the actual generated helper, not a test copy.
    let helpers = shader
        .msl
        .split_once("kernel void xenora_compute(")
        .unwrap()
        .0;
    let source = format!(
        "{helpers}\n{}",
        r#"
kernel void final_two_runtime(device const uint *input [[buffer(0)]],
    device uint *output [[buffer(1)]], uint index [[thread_position_in_grid]]) {
    uint base = (index / 4u) * 4u;
    output[index] = index % 4u == 0u
        ? xenora_fused_math(input[base], input[base+1u], input[base+2u], input[base+3u])
        : 0u;
}
"#
    );
    for rows in runtime_rows().chunks(1024) {
        let input: Vec<_> = rows
            .iter()
            .flat_map(|&(op, [a, b, c], _)| [op, a, b, c])
            .collect();
        let actual = gpu.run_words(&source, "final_two_runtime", &input).unwrap();
        assert_eq!(actual.len(), input.len());
        for ((op, args, expected), got) in rows.iter().zip(actual.as_chunks::<4>().0) {
            assert_eq!(got, &[*expected, 0, 0, 0], "op={op} args={args:08x?}");
        }
    }
}

#[test]
#[ignore = "native Metal execution requires parent-coordinated GPU run"]
fn native_graphics_runtime_uniforms_and_source_aliases() {
    use xenora_metal::*;
    use xenora_shader::{
        GraphicsExportType, GraphicsPipelineTypes, PIXEL_ENTRY_POINT, VERTEX_ENTRY_POINT,
        compile_graphics_pipeline_typed,
    };
    use xenora_texture::TextureFormat;
    let gpu = NativeCompute::new().unwrap();
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let positions = [[-1., -1., 0.5, 1.], [3., -1., 0.5, 1.], [-1., 3., 0.5, 1.]];
    for op in [336, 350] {
        for dst in [8, 9, 10, 11] {
            // Bit-preserving uniform carriers: do not quiet NaNs with float math.
            let mut words = vec![0x7e280280]; // v20 = 0
            for i in 0..3 {
                words.push(37 << 25 | (8 + i) << 17 | 20 << 9 | (24 + i));
            }
            words.extend([
                0xd4000000 | op << 16 | dst,
                264 | 265 << 9 | 266 << 18,
                0xf800180f,
                dst * 0x01010101,
                0xbf810000,
            ]);
            let mut types = GraphicsPipelineTypes::default();
            types.colors[0] = GraphicsExportType::Uint;
            let pipeline =
                compile_graphics_pipeline_typed(Gfx1030, vs, &bytes(&words), types).unwrap();
            assert_eq!(pipeline.required_uniform_mask, 7);
            for &(_, [a, b, c], expected) in LITERALS.iter().filter(|row| row.0 == op) {
                let pixels = gpu
                    .submit_typed_triangle_targets(
                        &[TriangleShader {
                            source: &pipeline.shader.msl,
                            entries: [VERTEX_ENTRY_POINT, PIXEL_ENTRY_POINT],
                        }],
                        &TypedTriangleTargetsPass {
                            draws: &[TriangleDraw {
                                vertices: &positions,
                                colors: &[[0.; 4]; 3],
                                viewport: [1, 1],
                            }],
                            states: &[TriangleState::default()],
                            extent: [1, 1],
                            colors: &[TypedColorAttachment {
                                format: TextureFormat::R32Uint,
                                clear: TypedColorClear::Uint([0x13579bdf; 4]),
                                blend_enabled: false,
                            }],
                            clear_depth: None,
                        },
                        &[vec![]],
                        None,
                        &[None],
                        &[DrawUniforms {
                            required_mask: pipeline.required_uniform_mask,
                            values: Some([a, b, c, 0, 0, 0, 0, 0]),
                        }],
                    )
                    .unwrap()
                    .wait()
                    .unwrap();
                assert_eq!(
                    pixels,
                    vec![expected.to_le_bytes().to_vec()],
                    "graphics op={op} dst={dst} args={a:08x}/{b:08x}/{c:08x}"
                );
            }
        }
    }
}
