// SPDX-License-Identifier: GPL-3.0-or-later
//! Original literal R32Uint graphics answers; no production/reference evaluator.
//! AMD RDNA2 12.12 MAD24 and sum-of-absolute-difference arithmetic.
//! https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture
use xenora_metal::*;
use xenora_shader::{
    Architecture, GraphicsExportType, GraphicsPipelineTypes, PIXEL_ENTRY_POINT, VERTEX_ENTRY_POINT,
    compile_graphics_pipeline_typed,
};
use xenora_texture::TextureFormat;

const VS: &[u8] = include_bytes!("../../../../fixtures/rdna2/x9-constant-vs.bin");
const POS: [[f32; 4]; 3] = [[-1., -1., 0.5, 1.], [3., -1., 0.5, 1.], [-1., 3., 0.5, 1.]];
const COLORS: [[f32; 4]; 3] = [[0.; 4]; 3];

fn render(gpu: &NativeCompute, ps: &[u8], values: [u32; 8]) -> Vec<Vec<u8>> {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    let pipeline = compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, ps, types).unwrap();

    gpu.submit_typed_triangle_targets(
        &[TriangleShader {
            source: &pipeline.shader.msl,
            entries: [VERTEX_ENTRY_POINT, PIXEL_ENTRY_POINT],
        }],
        &TypedTriangleTargetsPass {
            draws: &[TriangleDraw {
                vertices: &POS,
                colors: &COLORS,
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
            values: Some(values),
        }],
    )
    .unwrap()
    .wait()
    .unwrap()
}

// Fixed mathematical words: wrapped then saturated, independent of runtime evaluators.
const OPS: [u32; 6] = [322, 323, 346, 347, 348, 349];
type ArithmeticCase = (u32, u32, u32, [u32; 6], [u32; 6]);
const CASES: &[ArithmeticCase] = &[
    (
        0x00000000,
        0x00000000,
        0x00000000,
        [
            0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
        ],
        [
            0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
        ],
    ),
    (
        0xffffffff,
        0x00000000,
        0xffffffff,
        [
            0xffffffff, 0xffffffff, 0x000003fb, 0x03fbffff, 0x0001fffd, 0xfffffffe,
        ],
        [
            0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff,
        ],
    ),
    (
        0x00112233,
        0x33221100,
        0x00000007,
        [
            0xae0b6307, 0xae0b6307, 0x0000008f, 0x00880007, 0x0000444b, 0x3310eed4,
        ],
        [
            0x7fffffff, 0xffffffff, 0x0000008f, 0x00880007, 0x0000444b, 0x3310eed4,
        ],
    ),
    (
        0x00ffffff,
        0x00000002,
        0x00000003,
        [
            0x00000001, 0x02000001, 0x000002fe, 0x02fb0003, 0x000100ff, 0x01000000,
        ],
        [
            0x00000001, 0x02000001, 0x000002fe, 0x02fb0003, 0x000100ff, 0x01000000,
        ],
    ),
    (
        0x00800000,
        0x00000002,
        0x00000000,
        [
            0xff000000, 0x01000000, 0x00000082, 0x00820000, 0x00000082, 0x007ffffe,
        ],
        [
            0xff000000, 0x01000000, 0x00000082, 0x00820000, 0x00000082, 0x007ffffe,
        ],
    ),
    (
        0x007fffff,
        0x007fffff,
        0xffffffff,
        [
            0xff000000, 0xff000000, 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff,
        ],
        [
            0x7fffffff, 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff,
        ],
    ),
    (
        0x00008000,
        0x00010000,
        0xffffffff,
        [
            0x7fffffff, 0x7fffffff, 0x00000080, 0x0080ffff, 0x00008000, 0x00007fff,
        ],
        [
            0x7fffffff, 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff, 0xffffffff,
        ],
    ),
    (
        0x00ff7fff,
        0x00010000,
        0x00010000,
        [
            0x80000000, 0x80000000, 0x0001027c, 0x027d0000, 0x000180fd, 0x00ff7fff,
        ],
        [
            0x80000000, 0xffffffff, 0x0001027c, 0x027d0000, 0x000180fd, 0x00ff7fff,
        ],
    ),
    (
        0x00800000,
        0x00800000,
        0x80000000,
        [
            0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
        ],
        [
            0x7fffffff, 0xffffffff, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
        ],
    ),
    (
        0xabffffff,
        0xcd000002,
        0x00000003,
        [
            0x00000001, 0x02000001, 0x00000320, 0x031d0003, 0x00012101, 0x21000006,
        ],
        [
            0x00000001, 0x02000001, 0x00000320, 0x031d0003, 0x00012101, 0x21000006,
        ],
    ),
    (
        0x12345678,
        0x12345678,
        0x7fa12345,
        [
            0xbd95fb85, 0xbd95fb85, 0x7fa12345, 0x7fa12345, 0x7fa12345, 0x7fa12345,
        ],
        [
            0x7fffffff, 0xffffffff, 0x7fa12345, 0x7fa12345, 0x7fa12345, 0x7fa12345,
        ],
    ),
    (
        0x80000000,
        0x00000000,
        0x00000000,
        [
            0x00000000, 0x00000000, 0x00000080, 0x00800000, 0x00008000, 0x80000000,
        ],
        [
            0x00000000, 0x00000000, 0x00000080, 0x00800000, 0x00008000, 0x80000000,
        ],
    ),
    (
        0x00010000,
        0x0000ffff,
        0x01020304,
        [
            0x01010304, 0x01010304, 0x01020503, 0x03010304, 0x01030304, 0x01020305,
        ],
        [
            0x7fffffff, 0xffffffff, 0x01020503, 0x03010304, 0x01030304, 0x01020305,
        ],
    ),
    (
        0x01000000,
        0x00000000,
        0xff000000,
        [
            0xff000000, 0xff000000, 0xff000001, 0xff010000, 0xff000100, 0x00000000,
        ],
        [
            0xff000000, 0xff000000, 0xff000001, 0xff010000, 0xff000100, 0xffffffff,
        ],
    ),
    (
        0x00000000,
        0xffffffff,
        0x00000001,
        [
            0x00000001, 0x00000001, 0x000003fd, 0x03fc0001, 0x0001ffff, 0x00000000,
        ],
        [
            0x00000001, 0x00000001, 0x000003fd, 0x03fc0001, 0x0001ffff, 0xffffffff,
        ],
    ),
    (
        0x7fa12345,
        0x805edcbb,
        0x13579bdf,
        [
            0x3bb1ab46, 0xf6b1ab46, 0x13579d52, 0x14ca9bdf, 0x13585612, 0x14155555,
        ],
        [
            0x80000000, 0xffffffff, 0x13579d52, 0x14ca9bdf, 0x13585612, 0x14155555,
        ],
    ),
];
fn pixel(op: u32, dst: u32, source: [u32; 3], literal: Option<u32>, clamp: bool) -> Vec<u8> {
    let mut code = vec![
        0x7e180280,
        0x4a101818,
        0x4a121819,
        0x4a14181a,
        0xd4000000 | op << 16 | dst | if clamp { 0x8000 } else { 0 },
        source[0] | source[1] << 9 | source[2] << 18,
    ];
    if let Some(word) = literal {
        code.push(word);
    }
    code.extend([0xf800180f, dst * 0x01010101, 0xbf810000]);
    code.into_iter().flat_map(u32::to_le_bytes).collect()
}
#[test]
fn mad_sad_wrap_saturation_and_signed_cancellation_are_exact() {
    let gpu = NativeCompute::new().unwrap();
    for &(a, b, c, wrapped, saturated) in CASES {
        for (i, op) in OPS.into_iter().enumerate() {
            for (clamp, expected) in [(false, wrapped[i]), (true, saturated[i])] {
                assert_eq!(
                    render(
                        &gpu,
                        &pixel(op, 11, [264, 265, 266], None, clamp),
                        [a, b, c, 0, 0, 0, 0, 0]
                    ),
                    vec![expected.to_le_bytes().to_vec()],
                    "op={op} clamp={clamp} a={a:x} b={b:x} c={c:x}"
                );
            }
        }
    }
}
#[test]
fn mad_sad_every_source_alias_scalar_literal_and_shared_literal() {
    let gpu = NativeCompute::new().unwrap();
    let (a, b, c, wrapped, saturated) = CASES[15];
    let inputs = [a, b, c];
    for (i, op) in OPS.into_iter().enumerate() {
        for (clamp, expected) in [(false, wrapped[i]), (true, saturated[i])] {
            for position in 0..3 {
                for selector in [264 + position as u32, 24 + position as u32, 255] {
                    let mut source = [264, 265, 266];
                    source[position] = selector;
                    assert_eq!(
                        render(
                            &gpu,
                            &pixel(
                                op,
                                8 + position as u32,
                                source,
                                (selector == 255).then_some(inputs[position]),
                                clamp
                            ),
                            [a, b, c, 0, 0, 0, 0, 0]
                        ),
                        vec![expected.to_le_bytes().to_vec()],
                        "op={op} clamp={clamp} position={position} selector={selector}"
                    );
                }
            }
        }
        // All three literal selectors share one word. Equal inputs make SAD zero.
        for clamp in [false, true] {
            let expected = if i < 2 { 2u32 } else { 1u32 };
            assert_eq!(
                render(
                    &gpu,
                    &pixel(op, 11, [255, 255, 255], Some(1), clamp),
                    [0; 8]
                ),
                vec![expected.to_le_bytes().to_vec()]
            );
        }
    }
}

// Independently transcribed from AMD RDNA2 section12.12 opcode entries
// 837 (XAD), 333 (LERP), and 369 (MSAD). Each answer is a fixed raw word;
// neither the compiler nor a reference interpreter computes expected pixels.
// XAD wraps after XOR+add. LERP uses only S2 bits 0/8/16/24. MSAD masks
// zero bytes in S1 (not S0), then adds the remaining unsigned byte distances.
const XAD_LERP_MSAD_CASES: &[(u32, [u32; 3], u32)] = &[
    (837, [0, 0, 0], 0),
    (837, [0xffffffff, 0, 1], 0),
    (837, [0x80000000, 0, 0x80000000], 0),
    (837, [0xaaaaaaaa, 0x55555555, 2], 1),
    (837, [0x12345678, 0x12345678, 0x89abcdef], 0x89abcdef),
    (837, [0xff00ff00, 0x00ff00ff, 0xfffffffe], 0xfffffffd),
    // Four odd sums: truncation, then independently selected round-up bytes.
    (333, [0, 0x01010101, 0], 0),
    (333, [0, 0x01010101, 0x01000100], 0x01000100),
    // A 9-bit intermediate must not overflow before division by two.
    (333, [0xffffffff, 0xffffffff, 0xffffffff], 0xffffffff),
    (333, [0x00ff00ff, 0x01000100, 0], 0x007f007f),
    (333, [0x00ff00ff, 0x01000100, 0x01010101], 0x01800180),
    // Dirty upper seven bits of every rounding byte have no effect.
    (333, [0x01030507, 0x02040608, 0xfefefefe], 0x01030507),
    (333, [0x01030507, 0x02040608, 0xffffffff], 0x02040608),
    (333, [0xff00fe01, 0x0001fffe, 0x01010001], 0x8001fe80),
    (369, [0xffffffff, 0, 0x12345678], 0x12345678),
    (369, [0, 0xffffffff, 0], 0x000003fc),
    // Included distances 255+1 carry through the accumulator and wrap to zero.
    (369, [0, 0x00ff0001, 0xffffff00], 0),
    (369, [0xff00ff00, 0x000100ff, 5], 0x00000105),
    (369, [0x01020304, 0x01000300, 7], 7),
    (369, [0, 0x80017fff, 0], 0x000001ff),
    (369, [0xffffffff, 0x01010101, 0xffffffff], 0x000003f7),
    (369, [0x000000ff, 0, 0], 0),
];

#[test]
fn xad_lerp_msad_literal_wrap_byte_rounding_and_reference_mask_pixels() {
    let gpu = NativeCompute::new().unwrap();
    assert_eq!(XAD_LERP_MSAD_CASES.len(), 22);
    for &(op, [a, b, c], expected) in XAD_LERP_MSAD_CASES {
        assert_eq!(
            render(
                &gpu,
                &pixel(op, 11, [264, 265, 266], None, false),
                [a, b, c, 0, 0, 0, 0, 0],
            ),
            vec![expected.to_le_bytes().to_vec()],
            "op={op} a={a:08x} b={b:08x} c={c:08x}",
        );
    }
}

#[test]
fn xad_lerp_msad_source_snapshots_scalar_literal_and_shared_literal_pixels() {
    let gpu = NativeCompute::new().unwrap();
    // Distinct source values make destination aliasing observable in every slot.
    for (op, inputs, expected) in [
        (837, [0xff00ff00, 0x00ff00ff, 0xfffffffe], 0xfffffffdu32),
        (333, [0xff00fe01, 0x0001fffe, 0x01010001], 0x8001fe80),
        (369, [0xff00ff00, 0x000100ff, 5], 0x00000105),
    ] {
        for position in 0..3 {
            for selector in [264 + position as u32, 24 + position as u32, 255] {
                let mut source = [264, 265, 266];
                source[position] = selector;
                assert_eq!(
                    render(
                        &gpu,
                        &pixel(
                            op,
                            8 + position as u32,
                            source,
                            (selector == 255).then_some(inputs[position]),
                            false,
                        ),
                        [inputs[0], inputs[1], inputs[2], 0, 0, 0, 0, 0],
                    ),
                    vec![expected.to_le_bytes().to_vec()],
                    "op={op} alias position={position} selector={selector}",
                );
            }
        }
        // With all operands equal to one: XAD=0+1; LERP low byte=(1+1+1)/2;
        // MSAD has zero distance and retains the accumulator. One shared word.
        assert_eq!(
            render(&gpu, &pixel(op, 11, [255; 3], Some(1), false), [0; 8]),
            vec![1u32.to_le_bytes().to_vec()],
            "op={op} shared literal",
        );
    }
}

// AMD RDNA2 section12.12 p185: op883 uses unsigned low16 multiplicands;
// op885 sign-extends each low16 multiplicand. Both add the full32 accumulator.
// Literal answers below retain the low32 result, with no input/output modifiers.
// Columns are inputs, unsigned result, signed result. Upper multiplicand bits
// deliberately differ from bit15; they cannot participate in either product.
const MAD16_GRAPHICS_CASES: &[([u32; 3], u32, u32)] = &[
    ([0xffff0000, 0xabcdffff, 0x89abcdef], 0x89abcdef, 0x89abcdef),
    ([0x0000ffff, 0x0000ffff, 0], 0xfffe0001, 1),
    ([0x00008000, 0x0000ffff, 0], 0x7fff8000, 0x00008000),
    ([0x00007fff, 2, 0xffff0002], 0, 0),
    ([0x00008000, 2, 0x7fffffff], 0x8000ffff, 0x7ffeffff),
    ([0x00008000, 0x00008000, 0xc0000000], 0, 0),
    ([0x0000ffff, 2, 1], 0x0001ffff, 0xffffffff),
    ([0xabcdffff, 0x12340002, 0xffffffff], 0x0001fffd, 0xfffffffd),
    ([0x00007fff, 0x00007fff, 0], 0x3fff0001, 0x3fff0001),
    ([0x0000ffff, 0x0000ffff, 0x0001ffff], 0, 0x00020000),
    ([0x00008000, 1, 0], 0x00008000, 0xffff8000),
    ([0xffff0000, 0xffff0001, 0x80000000], 0x80000000, 0x80000000),
];

#[test]
fn mad16_low_half_signed_boundaries_dirty_upper_bits_and_wrap_pixels() {
    let gpu = NativeCompute::new().unwrap();
    assert_eq!(MAD16_GRAPHICS_CASES.len(), 12);
    for &(inputs, unsigned, signed) in MAD16_GRAPHICS_CASES {
        for (op, expected) in [(883, unsigned), (885, signed)] {
            assert_eq!(
                render(
                    &gpu,
                    &pixel(op, 11, [264, 265, 266], None, false),
                    [inputs[0], inputs[1], inputs[2], 0, 0, 0, 0, 0],
                ),
                vec![expected.to_le_bytes().to_vec()],
                "op={op} inputs={inputs:08x?}",
            );
        }
    }
}

#[test]
fn mad16_source_aliases_scalar_legal_literals_and_shared_literal_pixels() {
    let gpu = NativeCompute::new().unwrap();
    // (-1)*(-32768)-1 = 32767; unsigned 65535*32768-1 = 0x7fff7fff.
    // Both multiplicand literals fit16; the SRC2 literal retains all32 bits.
    let inputs = [0x0000ffff, 0x00008000, 0xffffffff];
    for (op, expected) in [(883, 0x7fff7fffu32), (885, 0x00007fff)] {
        for position in 0..3 {
            for selector in [264 + position as u32, 24 + position as u32, 255] {
                let mut source = [264, 265, 266];
                source[position] = selector;
                assert_eq!(
                    render(
                        &gpu,
                        &pixel(
                            op,
                            8 + position as u32,
                            source,
                            (selector == 255).then_some(inputs[position]),
                            false,
                        ),
                        [inputs[0], inputs[1], inputs[2], 0, 0, 0, 0, 0],
                    ),
                    vec![expected.to_le_bytes().to_vec()],
                    "op={op} alias position={position} selector={selector}",
                );
            }
        }
        for (literal, unsigned, signed) in [
            (1, 2u32, 2u32),
            (0x8000, 0x40008000, 0x40008000),
            (0xffff, 0xffff0000, 0x00010000),
        ] {
            let answer = if op == 883 { unsigned } else { signed };
            assert_eq!(
                render(&gpu, &pixel(op, 11, [255; 3], Some(literal), false), [0; 8],),
                vec![answer.to_le_bytes().to_vec()],
                "op={op} shared literal={literal:08x}",
            );
        }
    }
}

// Table 20 and p185: columns are unsigned/signed HALF times one,
// FP32 raw addend plus one, and unsigned/signed HALF squared plus FP32.
// These fixed answers do not call either evaluator or a production table.
const FLOAT_ANSWERS: &[(u32, u32, u32, u32, u32)] = &[
    (0x00003800, 0x00003800, 0x3f000001, 0x4b400000, 0x4b400000),
    (0x0000b800, 0xffffb800, 0xbf000001, 0x43400000, 0xd3400000),
    (0x00003c00, 0x00003c00, 0x3f800001, 0x4d900000, 0x4d900000),
    (0x0000bc00, 0xffffbc00, 0xbf800001, 0x49900000, 0xd1900000),
    (0x00004000, 0x00004000, 0x40000001, 0x50000000, 0x50000000),
    (0x0000c000, 0xffffc000, 0xc0000001, 0x50000000, 0xd0000000),
    (0x00004400, 0x00004400, 0x40800001, 0x52900000, 0x52900000),
    (0x0000c400, 0xffffc400, 0xc0800001, 0x56900000, 0xce900000),
    (0x00003118, 0x00003118, 0x3e22f984, 0x478d2bc3, 0x478d2bc3),
];
#[test]
fn mad16_named_float_sources_use_half_and_full_width_pixels() {
    let gpu = NativeCompute::new().unwrap();
    let mut count = 0;
    for (index, &(u, s, add, mixed_u, mixed_s)) in FLOAT_ANSWERS.iter().enumerate() {
        let selector = 240 + index as u32;
        for op in [883, 885] {
            for position in 0..4 {
                let mut src = [129, 129, 128];
                let expected = if position == 3 {
                    src = [selector; 3];
                    if op == 883 { mixed_u } else { mixed_s }
                } else {
                    src[position] = selector;
                    if position == 2 {
                        add
                    } else if op == 883 {
                        u
                    } else {
                        s
                    }
                };
                assert_eq!(
                    render(&gpu, &pixel(op, 11, src, None, false), [0; 8]),
                    vec![expected.to_le_bytes().to_vec()],
                    "op={op} selector={selector} position={position}",
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 72);
}

#[test]
fn sub_nc_i32_boundaries_sources_and_aliases() {
    let gpu = NativeCompute::new().unwrap();
    for clamp in [false, true] {
        for (a, b, wrapped, saturated) in [
            (0u32, 1u32, 0xffffffffu32, 0xffffffffu32),
            (0x80000000, 1, 0x7fffffff, 0x80000000),
            (0x7fffffff, 0xffffffff, 0x80000000, 0x7fffffff),
            (0xffffffff, 0x80000000, 0x7fffffff, 0x7fffffff),
            (0x80000000, 0x7fffffff, 1, 0x80000000),
            (0x7fa12345, 0x12345678, 0x6d6ccccd, 0x6d6ccccd),
            (0xffffffff, 0xffffffff, 0, 0),
        ] {
            let want = if clamp { saturated } else { wrapped };
            for dst in [8, 9, 11] {
                for (src, lit) in [
                    ([264, 265, 128], None),
                    ([24, 265, 128], None),
                    ([264, 25, 128], None),
                    ([255, 265, 128], Some(a)),
                    ([264, 255, 128], Some(b)),
                ] {
                    assert_eq!(
                        render(
                            &gpu,
                            &pixel(886, dst, src, lit, clamp),
                            [a, b, 0, 0, 0, 0, 0, 0]
                        ),
                        vec![want.to_le_bytes().to_vec()]
                    );
                }
            }
        }
        for (src, lit, want) in [
            ([255, 255, 128], Some(0x80000000), 0u32),
            ([240, 129, 128], None, 0x3effffff),
            ([129, 240, 128], None, 0xc1000001),
            ([193, 129, 128], None, 0xfffffffe),
        ] {
            assert_eq!(
                render(&gpu, &pixel(886, 11, src, lit, clamp), [0; 8]),
                vec![want.to_le_bytes().to_vec()]
            );
        }
    }
}

#[test]
fn add_nc_i32_boundaries_sources_and_aliases() {
    let gpu = NativeCompute::new().unwrap();
    for clamp in [false, true] {
        for (a, b, wrapped, saturated) in [
            (0u32, 1u32, 1u32, 1u32),
            (0x7fffffff, 1, 0x80000000, 0x7fffffff),
            (0x80000000, 0xffffffff, 0x7fffffff, 0x80000000),
            (0x80000000, 0x80000000, 0, 0x80000000),
            (0x7fffffff, 0x80000000, 0xffffffff, 0xffffffff),
            (0xffffffff, 0xffffffff, 0xfffffffe, 0xfffffffe),
            (0x7fffffff, 0x7fffffff, 0xfffffffe, 0x7fffffff),
        ] {
            let want = if clamp { saturated } else { wrapped };
            for dst in [8, 9, 11] {
                for (src, lit) in [
                    ([264, 265, 128], None),
                    ([24, 265, 128], None),
                    ([264, 25, 128], None),
                    ([255, 265, 128], Some(a)),
                    ([264, 255, 128], Some(b)),
                ] {
                    assert_eq!(
                        render(
                            &gpu,
                            &pixel(895, dst, src, lit, clamp),
                            [a, b, 0, 0, 0, 0, 0, 0]
                        ),
                        vec![want.to_le_bytes().to_vec()]
                    );
                }
            }
        }
        for (src, lit, want) in [
            (
                [255, 255, 128],
                Some(0x80000000),
                if clamp { 0x80000000u32 } else { 0u32 },
            ),
            ([240, 129, 128], None, 0x3f000001),
            ([129, 240, 128], None, 0x3f000001),
            ([193, 129, 128], None, 0),
        ] {
            assert_eq!(
                render(&gpu, &pixel(895, 11, src, lit, clamp), [0; 8]),
                vec![want.to_le_bytes().to_vec()]
            );
        }
    }
}

#[test]
fn perm_b32_selectors_sources_and_aliases() {
    let gpu = NativeCompute::new().unwrap();
    // AMD RDNA2 p181, fixed words for byte ordering, sign expansion and constants.
    for (control, want) in [
        (0x03020100u32, 0x807f81ffu32),
        (0x07060504, 0x00fe7e01),
        (0x00010407, 0xff810100),
        (0x0b0a0908, 0x0000ffff),
        (0xff800d0c, 0xffffff00),
    ] {
        for dst in [8, 9, 10, 11] {
            for (sources, literal) in [
                ([264, 265, 266], None),
                ([24, 265, 266], None),
                ([264, 25, 266], None),
                ([264, 265, 26], None),
                ([255, 265, 266], Some(0x00fe7e01)),
                ([264, 255, 266], Some(0x807f81ff)),
                ([264, 265, 255], Some(control)),
            ] {
                assert_eq!(
                    render(
                        &gpu,
                        &pixel(836, dst, sources, literal, false),
                        [0x00fe7e01, 0x807f81ff, control, 0, 0, 0, 0, 0]
                    ),
                    vec![want.to_le_bytes().to_vec()]
                );
            }
        }
    }
}

#[test]
fn perm_b32_each_sign_selector_is_independent() {
    let gpu = NativeCompute::new().unwrap();
    for (a, b, want) in [
        (0u32, 0x00008000u32, 0x000000ffu32),
        (0, 0x80000000, 0x0000ff00),
        (0x00008000, 0, 0x00ff0000),
        (0x80000000, 0, 0xff000000),
    ] {
        assert_eq!(
            render(
                &gpu,
                &pixel(836, 11, [264, 265, 266], None, false),
                [a, b, 0x0b0a0908, 0, 0, 0, 0, 0]
            ),
            vec![want.to_le_bytes().to_vec()]
        );
    }
}

// Fixed source-width expectations; unselected operands are 2,3,5.
const MAD16_WIDE_GRAPHICS_ANSWERS: &[(u32, [u32; 7], [u32; 7])] = &[
    (
        0xffff8000,
        [
            0x00018005, 0x00010005, 0x40000005, 0xffff8006, 0x00010000, 0x00008000, 0x3fff8000,
        ],
        [
            0xfffe8005, 0xffff0005, 0x40000005, 0xffff8006, 0xfffe0000, 0xfffe8000, 0x3fff8000,
        ],
    ),
    (
        0xffffffff,
        [
            0x00030002, 0x00020003, 0xfffe0006, 0x00000005, 0x0002fffc, 0x0001fffd, 0xfffe0000,
        ],
        [
            0x00000002, 0x00000003, 0x00000006, 0x00000005, 0xfffffffc, 0xfffffffd, 0x00000000,
        ],
    ),
    (
        0x12345678,
        [
            0x0001036d, 0x0000acf5, 0x1d34d845, 0x1234567e, 0x123559e0, 0x12350368, 0x2f692eb8,
        ],
        [
            0x0001036d, 0x0000acf5, 0x1d34d845, 0x1234567e, 0x123559e0, 0x12350368, 0x2f692eb8,
        ],
    ),
    (
        0x80000000,
        [
            0x00000005, 0x00000005, 0x00000005, 0x80000006, 0x80000000, 0x80000000, 0x80000000,
        ],
        [
            0x00000005, 0x00000005, 0x00000005, 0x80000006, 0x80000000, 0x80000000, 0x80000000,
        ],
    ),
    (
        0x00010000,
        [
            0x00000005, 0x00000005, 0x00000005, 0x00010006, 0x00010000, 0x00010000, 0x00010000,
        ],
        [
            0x00000005, 0x00000005, 0x00000005, 0x00010006, 0x00010000, 0x00010000, 0x00010000,
        ],
    ),
];

#[test]
fn mad16_full_word_shared_literals_and_aliases() {
    let gpu = NativeCompute::new().unwrap();
    let mut count = 0;
    for &(literal, unsigned, signed) in MAD16_WIDE_GRAPHICS_ANSWERS {
        for (op, answers) in [(883, unsigned), (885, signed)] {
            for mask in 1..8 {
                let mut sources = [264, 265, 266];
                for (i, source) in sources.iter_mut().enumerate() {
                    if mask & (1 << i) != 0 {
                        *source = 255;
                    }
                }
                for dst in [8, 9, 10, 11] {
                    assert_eq!(
                        render(
                            &gpu,
                            &pixel(op, dst, sources, Some(literal), false),
                            [2, 3, 5, 0, 0, 0, 0, 0]
                        ),
                        vec![answers[mask - 1].to_le_bytes().to_vec()]
                    );
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 280);
}

fn e32_move_pixel(dst: u32, source: u32, literal: Option<u32>) -> Vec<u8> {
    let e64 = pixel(385, dst, [source, 128, 128], literal, false);
    let mut result = e64[..16].to_vec();
    result.extend_from_slice(&(0x7e000200u32 | dst << 17 | source).to_le_bytes());
    if let Some(bits) = literal {
        result.extend_from_slice(&bits.to_le_bytes());
    }
    result.extend_from_slice(&e64[24 + usize::from(literal.is_some()) * 4..]);
    result
}
#[test]
fn move_e64_keeps_supported_graphics_word_patterns() {
    let gpu = NativeCompute::new().unwrap();
    let mut count = 0;
    for bits in [
        0u32, 1, 0x80000000, 0xffffffff, 0x7f800000, 0xff800000, 0x7fa12345, 0x007fffff,
    ] {
        for dst in [8, 11, 255] {
            for source in [264, 255] {
                // The existing immediate move contract requires finite FP32 bits.
                if source == 255 && bits & 0x7f800000 == 0x7f800000 {
                    continue;
                }
                assert_eq!(
                    render(
                        &gpu,
                        &pixel(
                            385,
                            dst,
                            [source, 128, 128],
                            (source == 255).then_some(bits),
                            false
                        ),
                        [bits, 0, 0, 0, 0, 0, 0, 0]
                    ),
                    vec![bits.to_le_bytes().to_vec()]
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 36);
}
#[test]
fn move_e64_retains_existing_graphics_rejections() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for (source, literal) in [
        (24, None),
        (255, Some(0x7f800000)),
        (255, Some(0xff800000)),
        (255, Some(0x7fa12345)),
        (255, Some(0xffffffff)),
    ] {
        let e64 = pixel(385, 11, [source, 128, 128], literal, false);
        let e32 = e32_move_pixel(11, source, literal);
        let a =
            compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &e64, types).unwrap_err();
        let b =
            compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &e32, types).unwrap_err();
        assert_eq!(a.to_string(), b.to_string());
    }
}

#[test]
fn alignbyte_windows_sources_and_aliases() {
    let gpu = NativeCompute::new().unwrap();
    let answers = [
        0x807f81ffu32,
        0x01807f81,
        0x7e01807f,
        0xfe7e0180,
        0xabfe7e01,
        0x00abfe7e,
        0x0000abfe,
        0x000000ab,
    ];
    let mut count = 0;
    for control in (0..32u32).chain([32, 33, 0xffffffe4, u32::MAX]) {
        let want = answers.get((control & 31) as usize).copied().unwrap_or(0);
        for dst in [8, 9, 10, 255] {
            // Each position independently uses a VGPR, scalar uniform, or literal.
            for position in 0..3 {
                for mode in 0..3 {
                    let mut sources = [264, 265, 266];
                    let values = [0xabfe7e01, 0x807f81ff, control, 0, 0, 0, 0, 0];
                    let literal = match mode {
                        1 => {
                            sources[position] = 24 + position as u32;
                            None
                        }
                        2 => {
                            sources[position] = 255;
                            Some(values[position])
                        }
                        _ => None,
                    };
                    assert_eq!(
                        render(&gpu, &pixel(335, dst, sources, literal, false), values),
                        vec![want.to_le_bytes().to_vec()]
                    );
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 1296);
}

const PACKED_ROWS: &[(u32, u32, [u32; 12])] = &[
    (
        0x0001ffff,
        0xffff0001,
        [
            0xffffffff, 0x00000000, 0x0002fffe, 0xfffe8000, 0x7fff0000, 0xffff0000, 0x00010001,
            0xffffffff, 0x00000000, 0x0002fffe, 0xffffffff, 0x00010001,
        ],
    ),
    (
        0x80007fff,
        0x7fff8000,
        [
            0x80008000, 0xffffffff, 0x0001ffff, 0x7fff0000, 0x7fff0001, 0x7fffffff, 0x7fff7fff,
            0x80008000, 0xffffffff, 0x0001ffff, 0x80008000, 0x7fff7fff,
        ],
    ),
    (
        0xffff8000,
        0x0002ffff,
        [
            0xfffe8000, 0x00017fff, 0xfffd8001, 0x0000ffff, 0x0000ffff, 0x0000ffff, 0x0002ffff,
            0xffff8000, 0x00017fff, 0xfffd8001, 0xffffffff, 0x00028000,
        ],
    ),
    (
        0x000f0010,
        0x80018001,
        [
            0x800f0010, 0x80108011, 0x800e800f, 0x80008001, 0x00018001, 0xffff8001, 0x000f0010,
            0x80018001, 0x80108011, 0x800e800f, 0x80018001, 0x000f0010,
        ],
    ),
    (
        0x001f0001,
        0xffff0001,
        [
            0xffe10001, 0x001e0002, 0x00200000, 0x80000002, 0x00010000, 0xffff0000, 0x001f0001,
            0xffff0001, 0x001e0002, 0x00200000, 0xffff0001, 0x001f0001,
        ],
    ),
    (
        0x00000000,
        0xffffffff,
        [
            0x00000000, 0xffffffff, 0x00010001, 0xffffffff, 0xffffffff, 0xffffffff, 0x00000000,
            0xffffffff, 0xffffffff, 0x00010001, 0xffffffff, 0x00000000,
        ],
    ),
    (
        0xffffffff,
        0xffffffff,
        [
            0x00010001, 0xfffefffe, 0x00000000, 0x80008000, 0x00010001, 0xffffffff, 0xffffffff,
            0xffffffff, 0xfffefffe, 0x00000000, 0xffffffff, 0xffffffff,
        ],
    ),
    (
        0x1234abcd,
        0xfedc5678,
        [
            0x3cb06618, 0x11100245, 0x13585555, 0xedc00000, 0x0fed0002, 0xffed0002, 0x12345678,
            0xfedcabcd, 0x11100245, 0x13585555, 0xfedcabcd, 0x12345678,
        ],
    ),
];
#[test]
fn packed_binary_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for &(a, b, wants) in PACKED_ROWS {
        for (i, op) in [1u32, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13]
            .into_iter()
            .enumerate()
        {
            for dst in [8, 9, 255] {
                let mut ps = pixel(0, dst, [264, 265, 128], None, false);
                ps[16..20].copy_from_slice(&(0xcc004000 | op << 16 | dst).to_le_bytes());
                ps[20..24].copy_from_slice(&(0x1a000000u32 | 264 | 265 << 9).to_le_bytes());
                assert_eq!(
                    render(&gpu, &ps, [a, b, 0, 0, 0, 0, 0, 0]),
                    vec![wants[i].to_le_bytes().to_vec()]
                );
            }
        }
    }
}

const PACKED_MAD_ROWS: &[(u32, u32, u32, u32)] = &[
    (0x0001ffff, 0xffff0001, 0x00010001, 0x00000000),
    (0x80007fff, 0x7fff8000, 0xffff8000, 0x7fff0000),
    (0xffffffff, 0xffffffff, 0xffffffff, 0x00000000),
    (0x80008000, 0x80008000, 0x7fff7fff, 0x7fff7fff),
    (0x00020003, 0x00040005, 0x00060007, 0x000e0016),
    (0x00000000, 0xffffffff, 0x12345678, 0x12345678),
    (0x1234abcd, 0xfedc5678, 0x13579bdf, 0x500701f7),
    (0xffff0001, 0x0001ffff, 0x00010001, 0x00000000),
];

#[test]
fn packed_mad_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for &(a, b, c, want) in PACKED_MAD_ROWS {
        for op in [0u32, 9] {
            for dst in [8, 9, 10, 255] {
                let mut ps = pixel(0, dst, [264, 265, 266], None, false);
                ps[16..20].copy_from_slice(&(0xcc004000 | op << 16 | dst).to_le_bytes());
                ps[20..24]
                    .copy_from_slice(&(0x18000000u32 | 264 | 265 << 9 | 266 << 18).to_le_bytes());
                assert_eq!(
                    render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]),
                    vec![want.to_le_bytes().to_vec()]
                );
            }
        }
    }
}

const DOT_ROWS: &[(u32, u32, u32, [u32; 6])] = &[
    (
        0x00000001,
        0x00000001,
        0x00000000,
        [
            0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001, 0x00000001,
        ],
    ),
    (
        0xffffffff,
        0xffffffff,
        0xffffffff,
        [
            0x00000001, 0xfffc0001, 0x00000003, 0x0003f803, 0x00000007, 0x00000707,
        ],
    ),
    (
        0x80008000,
        0x80008000,
        0x00000000,
        [
            0x80000000, 0x80000000, 0x00008000, 0x00008000, 0x00000080, 0x00000080,
        ],
    ),
    (
        0x80007fff,
        0x7fff8000,
        0x80000000,
        [
            0x00010000, 0xffff0000, 0x7fff8100, 0x80007f00, 0x7fffff90, 0x80000070,
        ],
    ),
    (
        0x80808080,
        0x7f7f7f7f,
        0x7fffffff,
        [
            0x01007eff, 0xfffe7eff, 0x7fff01ff, 0x8000fdff, 0x7fffff1f, 0x800000df,
        ],
    ),
    (
        0x88888888,
        0x77777777,
        0xffffffff,
        [
            0x907f5e6f, 0x7f6d5e6f, 0xffff20df, 0x0000fcdf, 0xfffffe3f, 0x000001bf,
        ],
    ),
    (
        0x1234abcd,
        0xfedc5678,
        0x13579bdf,
        [
            0xf6d23ea7, 0x5f7e3ea7, 0x13575ff5, 0x135873f5, 0x13579b81, 0x13579d91,
        ],
    ),
    (
        0x01020304,
        0x05060708,
        0x00000009,
        [
            0x001a4435, 0x001a4435, 0x0000004f, 0x0000004f, 0x0000000f, 0x0000004f,
        ],
    ),
    (
        0xffff0001,
        0x0001ffff,
        0x00000000,
        [
            0xfffffffe, 0x0001fffe, 0xfffffffe, 0x000001fe, 0xfffffffe, 0x0000001e,
        ],
    ),
    (
        0x00000000,
        0xffffffff,
        0x12345678,
        [
            0x12345678, 0x12345678, 0x12345678, 0x12345678, 0x12345678, 0x12345678,
        ],
    ),
];

#[test]
fn packed_dot_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for &(a, b, c, wants) in DOT_ROWS {
        for (index, op) in (20u32..=25).enumerate() {
            for dst in [8, 9, 10, 255] {
                let mut ps = pixel(0, dst, [264, 265, 266], None, false);
                ps[16..20].copy_from_slice(&(0xcc004000 | op << 16 | dst).to_le_bytes());
                ps[20..24]
                    .copy_from_slice(&(0x18000000u32 | 264 | 265 << 9 | 266 << 18).to_le_bytes());
                assert_eq!(
                    render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]),
                    vec![wants[index].to_le_bytes().to_vec()]
                );
            }
        }
    }
}

#[test]
fn halfword_binary_graphics() {
    let gpu = NativeCompute::new().unwrap();
    let ops = [771u32, 772, 773, 775, 776, 777, 778, 779, 780, 788];
    let answer_index = [8, 9, 0, 4, 5, 10, 6, 11, 7, 3];
    for &(a, b, wants) in PACKED_ROWS {
        for (index, op) in ops.into_iter().enumerate() {
            for dst in [8, 9, 10, 255] {
                let mut ps = pixel(op, dst, [264, 265, 128], None, false);
                let old = if dst == 8 {
                    a
                } else if dst == 9 {
                    b
                } else {
                    0x13579bdf
                };
                if dst == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                    );
                }
                let want = (old & 0xffff0000) | (wants[answer_index[index]] & 65535);
                assert_eq!(
                    render(&gpu, &ps, [a, b, 0x13579bdf, 0, 0, 0, 0, 0]),
                    vec![want.to_le_bytes().to_vec()]
                );
            }
        }
    }
}

#[test]
fn signed_halfword_graphics() {
    let gpu = NativeCompute::new().unwrap();
    let ops = [781u32, 782];
    let answer_index = [1, 2];
    for &(a, b, wants) in PACKED_ROWS {
        for (index, op) in ops.into_iter().enumerate() {
            for dst in [8, 9, 10, 255] {
                let mut ps = pixel(op, dst, [264, 265, 128], None, false);
                let old = if dst == 8 {
                    a
                } else if dst == 9 {
                    b
                } else {
                    0x13579bdf
                };
                if dst == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                    );
                }
                let want = (old & 0xffff0000) | (wants[answer_index[index]] & 65535);
                assert_eq!(
                    render(&gpu, &ps, [a, b, 0x13579bdf, 0, 0, 0, 0, 0]),
                    vec![want.to_le_bytes().to_vec()]
                );
            }
        }
    }
}

#[test]
fn byte_float_graphics() {
    let gpu = NativeCompute::new().unwrap();
    let cases = [
        (0u32, 0u32),
        (1, 0x3f800000),
        (2, 0x40000000),
        (3, 0x40400000),
        (127, 0x42fe0000),
        (128, 0x43000000),
        (254, 0x437e0000),
        (255, 0x437f0000),
    ];
    for byte in 0..4 {
        for wide in [false, true] {
            for dst in [8, 10, 255] {
                for (value, want) in cases {
                    let mut ps = pixel(0, dst, [264, 128, 128], None, false);
                    let words = if wide {
                        vec![0xd4000000 | (401 + byte) << 16 | dst, 0x02010000 | 264]
                    } else {
                        vec![0x7e000000 | dst << 17 | (17 + byte) << 9 | 264]
                    };
                    ps.splice(16..24, words.into_iter().flat_map(u32::to_le_bytes));
                    let a = (0xa5963cc3 & !(255 << (byte * 8))) | (value << (byte * 8));
                    assert_eq!(
                        render(&gpu, &ps, [a, 0, 0, 0, 0, 0, 0, 0]),
                        vec![want.to_le_bytes().to_vec()]
                    );
                }
            }
        }
    }
}

#[test]
fn halfword_ternary_graphics() {
    let gpu = NativeCompute::new().unwrap();
    let ops = [832u32, 850, 851, 853, 854, 856, 857, 862, 874, 875];
    let rows: &[(u32, u32, u32, [u32; 10])] = &[
        (
            0x11110002,
            0x22220003,
            0x33330004,
            [
                0x0000000a, 0x00000002, 0x00000002, 0x00000004, 0x00000004, 0x00000003, 0x00000003,
                0x0000000a, 0xffffffff, 0x7fff7fff,
            ],
        ),
        (
            0xaaaaffff,
            0x55550001,
            0x98760000,
            [
                0x0000ffff, 0x0000ffff, 0x00000000, 0x00000001, 0x0000ffff, 0x00000000, 0x00000001,
                0x0000ffff, 0xffffffff, 0x7fff8000,
            ],
        ),
        (
            0x12348000,
            0xabcd7fff,
            0xfeedffff,
            [
                0x00007fff, 0x00008000, 0x00007fff, 0x00007fff, 0x0000ffff, 0x0000ffff, 0x00008000,
                0x00007fff, 0xffffffff, 0x80007fff,
            ],
        ),
        (
            0xffff7fff,
            0x00008000,
            0x00000001,
            [
                0x00008001, 0x00008000, 0x00000001, 0x00007fff, 0x00008000, 0x00000001, 0x00007fff,
                0x00008001, 0x8000ffff, 0x7fff8000,
            ],
        ),
        (
            0x80000000,
            0x7fffffff,
            0xffffffff,
            [
                0x0000ffff, 0x0000ffff, 0x00000000, 0x00000000, 0x0000ffff, 0x0000ffff, 0x0000ffff,
                0x0000ffff, 0xffffffff, 0x7fff8000,
            ],
        ),
        (
            0x00010000,
            0xffff7fff,
            0x80000000,
            [
                0x00000000, 0x00000000, 0x00000000, 0x00007fff, 0x00007fff, 0x00000000, 0x00000000,
                0x00000000, 0xffffffff, 0x80007fff,
            ],
        ),
        (
            0xffffffff,
            0xffffffff,
            0xffffffff,
            [
                0x00000000, 0x0000ffff, 0x0000ffff, 0x0000ffff, 0x0000ffff, 0x0000ffff, 0x0000ffff,
                0x00000000, 0xffffffff, 0xffffffff,
            ],
        ),
        (
            0x00007fff,
            0xffff8000,
            0x00008000,
            [
                0x00000000, 0x00008000, 0x00007fff, 0x00007fff, 0x00008000, 0x00008000, 0x00008000,
                0x00000000, 0xffff7fff, 0x80007fff,
            ],
        ),
    ];
    for &(a, b, c, wants) in rows {
        for (i, op) in ops.into_iter().enumerate() {
            for dst in [8, 9, 10, 255] {
                let mut ps = pixel(
                    op,
                    dst,
                    [264, 265, if op >= 874 { 128 } else { 266 }],
                    None,
                    false,
                );
                let old = match dst {
                    8 => a,
                    9 => b,
                    10 => c,
                    _ => 0x13579bdf,
                };
                if dst == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                    );
                }
                let want = if op >= 874 {
                    wants[i]
                } else {
                    (old & 0xffff0000) | wants[i]
                };
                assert_eq!(
                    render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]),
                    vec![want.to_le_bytes().to_vec()],
                    "op={op}"
                );
            }
        }
    }
}

#[test]
fn halfword_ternary_graphics_requires_initialized_retained_half() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for op in [832, 850, 851, 853, 854, 856, 857, 862, 874, 875] {
        let ps = pixel(
            op,
            255,
            [264, 265, if op >= 874 { 128 } else { 266 }],
            None,
            false,
        );
        assert_eq!(
            compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_ok(),
            op >= 874,
            "op={op}"
        );
    }
}

#[path = "../../../../fixtures/rdna2/float-round-cases.rs"]
mod float_round_cases;
#[test]
fn float_round_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for op in [14u32, 33, 34, 35, 36] {
        for wide in [false, true] {
            for dst in [8, 255] {
                let rows: Vec<(u32, u32)> = if op == 14 {
                    (0..16)
                        .map(|i| (0xa5963cc0 | i, float_round_cases::OFFSET_BITS[i as usize]))
                        .collect()
                } else {
                    float_round_cases::ROUND_ROWS
                        .iter()
                        .map(|r| (r.0, r.1[(op - 33) as usize]))
                        .collect()
                };
                for (a, want) in rows {
                    let mut ps = pixel(op + 384, dst, [264, 128, 128], None, false);
                    if !wide {
                        ps.splice(
                            16..24,
                            (0x7e000000u32 | dst << 17 | op << 9 | 264).to_le_bytes(),
                        );
                    }
                    assert_eq!(
                        render(&gpu, &ps, [a, 0, 0, 0, 0, 0, 0, 0]),
                        vec![want.to_le_bytes().to_vec()],
                        "op={op} wide={wide} a={a:x}"
                    );
                }
            }
        }
    }
}

#[path = "../../../../fixtures/rdna2/half-round-cases.rs"]
mod half_round_cases;
#[test]
fn half_round_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for op in 90..=94 {
        for wide in [false, true] {
            for dst in [8, 255] {
                for &(a, answers) in half_round_cases::ROWS {
                    let mut ps = pixel(op + 384, dst, [264, 128, 128], None, false);
                    if !wide {
                        ps.splice(
                            16..24,
                            (0x7e000000u32 | dst << 17 | op << 9 | 264).to_le_bytes(),
                        );
                    }
                    let old = if dst == 8 { a } else { 0x13579bdf };
                    if dst == 255 {
                        ps.splice(
                            16..16,
                            [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                        );
                    }
                    let want = (old & 0xffff0000) | answers[(op - 90) as usize];
                    assert_eq!(
                        render(&gpu, &ps, [a, 0, 0, 0, 0, 0, 0, 0]),
                        vec![want.to_le_bytes().to_vec()],
                        "op={op} wide={wide} dst={dst} a={a:x}"
                    );
                }
            }
        }
    }
}

#[test]
fn half_round_graphics_requires_initialized_retained_half() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for op in 90..=94 {
        for wide in [false, true] {
            let mut ps = pixel(op + 384, 255, [264, 128, 128], None, false);
            if !wide {
                ps.splice(
                    16..24,
                    (0x7e000000u32 | 255 << 17 | op << 9 | 264).to_le_bytes(),
                );
            }
            assert!(
                compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_err()
            );
        }
    }
}

#[path = "../../../../fixtures/rdna2/float-convert-cases.rs"]
mod float_convert_cases;
#[test]
fn float_convert_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for op in float_convert_cases::OPS {
        for wide in [false, true] {
            for dst in [8, 255] {
                for &(a, answers) in float_convert_cases::ROWS {
                    let mut ps = pixel(op + 384, dst, [264, 128, 128], None, false);
                    if !wide {
                        ps.splice(
                            16..24,
                            (0x7e000000u32 | dst << 17 | op << 9 | 264).to_le_bytes(),
                        );
                    }
                    let old = if dst == 8 { a } else { 0x13579bdf };
                    if dst == 255 {
                        ps.splice(
                            16..16,
                            [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                        );
                    }
                    let want = (if matches!(op, 10 | 80 | 81) {
                        old & 0xffff0000
                    } else {
                        0
                    }) | answers[float_convert_cases::OPS
                        .iter()
                        .position(|&x| x == op)
                        .unwrap()];
                    assert_eq!(
                        render(&gpu, &ps, [a, 0, 0, 0, 0, 0, 0, 0]),
                        vec![want.to_le_bytes().to_vec()],
                        "op={op} wide={wide} dst={dst} a={a:x}"
                    );
                }
            }
        }
    }
}

#[test]
fn float_convert_graphics_requires_initialized_retained_half() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for op in float_convert_cases::OPS {
        for wide in [false, true] {
            let mut ps = pixel(op + 384, 255, [264, 128, 128], None, false);
            if !wide {
                ps.splice(
                    16..24,
                    (0x7e000000u32 | 255 << 17 | op << 9 | 264).to_le_bytes(),
                );
            }
            assert_eq!(
                compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_err(),
                matches!(op, 10 | 80 | 81)
            );
        }
    }
}

#[path = "../../../../fixtures/rdna2/float-select-cases.rs"]
mod float_select_cases;
fn float_select_pixel(op: u32, wide: bool, dst: u32) -> Vec<u8> {
    let n = float_select_cases::arity(op);
    let mut ps = pixel(
        op,
        dst,
        [
            264,
            if n >= 2 { 265 } else { 128 },
            if n == 3 { 266 } else { 128 },
        ],
        None,
        false,
    );
    if !wide {
        let word = if n == 1 {
            0x7e000000 | dst << 17 | (op - 384) << 9 | 264
        } else {
            (op - 256) << 25 | dst << 17 | 9 << 9 | 264
        };
        ps.splice(16..24, word.to_le_bytes());
    }
    ps
}
#[test]
fn float_select_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for &(op, wide) in float_select_cases::FORMS {
        let index = float_select_cases::OPS
            .iter()
            .position(|&x| x == op)
            .unwrap();
        for dst in [8, 9, 10, 255] {
            for &(a, b, c, answers) in float_select_cases::ROWS {
                let mut ps = float_select_pixel(op, wide, dst);
                let old = match dst {
                    8 => a,
                    9 => b,
                    10 => c,
                    _ => 0x13579bdf,
                };
                if dst == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                    );
                }
                let expected = answers[index]
                    | if float_select_cases::retains(op) {
                        old & 0xffff0000
                    } else {
                        0
                    };
                assert_eq!(
                    render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]),
                    vec![expected.to_le_bytes().to_vec()],
                    "{} wide={wide} dst={dst} a={a:x} b={b:x} c={c:x}",
                    float_select_cases::NAMES[index]
                );
            }
        }
    }
}
#[test]
fn float_select_graphics_retained_destination_validation() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for &(op, wide) in float_select_cases::FORMS {
        let ps = float_select_pixel(op, wide, 255);
        assert_eq!(
            compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_err(),
            float_select_cases::retains(op)
        );
    }
}

#[allow(dead_code)]
#[path = "../../../../fixtures/rdna2/float-math-cases.rs"]
mod float_math_cases;
fn float_math_pixel(op: u32, wide: bool, dst: u32) -> Vec<u8> {
    let n = float_math_cases::arity(op);
    let mut ps = pixel(
        op,
        dst,
        [
            264,
            if n >= 2 { 265 } else { 128 },
            if n == 3 { 266 } else { 128 },
        ],
        None,
        false,
    );
    if !wide {
        let word = if n == 1 {
            0x7e000000 | dst << 17 | (op - 384) << 9 | 264
        } else {
            (op - 256) << 25 | dst << 17 | 9 << 9 | 264
        };
        ps.splice(16..24, word.to_le_bytes());
    }
    ps
}
#[test]
fn float_math_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for &(op, wide) in float_math_cases::FORMS {
        let index = float_math_cases::OPS.iter().position(|&x| x == op).unwrap();
        for dst in [8, 9, 10, 255] {
            for &(a, b, c, answers) in float_math_cases::ROWS {
                let mut ps = float_math_pixel(op, wide, dst);
                let old = match dst {
                    8 => a,
                    9 => b,
                    10 => c,
                    _ => 0x13579bdf,
                };
                if dst == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                    );
                }
                let expected = answers[index]
                    | if float_math_cases::retains(op) {
                        old & 0xffff0000
                    } else {
                        0
                    };
                let rendered = render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]);
                let actual = u32::from_le_bytes(rendered[0][..4].try_into().unwrap());
                assert!(
                    float_math_cases::numerical_match(op, a, actual, expected),
                    "{} wide={wide} dst={dst} a={a:x} b={b:x} c={c:x} got={actual:08x} want={expected:08x}",
                    float_math_cases::NAMES[index]
                );
            }
        }
    }
}
#[test]
fn float_math_graphics_retained_destination_validation() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for &(op, wide) in float_math_cases::FORMS {
        let ps = float_math_pixel(op, wide, 255);
        assert_eq!(
            compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_err(),
            float_math_cases::retains(op)
        );
    }
}

#[allow(dead_code)]
#[path = "../../../../fixtures/rdna2/normalized-packing-cases.rs"]
mod normalized_packing_cases;
fn normalized_packing_pixel(op: u32, wide: bool, dst: u32) -> Vec<u8> {
    let n = normalized_packing_cases::arity(op);
    let mut ps = pixel(
        op,
        dst,
        [
            264,
            if n >= 2 { 265 } else { 128 },
            if n == 3 { 266 } else { 128 },
        ],
        None,
        false,
    );
    if !wide {
        let word = if n == 1 {
            0x7e000000 | dst << 17 | (op - 384) << 9 | 264
        } else {
            (op - 256) << 25 | dst << 17 | 9 << 9 | 264
        };
        ps.splice(16..24, word.to_le_bytes());
    }
    ps
}
#[test]
fn normalized_packing_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for &(op, wide) in normalized_packing_cases::FORMS {
        let index = normalized_packing_cases::OPS
            .iter()
            .position(|&x| x == op)
            .unwrap();
        for dst in [8, 9, 10, 255] {
            for &(a, b, c, answers) in normalized_packing_cases::ROWS {
                let mut ps = normalized_packing_pixel(op, wide, dst);
                let old = match dst {
                    8 => a,
                    9 => b,
                    10 => c,
                    _ => 0x13579bdf,
                };
                if dst == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                    );
                }
                let expected = answers[index]
                    | if normalized_packing_cases::retains(op) {
                        old & 0xffff0000
                    } else {
                        0
                    };
                let rendered = render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]);
                let actual = u32::from_le_bytes(rendered[0][..4].try_into().unwrap());
                assert!(
                    normalized_packing_cases::numerical_match(op, a, actual, expected),
                    "{} wide={wide} dst={dst} a={a:x} b={b:x} c={c:x} got={actual:08x} want={expected:08x}",
                    normalized_packing_cases::NAMES[index]
                );
            }
        }
    }
}
#[test]
fn normalized_packing_graphics_retained_destination_validation() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for &(op, wide) in normalized_packing_cases::FORMS {
        let ps = normalized_packing_pixel(op, wide, 255);
        assert_eq!(
            compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_err(),
            normalized_packing_cases::retains(op)
        );
    }
}

#[allow(dead_code)]
#[path = "../../../../fixtures/rdna2/trig-cases.rs"]
mod trig_cases;
fn trig_pixel(op: u32, wide: bool, dst: u32) -> Vec<u8> {
    let n = trig_cases::arity(op);
    let mut ps = pixel(
        op,
        dst,
        [
            264,
            if n >= 2 { 265 } else { 128 },
            if n == 3 { 266 } else { 128 },
        ],
        None,
        false,
    );
    if !wide {
        let word = if n == 1 {
            0x7e000000 | dst << 17 | (op - 384) << 9 | 264
        } else {
            (op - 256) << 25 | dst << 17 | 9 << 9 | 264
        };
        ps.splice(16..24, word.to_le_bytes());
    }
    ps
}
#[test]
fn trig_graphics() {
    let gpu = NativeCompute::new().unwrap();
    for &(op, wide) in trig_cases::FORMS {
        let index = trig_cases::OPS.iter().position(|&x| x == op).unwrap();
        for dst in [8, 9, 10, 255] {
            for &(a, b, c, answers) in trig_cases::ROWS {
                let mut ps = trig_pixel(op, wide, dst);
                let old = match dst {
                    8 => a,
                    9 => b,
                    10 => c,
                    _ => 0x13579bdf,
                };
                if dst == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ffu32, old].into_iter().flat_map(u32::to_le_bytes),
                    );
                }
                let expected = answers[index]
                    | if trig_cases::retains(op) {
                        old & 0xffff0000
                    } else {
                        0
                    };
                let rendered = render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]);
                let actual = u32::from_le_bytes(rendered[0][..4].try_into().unwrap());
                assert!(
                    trig_cases::numerical_match(op, a, actual, expected),
                    "{} wide={wide} dst={dst} a={a:x} b={b:x} c={c:x} got={actual:08x} want={expected:08x}",
                    trig_cases::NAMES[index]
                );
            }
        }
    }
}
#[test]
fn trig_graphics_retained_destination_validation() {
    let mut types = GraphicsPipelineTypes::default();
    types.colors[0] = GraphicsExportType::Uint;
    for &(op, wide) in trig_cases::FORMS {
        let ps = trig_pixel(op, wide, 255);
        assert_eq!(
            compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_err(),
            trig_cases::retains(op)
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Append to crates/metal/tests/native/vop3_mad_sad_graphics.rs.
// Original static host-float answers; does not invoke a production/reference evaluator.
// Uses that file's render/pixel helpers and VS. No new imports or fixture dependencies.
// Each half is exported in its own R32Uint draw; reconstruct for NaN-class assertions.
// NaN payload/sign are deliberately unspecified here. All other bits are exact,
// including zeros, infinities, gradual underflow, saturation and negative-tiny FRACT=1.
// Fixed-mode contract only; no guest MODE, exception or modifier coverage.
mod vector_wide_graphics {
    use super::*;
    const OPS: [u32; 16] = [
        387, 388, 399, 400, 405, 406, 407, 408, 409, 410, 444, 445, 446, 767, 768, 769,
    ];
    // (canonical opcode, a bits, b bits, expected bits, NaN class: 0/exact,32,64)
    const ROWS: &[(u32, u64, u64, u64, u8)] = &[
        (
            387,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x8000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x0000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x8000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x000fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x0010000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x000000007fffffff,
            0,
        ),
        (
            387,
            0x7ff0000000000000,
            0x0000000000000000,
            0x000000007fffffff,
            0,
        ),
        (
            387,
            0xfff0000000000000,
            0x0000000000000000,
            0x0000000080000000,
            0,
        ),
        (
            387,
            0x7ff0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0xfff8000012345678,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0xc004000000000000,
            0x0000000000000000,
            0x00000000fffffffe,
            0,
        ),
        (
            387,
            0xbff8000000000000,
            0x0000000000000000,
            0x00000000ffffffff,
            0,
        ),
        (
            387,
            0xbff0000000000000,
            0x0000000000000000,
            0x00000000ffffffff,
            0,
        ),
        (
            387,
            0xbfe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3fe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3ff0000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            387,
            0x3ff8000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            387,
            0x4004000000000000,
            0x0000000000000000,
            0x0000000000000002,
            0,
        ),
        (
            387,
            0x41e0000000000000,
            0x0000000000000000,
            0x000000007fffffff,
            0,
        ),
        (
            387,
            0xc1e0000000200000,
            0x0000000000000000,
            0x0000000080000000,
            0,
        ),
        (
            387,
            0x41f0000000000000,
            0x0000000000000000,
            0x000000007fffffff,
            0,
        ),
        (
            387,
            0x3690000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x36a0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3810000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3ff0000010000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            387,
            0x3ff0000030000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            387,
            0x47effffff0000000,
            0x0000000000000000,
            0x000000007fffffff,
            0,
        ),
        (
            387,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3fe0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3ff0000000000001,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            387,
            0x368fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            387,
            0x3690000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            388,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            388,
            0x0000000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            388,
            0x000000007fffffff,
            0x0000000000000000,
            0x41dfffffffc00000,
            0,
        ),
        (
            388,
            0x0000000080000000,
            0x0000000000000000,
            0xc1e0000000000000,
            0,
        ),
        (
            388,
            0x00000000ffffffff,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            388,
            0x0000000001000001,
            0x0000000000000000,
            0x4170000010000000,
            0,
        ),
        (
            388,
            0xdeadbeef80000001,
            0x0000000000000000,
            0xc1dfffffffc00000,
            0,
        ),
        (
            399,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            399,
            0x8000000000000000,
            0x0000000000000000,
            0x0000000080000000,
            0,
        ),
        (
            399,
            0x0000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            399,
            0x8000000000000001,
            0x0000000000000000,
            0x0000000080000000,
            0,
        ),
        (
            399,
            0x000fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            399,
            0x0010000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            399,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x000000007f800000,
            0,
        ),
        (
            399,
            0x7ff0000000000000,
            0x0000000000000000,
            0x000000007f800000,
            0,
        ),
        (
            399,
            0xfff0000000000000,
            0x0000000000000000,
            0x00000000ff800000,
            0,
        ),
        (
            399,
            0x7ff0000000000001,
            0x0000000000000000,
            0x000000007fc00000,
            32,
        ),
        (
            399,
            0xfff8000012345678,
            0x0000000000000000,
            0x00000000ffc00000,
            32,
        ),
        (
            399,
            0xc004000000000000,
            0x0000000000000000,
            0x00000000c0200000,
            0,
        ),
        (
            399,
            0xbff8000000000000,
            0x0000000000000000,
            0x00000000bfc00000,
            0,
        ),
        (
            399,
            0xbff0000000000000,
            0x0000000000000000,
            0x00000000bf800000,
            0,
        ),
        (
            399,
            0xbfe0000000000000,
            0x0000000000000000,
            0x00000000bf000000,
            0,
        ),
        (
            399,
            0x3fe0000000000000,
            0x0000000000000000,
            0x000000003f000000,
            0,
        ),
        (
            399,
            0x3ff0000000000000,
            0x0000000000000000,
            0x000000003f800000,
            0,
        ),
        (
            399,
            0x3ff8000000000000,
            0x0000000000000000,
            0x000000003fc00000,
            0,
        ),
        (
            399,
            0x4004000000000000,
            0x0000000000000000,
            0x0000000040200000,
            0,
        ),
        (
            399,
            0x41e0000000000000,
            0x0000000000000000,
            0x000000004f000000,
            0,
        ),
        (
            399,
            0xc1e0000000200000,
            0x0000000000000000,
            0x00000000cf000000,
            0,
        ),
        (
            399,
            0x41f0000000000000,
            0x0000000000000000,
            0x000000004f800000,
            0,
        ),
        (
            399,
            0x3690000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            399,
            0x36a0000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            399,
            0x3810000000000000,
            0x0000000000000000,
            0x0000000000800000,
            0,
        ),
        (
            399,
            0x3ff0000010000000,
            0x0000000000000000,
            0x000000003f800000,
            0,
        ),
        (
            399,
            0x3ff0000030000000,
            0x0000000000000000,
            0x000000003f800002,
            0,
        ),
        (
            399,
            0x47effffff0000000,
            0x0000000000000000,
            0x000000007f800000,
            0,
        ),
        (
            399,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x000000003f000000,
            0,
        ),
        (
            399,
            0x3fe0000000000001,
            0x0000000000000000,
            0x000000003f000000,
            0,
        ),
        (
            399,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x000000003f800000,
            0,
        ),
        (
            399,
            0x3ff0000000000001,
            0x0000000000000000,
            0x000000003f800000,
            0,
        ),
        (
            399,
            0x368fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            399,
            0x3690000000000001,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            400,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            400,
            0x0000000080000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            400,
            0x0000000000000001,
            0x0000000000000000,
            0x36a0000000000000,
            0,
        ),
        (
            400,
            0x0000000080000001,
            0x0000000000000000,
            0xb6a0000000000000,
            0,
        ),
        (
            400,
            0x00000000007fffff,
            0x0000000000000000,
            0x380fffffc0000000,
            0,
        ),
        (
            400,
            0x0000000000800000,
            0x0000000000000000,
            0x3810000000000000,
            0,
        ),
        (
            400,
            0x000000003f800001,
            0x0000000000000000,
            0x3ff0000020000000,
            0,
        ),
        (
            400,
            0x000000007f7fffff,
            0x0000000000000000,
            0x47efffffe0000000,
            0,
        ),
        (
            400,
            0x000000007f800000,
            0x0000000000000000,
            0x7ff0000000000000,
            0,
        ),
        (
            400,
            0x00000000ff800000,
            0x0000000000000000,
            0xfff0000000000000,
            0,
        ),
        (
            400,
            0x000000007f800001,
            0x0000000000000000,
            0x7ff8000020000000,
            64,
        ),
        (
            400,
            0x00000000ffc12345,
            0x0000000000000000,
            0xfff82468a0000000,
            64,
        ),
        (
            400,
            0xdeadbeef3f000001,
            0x0000000000000000,
            0x3fe0000020000000,
            0,
        ),
        (
            405,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x8000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x0000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x8000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x000fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x0010000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x00000000ffffffff,
            0,
        ),
        (
            405,
            0x7ff0000000000000,
            0x0000000000000000,
            0x00000000ffffffff,
            0,
        ),
        (
            405,
            0xfff0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x7ff0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0xfff8000012345678,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0xc004000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0xbff8000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0xbff0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0xbfe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3fe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3ff0000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            405,
            0x3ff8000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            405,
            0x4004000000000000,
            0x0000000000000000,
            0x0000000000000002,
            0,
        ),
        (
            405,
            0x41e0000000000000,
            0x0000000000000000,
            0x0000000080000000,
            0,
        ),
        (
            405,
            0xc1e0000000200000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x41f0000000000000,
            0x0000000000000000,
            0x00000000ffffffff,
            0,
        ),
        (
            405,
            0x3690000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x36a0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3810000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3ff0000010000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            405,
            0x3ff0000030000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            405,
            0x47effffff0000000,
            0x0000000000000000,
            0x00000000ffffffff,
            0,
        ),
        (
            405,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3fe0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3ff0000000000001,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            405,
            0x368fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            405,
            0x3690000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            406,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            406,
            0x0000000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            406,
            0x000000007fffffff,
            0x0000000000000000,
            0x41dfffffffc00000,
            0,
        ),
        (
            406,
            0x0000000080000000,
            0x0000000000000000,
            0x41e0000000000000,
            0,
        ),
        (
            406,
            0x00000000ffffffff,
            0x0000000000000000,
            0x41efffffffe00000,
            0,
        ),
        (
            406,
            0x0000000001000001,
            0x0000000000000000,
            0x4170000010000000,
            0,
        ),
        (
            406,
            0xdeadbeef80000001,
            0x0000000000000000,
            0x41e0000000200000,
            0,
        ),
        (
            407,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x8000000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            407,
            0x0000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x8000000000000001,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            407,
            0x000fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x0010000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x7fefffffffffffff,
            0,
        ),
        (
            407,
            0x7ff0000000000000,
            0x0000000000000000,
            0x7ff0000000000000,
            0,
        ),
        (
            407,
            0xfff0000000000000,
            0x0000000000000000,
            0xfff0000000000000,
            0,
        ),
        (
            407,
            0x7ff0000000000001,
            0x0000000000000000,
            0x7ff0000000000001,
            64,
        ),
        (
            407,
            0xfff8000012345678,
            0x0000000000000000,
            0xfff8000012345678,
            64,
        ),
        (
            407,
            0xc004000000000000,
            0x0000000000000000,
            0xc000000000000000,
            0,
        ),
        (
            407,
            0xbff8000000000000,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            407,
            0xbff0000000000000,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            407,
            0xbfe0000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            407,
            0x3fe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x3ff0000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            407,
            0x3ff8000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            407,
            0x4004000000000000,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            407,
            0x41e0000000000000,
            0x0000000000000000,
            0x41e0000000000000,
            0,
        ),
        (
            407,
            0xc1e0000000200000,
            0x0000000000000000,
            0xc1e0000000200000,
            0,
        ),
        (
            407,
            0x41f0000000000000,
            0x0000000000000000,
            0x41f0000000000000,
            0,
        ),
        (
            407,
            0x3690000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x36a0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x3810000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x3ff0000010000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            407,
            0x3ff0000030000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            407,
            0x47effffff0000000,
            0x0000000000000000,
            0x47effffff0000000,
            0,
        ),
        (
            407,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x3fe0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x3ff0000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            407,
            0x368fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            407,
            0x3690000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            408,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            408,
            0x8000000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            408,
            0x0000000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x8000000000000001,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            408,
            0x000fffffffffffff,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x0010000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x7fefffffffffffff,
            0,
        ),
        (
            408,
            0x7ff0000000000000,
            0x0000000000000000,
            0x7ff0000000000000,
            0,
        ),
        (
            408,
            0xfff0000000000000,
            0x0000000000000000,
            0xfff0000000000000,
            0,
        ),
        (
            408,
            0x7ff0000000000001,
            0x0000000000000000,
            0x7ff0000000000001,
            64,
        ),
        (
            408,
            0xfff8000012345678,
            0x0000000000000000,
            0xfff8000012345678,
            64,
        ),
        (
            408,
            0xc004000000000000,
            0x0000000000000000,
            0xc000000000000000,
            0,
        ),
        (
            408,
            0xbff8000000000000,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            408,
            0xbff0000000000000,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            408,
            0xbfe0000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            408,
            0x3fe0000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3ff0000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3ff8000000000000,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            408,
            0x4004000000000000,
            0x0000000000000000,
            0x4008000000000000,
            0,
        ),
        (
            408,
            0x41e0000000000000,
            0x0000000000000000,
            0x41e0000000000000,
            0,
        ),
        (
            408,
            0xc1e0000000200000,
            0x0000000000000000,
            0xc1e0000000200000,
            0,
        ),
        (
            408,
            0x41f0000000000000,
            0x0000000000000000,
            0x41f0000000000000,
            0,
        ),
        (
            408,
            0x3690000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x36a0000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3810000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3ff0000010000000,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            408,
            0x3ff0000030000000,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            408,
            0x47effffff0000000,
            0x0000000000000000,
            0x47effffff0000000,
            0,
        ),
        (
            408,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3fe0000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3ff0000000000001,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            408,
            0x368fffffffffffff,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            408,
            0x3690000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            409,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x8000000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            409,
            0x0000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x8000000000000001,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            409,
            0x000fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x0010000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x7fefffffffffffff,
            0,
        ),
        (
            409,
            0x7ff0000000000000,
            0x0000000000000000,
            0x7ff0000000000000,
            0,
        ),
        (
            409,
            0xfff0000000000000,
            0x0000000000000000,
            0xfff0000000000000,
            0,
        ),
        (
            409,
            0x7ff0000000000001,
            0x0000000000000000,
            0x7ff0000000000001,
            64,
        ),
        (
            409,
            0xfff8000012345678,
            0x0000000000000000,
            0xfff8000012345678,
            64,
        ),
        (
            409,
            0xc004000000000000,
            0x0000000000000000,
            0xc000000000000000,
            0,
        ),
        (
            409,
            0xbff8000000000000,
            0x0000000000000000,
            0xc000000000000000,
            0,
        ),
        (
            409,
            0xbff0000000000000,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            409,
            0xbfe0000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            409,
            0x3fe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x3ff0000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            409,
            0x3ff8000000000000,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            409,
            0x4004000000000000,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            409,
            0x41e0000000000000,
            0x0000000000000000,
            0x41e0000000000000,
            0,
        ),
        (
            409,
            0xc1e0000000200000,
            0x0000000000000000,
            0xc1e0000000200000,
            0,
        ),
        (
            409,
            0x41f0000000000000,
            0x0000000000000000,
            0x41f0000000000000,
            0,
        ),
        (
            409,
            0x3690000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x36a0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x3810000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x3ff0000010000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            409,
            0x3ff0000030000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            409,
            0x47effffff0000000,
            0x0000000000000000,
            0x47effffff0000000,
            0,
        ),
        (
            409,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x3fe0000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            409,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            409,
            0x3ff0000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            409,
            0x368fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            409,
            0x3690000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x8000000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            410,
            0x0000000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x8000000000000001,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            410,
            0x000fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x0010000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x7fefffffffffffff,
            0,
        ),
        (
            410,
            0x7ff0000000000000,
            0x0000000000000000,
            0x7ff0000000000000,
            0,
        ),
        (
            410,
            0xfff0000000000000,
            0x0000000000000000,
            0xfff0000000000000,
            0,
        ),
        (
            410,
            0x7ff0000000000001,
            0x0000000000000000,
            0x7ff0000000000001,
            64,
        ),
        (
            410,
            0xfff8000012345678,
            0x0000000000000000,
            0xfff8000012345678,
            64,
        ),
        (
            410,
            0xc004000000000000,
            0x0000000000000000,
            0xc008000000000000,
            0,
        ),
        (
            410,
            0xbff8000000000000,
            0x0000000000000000,
            0xc000000000000000,
            0,
        ),
        (
            410,
            0xbff0000000000000,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            410,
            0xbfe0000000000000,
            0x0000000000000000,
            0xbff0000000000000,
            0,
        ),
        (
            410,
            0x3fe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x3ff0000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            410,
            0x3ff8000000000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            410,
            0x4004000000000000,
            0x0000000000000000,
            0x4000000000000000,
            0,
        ),
        (
            410,
            0x41e0000000000000,
            0x0000000000000000,
            0x41e0000000000000,
            0,
        ),
        (
            410,
            0xc1e0000000200000,
            0x0000000000000000,
            0xc1e0000000200000,
            0,
        ),
        (
            410,
            0x41f0000000000000,
            0x0000000000000000,
            0x41f0000000000000,
            0,
        ),
        (
            410,
            0x3690000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x36a0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x3810000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x3ff0000010000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            410,
            0x3ff0000030000000,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            410,
            0x47effffff0000000,
            0x0000000000000000,
            0x47effffff0000000,
            0,
        ),
        (
            410,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x3fe0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x3ff0000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            410,
            0x368fffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            410,
            0x3690000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x8000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x0000000000000001,
            0x0000000000000000,
            0x00000000fffffbcf,
            0,
        ),
        (
            444,
            0x8000000000000001,
            0x0000000000000000,
            0x00000000fffffbcf,
            0,
        ),
        (
            444,
            0x000fffffffffffff,
            0x0000000000000000,
            0x00000000fffffc02,
            0,
        ),
        (
            444,
            0x0010000000000000,
            0x0000000000000000,
            0x00000000fffffc03,
            0,
        ),
        (
            444,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x0000000000000400,
            0,
        ),
        (
            444,
            0x7ff0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0xfff0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x7ff0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0xfff8000012345678,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0xc004000000000000,
            0x0000000000000000,
            0x0000000000000002,
            0,
        ),
        (
            444,
            0xbff8000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            444,
            0xbff0000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            444,
            0xbfe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x3fe0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x3ff0000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            444,
            0x3ff8000000000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            444,
            0x4004000000000000,
            0x0000000000000000,
            0x0000000000000002,
            0,
        ),
        (
            444,
            0x41e0000000000000,
            0x0000000000000000,
            0x0000000000000020,
            0,
        ),
        (
            444,
            0xc1e0000000200000,
            0x0000000000000000,
            0x0000000000000020,
            0,
        ),
        (
            444,
            0x41f0000000000000,
            0x0000000000000000,
            0x0000000000000021,
            0,
        ),
        (
            444,
            0x3690000000000000,
            0x0000000000000000,
            0x00000000ffffff6b,
            0,
        ),
        (
            444,
            0x36a0000000000000,
            0x0000000000000000,
            0x00000000ffffff6c,
            0,
        ),
        (
            444,
            0x3810000000000000,
            0x0000000000000000,
            0x00000000ffffff83,
            0,
        ),
        (
            444,
            0x3ff0000010000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            444,
            0x3ff0000030000000,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            444,
            0x47effffff0000000,
            0x0000000000000000,
            0x0000000000000080,
            0,
        ),
        (
            444,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x00000000ffffffff,
            0,
        ),
        (
            444,
            0x3fe0000000000001,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            444,
            0x3ff0000000000001,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            444,
            0x368fffffffffffff,
            0x0000000000000000,
            0x00000000ffffff6a,
            0,
        ),
        (
            444,
            0x3690000000000001,
            0x0000000000000000,
            0x00000000ffffff6b,
            0,
        ),
        (
            445,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            445,
            0x8000000000000000,
            0x0000000000000000,
            0x8000000000000000,
            0,
        ),
        (
            445,
            0x0000000000000001,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x8000000000000001,
            0x0000000000000000,
            0xbfe0000000000000,
            0,
        ),
        (
            445,
            0x000fffffffffffff,
            0x0000000000000000,
            0x3feffffffffffffe,
            0,
        ),
        (
            445,
            0x0010000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x3fefffffffffffff,
            0,
        ),
        (
            445,
            0x7ff0000000000000,
            0x0000000000000000,
            0x7ff0000000000000,
            0,
        ),
        (
            445,
            0xfff0000000000000,
            0x0000000000000000,
            0xfff0000000000000,
            0,
        ),
        (
            445,
            0x7ff0000000000001,
            0x0000000000000000,
            0x7ff0000000000001,
            64,
        ),
        (
            445,
            0xfff8000012345678,
            0x0000000000000000,
            0xfff8000012345678,
            64,
        ),
        (
            445,
            0xc004000000000000,
            0x0000000000000000,
            0xbfe4000000000000,
            0,
        ),
        (
            445,
            0xbff8000000000000,
            0x0000000000000000,
            0xbfe8000000000000,
            0,
        ),
        (
            445,
            0xbff0000000000000,
            0x0000000000000000,
            0xbfe0000000000000,
            0,
        ),
        (
            445,
            0xbfe0000000000000,
            0x0000000000000000,
            0xbfe0000000000000,
            0,
        ),
        (
            445,
            0x3fe0000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x3ff0000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x3ff8000000000000,
            0x0000000000000000,
            0x3fe8000000000000,
            0,
        ),
        (
            445,
            0x4004000000000000,
            0x0000000000000000,
            0x3fe4000000000000,
            0,
        ),
        (
            445,
            0x41e0000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0xc1e0000000200000,
            0x0000000000000000,
            0xbfe0000000200000,
            0,
        ),
        (
            445,
            0x41f0000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x3690000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x36a0000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x3810000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            445,
            0x3ff0000010000000,
            0x0000000000000000,
            0x3fe0000010000000,
            0,
        ),
        (
            445,
            0x3ff0000030000000,
            0x0000000000000000,
            0x3fe0000030000000,
            0,
        ),
        (
            445,
            0x47effffff0000000,
            0x0000000000000000,
            0x3feffffff0000000,
            0,
        ),
        (
            445,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x3fefffffffffffff,
            0,
        ),
        (
            445,
            0x3fe0000000000001,
            0x0000000000000000,
            0x3fe0000000000001,
            0,
        ),
        (
            445,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x3fefffffffffffff,
            0,
        ),
        (
            445,
            0x3ff0000000000001,
            0x0000000000000000,
            0x3fe0000000000001,
            0,
        ),
        (
            445,
            0x368fffffffffffff,
            0x0000000000000000,
            0x3fefffffffffffff,
            0,
        ),
        (
            445,
            0x3690000000000001,
            0x0000000000000000,
            0x3fe0000000000001,
            0,
        ),
        (
            446,
            0x0000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0x8000000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0x0000000000000001,
            0x0000000000000000,
            0x0000000000000001,
            0,
        ),
        (
            446,
            0x8000000000000001,
            0x0000000000000000,
            0x3ff0000000000000,
            0,
        ),
        (
            446,
            0x000fffffffffffff,
            0x0000000000000000,
            0x000fffffffffffff,
            0,
        ),
        (
            446,
            0x0010000000000000,
            0x0000000000000000,
            0x0010000000000000,
            0,
        ),
        (
            446,
            0x7fefffffffffffff,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0x7ff0000000000000,
            0x0000000000000000,
            0x7ff8000000000000,
            64,
        ),
        (
            446,
            0xfff0000000000000,
            0x0000000000000000,
            0x7ff8000000000000,
            64,
        ),
        (
            446,
            0x7ff0000000000001,
            0x0000000000000000,
            0x7ff8000000000000,
            64,
        ),
        (
            446,
            0xfff8000012345678,
            0x0000000000000000,
            0x7ff8000000000000,
            64,
        ),
        (
            446,
            0xc004000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            446,
            0xbff8000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            446,
            0xbff0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0xbfe0000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            446,
            0x3fe0000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            446,
            0x3ff0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0x3ff8000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            446,
            0x4004000000000000,
            0x0000000000000000,
            0x3fe0000000000000,
            0,
        ),
        (
            446,
            0x41e0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0xc1e0000000200000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0x41f0000000000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0x3690000000000000,
            0x0000000000000000,
            0x3690000000000000,
            0,
        ),
        (
            446,
            0x36a0000000000000,
            0x0000000000000000,
            0x36a0000000000000,
            0,
        ),
        (
            446,
            0x3810000000000000,
            0x0000000000000000,
            0x3810000000000000,
            0,
        ),
        (
            446,
            0x3ff0000010000000,
            0x0000000000000000,
            0x3e70000000000000,
            0,
        ),
        (
            446,
            0x3ff0000030000000,
            0x0000000000000000,
            0x3e88000000000000,
            0,
        ),
        (
            446,
            0x47effffff0000000,
            0x0000000000000000,
            0x0000000000000000,
            0,
        ),
        (
            446,
            0x3fdfffffffffffff,
            0x0000000000000000,
            0x3fdfffffffffffff,
            0,
        ),
        (
            446,
            0x3fe0000000000001,
            0x0000000000000000,
            0x3fe0000000000001,
            0,
        ),
        (
            446,
            0x3fefffffffffffff,
            0x0000000000000000,
            0x3fefffffffffffff,
            0,
        ),
        (
            446,
            0x3ff0000000000001,
            0x0000000000000000,
            0x3cb0000000000000,
            0,
        ),
        (
            446,
            0x368fffffffffffff,
            0x0000000000000000,
            0x368fffffffffffff,
            0,
        ),
        (
            446,
            0x3690000000000001,
            0x0000000000000000,
            0x3690000000000001,
            0,
        ),
        (
            767,
            0x0000000000000000,
            0x8000000000000001,
            0x8000000000000001,
            0,
        ),
        (
            767,
            0x0000000000000000,
            0x123456789abcdef0,
            0x123456789abcdef0,
            0,
        ),
        (
            767,
            0x0000000000000001,
            0x8000000000000001,
            0x0000000000000002,
            0,
        ),
        (
            767,
            0x0000000000000001,
            0x123456789abcdef0,
            0x2468acf13579bde0,
            0,
        ),
        (
            767,
            0x000000000000001f,
            0x8000000000000001,
            0x0000000080000000,
            0,
        ),
        (
            767,
            0x000000000000001f,
            0x123456789abcdef0,
            0x4d5e6f7800000000,
            0,
        ),
        (
            767,
            0x0000000000000020,
            0x8000000000000001,
            0x0000000100000000,
            0,
        ),
        (
            767,
            0x0000000000000020,
            0x123456789abcdef0,
            0x9abcdef000000000,
            0,
        ),
        (
            767,
            0x0000000000000021,
            0x8000000000000001,
            0x0000000200000000,
            0,
        ),
        (
            767,
            0x0000000000000021,
            0x123456789abcdef0,
            0x3579bde000000000,
            0,
        ),
        (
            767,
            0x000000000000003f,
            0x8000000000000001,
            0x8000000000000000,
            0,
        ),
        (
            767,
            0x000000000000003f,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            767,
            0x0000000000000040,
            0x8000000000000001,
            0x8000000000000001,
            0,
        ),
        (
            767,
            0x0000000000000040,
            0x123456789abcdef0,
            0x123456789abcdef0,
            0,
        ),
        (
            767,
            0x0000000000000041,
            0x8000000000000001,
            0x0000000000000002,
            0,
        ),
        (
            767,
            0x0000000000000041,
            0x123456789abcdef0,
            0x2468acf13579bde0,
            0,
        ),
        (
            767,
            0x000000000000007f,
            0x8000000000000001,
            0x8000000000000000,
            0,
        ),
        (
            767,
            0x000000000000007f,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            767,
            0x00000000ffffffff,
            0x8000000000000001,
            0x8000000000000000,
            0,
        ),
        (
            767,
            0x00000000ffffffff,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            768,
            0x0000000000000000,
            0x8000000000000001,
            0x8000000000000001,
            0,
        ),
        (
            768,
            0x0000000000000000,
            0x123456789abcdef0,
            0x123456789abcdef0,
            0,
        ),
        (
            768,
            0x0000000000000001,
            0x8000000000000001,
            0x4000000000000000,
            0,
        ),
        (
            768,
            0x0000000000000001,
            0x123456789abcdef0,
            0x091a2b3c4d5e6f78,
            0,
        ),
        (
            768,
            0x000000000000001f,
            0x8000000000000001,
            0x0000000100000000,
            0,
        ),
        (
            768,
            0x000000000000001f,
            0x123456789abcdef0,
            0x000000002468acf1,
            0,
        ),
        (
            768,
            0x0000000000000020,
            0x8000000000000001,
            0x0000000080000000,
            0,
        ),
        (
            768,
            0x0000000000000020,
            0x123456789abcdef0,
            0x0000000012345678,
            0,
        ),
        (
            768,
            0x0000000000000021,
            0x8000000000000001,
            0x0000000040000000,
            0,
        ),
        (
            768,
            0x0000000000000021,
            0x123456789abcdef0,
            0x00000000091a2b3c,
            0,
        ),
        (
            768,
            0x000000000000003f,
            0x8000000000000001,
            0x0000000000000001,
            0,
        ),
        (
            768,
            0x000000000000003f,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            768,
            0x0000000000000040,
            0x8000000000000001,
            0x8000000000000001,
            0,
        ),
        (
            768,
            0x0000000000000040,
            0x123456789abcdef0,
            0x123456789abcdef0,
            0,
        ),
        (
            768,
            0x0000000000000041,
            0x8000000000000001,
            0x4000000000000000,
            0,
        ),
        (
            768,
            0x0000000000000041,
            0x123456789abcdef0,
            0x091a2b3c4d5e6f78,
            0,
        ),
        (
            768,
            0x000000000000007f,
            0x8000000000000001,
            0x0000000000000001,
            0,
        ),
        (
            768,
            0x000000000000007f,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            768,
            0x00000000ffffffff,
            0x8000000000000001,
            0x0000000000000001,
            0,
        ),
        (
            768,
            0x00000000ffffffff,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            769,
            0x0000000000000000,
            0x8000000000000001,
            0x8000000000000001,
            0,
        ),
        (
            769,
            0x0000000000000000,
            0x123456789abcdef0,
            0x123456789abcdef0,
            0,
        ),
        (
            769,
            0x0000000000000001,
            0x8000000000000001,
            0xc000000000000000,
            0,
        ),
        (
            769,
            0x0000000000000001,
            0x123456789abcdef0,
            0x091a2b3c4d5e6f78,
            0,
        ),
        (
            769,
            0x000000000000001f,
            0x8000000000000001,
            0xffffffff00000000,
            0,
        ),
        (
            769,
            0x000000000000001f,
            0x123456789abcdef0,
            0x000000002468acf1,
            0,
        ),
        (
            769,
            0x0000000000000020,
            0x8000000000000001,
            0xffffffff80000000,
            0,
        ),
        (
            769,
            0x0000000000000020,
            0x123456789abcdef0,
            0x0000000012345678,
            0,
        ),
        (
            769,
            0x0000000000000021,
            0x8000000000000001,
            0xffffffffc0000000,
            0,
        ),
        (
            769,
            0x0000000000000021,
            0x123456789abcdef0,
            0x00000000091a2b3c,
            0,
        ),
        (
            769,
            0x000000000000003f,
            0x8000000000000001,
            0xffffffffffffffff,
            0,
        ),
        (
            769,
            0x000000000000003f,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            769,
            0x0000000000000040,
            0x8000000000000001,
            0x8000000000000001,
            0,
        ),
        (
            769,
            0x0000000000000040,
            0x123456789abcdef0,
            0x123456789abcdef0,
            0,
        ),
        (
            769,
            0x0000000000000041,
            0x8000000000000001,
            0xc000000000000000,
            0,
        ),
        (
            769,
            0x0000000000000041,
            0x123456789abcdef0,
            0x091a2b3c4d5e6f78,
            0,
        ),
        (
            769,
            0x000000000000007f,
            0x8000000000000001,
            0xffffffffffffffff,
            0,
        ),
        (
            769,
            0x000000000000007f,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
        (
            769,
            0x00000000ffffffff,
            0x8000000000000001,
            0xffffffffffffffff,
            0,
        ),
        (
            769,
            0x00000000ffffffff,
            0x123456789abcdef0,
            0x0000000000000000,
            0,
        ),
    ];
    fn pair_output(op: u32) -> bool {
        !matches!(op, 387 | 399 | 405 | 444)
    }
    fn shader(op: u32, wide: bool, dst: u32, half: u32) -> Vec<u8> {
        // Existing prefix snapshots uniforms into v8/v9/v10. Unary pair is
        // v[8:9]; shift count is v8 and shift input is the odd pair v[9:10].
        let mut ps = pixel(
            op,
            dst,
            [264, if op >= 767 { 265 } else { 128 }, 128],
            None,
            false,
        );
        if !wide {
            let word = 0x7e000000 | dst << 17 | (op - 384) << 9 | 264;
            ps.splice(16..24, word.to_le_bytes());
        }
        let export_sources = ps.len() - 8;
        ps[export_sources..export_sources + 4]
            .copy_from_slice(&((dst + half) * 0x01010101).to_le_bytes());
        ps
    }
    #[test]
    fn all_29_forms_exact_halves_and_overlapping_destinations() {
        let gpu = NativeCompute::new().unwrap();
        let mut forms = 0;
        for op in OPS {
            for wide in [false, true] {
                if op >= 767 && !wide {
                    continue;
                }
                forms += 1;
                // v7 overlaps the low source from below; v8 is exact unary
                // alias/count alias; v9 overwrites unary high/shift low;
                // v10 overwrites shift high (dst=src1+1). Pair v[254:255]
                // and single v255 cover the legal upper destination boundary.
                for dst in [7, 8, 9, 10, if pair_output(op) { 254 } else { 255 }] {
                    for &(row_op, a, b, want, class) in ROWS {
                        if row_op != op {
                            continue;
                        }
                        let values = if op >= 767 {
                            [a as u32, b as u32, (b >> 32) as u32, 0, 0, 0, 0, 0]
                        } else {
                            [a as u32, (a >> 32) as u32, 0x13579bdf, 0, 0, 0, 0, 0]
                        };
                        let mut got = 0u64;
                        for half in 0..if pair_output(op) { 2 } else { 1 } {
                            let rendered = render(&gpu, &shader(op, wide, dst, half), values);
                            assert_eq!(rendered.len(), 1);
                            assert_eq!(rendered[0].len(), 4);
                            let word = u32::from_le_bytes(rendered[0][..4].try_into().unwrap());
                            got |= u64::from(word) << (half * 32);
                        }
                        let matches = match class {
                            32 => (got & 0x7f800000) == 0x7f800000 && (got & 0x007fffff) != 0,
                            64 => {
                                (got & 0x7ff0000000000000) == 0x7ff0000000000000
                                    && (got & 0x000fffffffffffff) != 0
                            }
                            _ => got == want,
                        };
                        assert!(
                            matches,
                            "op={op} wide={wide} dst={dst} a={a:016x} b={b:016x} got={got:016x} want={want:016x} class={class}"
                        );
                    }
                }
            }
        }
        assert_eq!(forms, 29);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Append to crates/metal/tests/native/vop3_mad_sad_graphics.rs.
// Inherits that file's native feature gate; no extra crate dependencies.
// Public RDNA2 ISA §§6.4,12.7,12.10,12.11; original static answers.
// Planned: 104 one-pixel R32Uint readbacks and 11 compile-only negatives.
// No build or GPU run was performed while authoring this sidecar.
mod fused_packed_graphics {
    use super::*;
    // family, encoded opcode, canonical opcode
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
    const DESTINATIONS: [u32; 4] = [8, 9, 10, 255];
    fn implicit(op: u32) -> bool {
        matches!(op, 262 | 269 | 299 | 310 | 316)
    }
    fn half(op: u32) -> bool {
        matches!(op, 310 | 311 | 312 | 843)
    }
    fn shader(form: (u32, u32, u32), dst: u32, k: u32, initial: Option<u32>) -> Vec<u8> {
        let (family, encoded, op) = form;
        // Reuse the existing uniform-to-v8/v9/v10 prefix and export suffix.
        let mut ps = pixel(331, dst, [264, 265, 266], None, false);
        let words = match family {
            2 => {
                let mut words = vec![encoded << 25 | dst << 17 | 9 << 9 | 264];
                if matches!(op, 300 | 301 | 311 | 312) {
                    words.push(k);
                }
                words
            }
            3 => vec![
                0xd4000000 | encoded << 16 | dst,
                264 | 265 << 9 | (if implicit(op) { 128 } else { 266 }) << 18,
            ],
            4 => vec![
                0xcc004000 | encoded << 16 | dst,
                0x1a000000 | 264 | 265 << 9,
            ],
            _ => unreachable!(),
        };
        ps.splice(16..24, words.into_iter().flat_map(u32::to_le_bytes));
        if let Some(value) = initial {
            // Only v255 needs initialization; aliases retain their uniform value.
            assert_eq!(dst, 255);
            ps.splice(
                16..16,
                [0x7ffe02ff, value].into_iter().flat_map(u32::to_le_bytes),
            );
        }
        ps
    }
    // Inputs v8,v9,v10, initial v255, literal, answers for dst8/9/10/255.
    // All answers are finite exact words, so comparisons include every bit.
    type Row = ([u32; 3], u32, u32, [u32; 4]);
    fn row(op: u32) -> Row {
        match op {
            262 | 299 => (
                [0x40000000, 0x40400000, 0x40800000],
                0x40a00000,
                0,
                [0x41000000, 0x41100000, 0x41200000, 0x41300000],
            ), // 6 + 2/3/4/5
            320 | 331 => (
                [0x40000000, 0x40400000, 0x40800000],
                0x40a00000,
                0,
                [0x41200000; 4],
            ),
            300 => (
                [0x40000000, 0x40400000, 0x40800000],
                0x40a00000,
                0x40a00000,
                [0x41500000; 4],
            ), // 2*5+3
            301 => (
                [0x40000000, 0x40400000, 0x40800000],
                0x40a00000,
                0x40a00000,
                [0x41300000; 4],
            ), // 2*3+5
            269 => (
                [0x01010101, 0x02020202, 3],
                4,
                0,
                [0x01010109, 0x0202020a, 11, 12],
            ),
            310 => (
                [0xaaaa4000, 0xbbbb4200, 0xcccc4400],
                0xdddd4500,
                0,
                [0xaaaa4800, 0xbbbb4880, 0xcccc4900, 0xdddd4980],
            ),
            843 => (
                [0xaaaa4000, 0xbbbb4200, 0xcccc4400],
                0xdddd4500,
                0,
                [0xaaaa4900, 0xbbbb4900, 0xcccc4900, 0xdddd4900],
            ),
            311 => (
                [0xaaaa4000, 0xbbbb4200, 0xcccc4400],
                0xdddd4500,
                0x4500,
                [0xaaaa4a80, 0xbbbb4a80, 0xcccc4a80, 0xdddd4a80],
            ),
            312 => (
                [0xaaaa4000, 0xbbbb4200, 0xcccc4400],
                0xdddd4500,
                0x4500,
                [0xaaaa4980, 0xbbbb4980, 0xcccc4980, 0xdddd4980],
            ),
            316 => (
                [0x40003c00, 0x42004000, 0x44004200],
                0x45004400,
                0,
                [0x48004200, 0x48804400, 0x49004500, 0x49804600],
            ),
            1015 => (
                [0x40003c00, 0x42004000, 0x44004200],
                0x45004400,
                0,
                [0x45004200; 4],
            ),
            1016 => (
                [0x40003c00, 0x42004000, 0x44004200],
                0x45004400,
                0,
                [0x46004000; 4],
            ),
            1017 => (
                [0x40003c00, 0x42004000, 0x44004200],
                0x45004400,
                0,
                [0x40003c00; 4],
            ),
            1018 => (
                [0x40003c00, 0x42004000, 0x44004200],
                0x45004400,
                0,
                [0x42004000; 4],
            ),
            _ => unreachable!(),
        }
    }
    fn readback(gpu: &NativeCompute, form: (u32, u32, u32), dst: u32, row: Row, index: usize) {
        let ([a, b, c], initial, k, answers) = row;
        let ps = shader(form, dst, k, (dst == 255).then_some(initial));
        assert_eq!(
            render(gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]),
            vec![answers[index].to_le_bytes().to_vec()],
            "form={form:?} dst={dst} inputs={a:08x}/{b:08x}/{c:08x} literal={k:08x}"
        );
    }
    #[test]
    fn all_forms_aliases_literals_and_fused_rounding_pixels() {
        assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
        assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
        let gpu = NativeCompute::new().unwrap();
        let mut count = 0;
        for &form in FORMS {
            for (i, dst) in DESTINATIONS.into_iter().enumerate() {
                readback(&gpu, form, dst, row(form.2), i);
                count += 1;
            }
        }
        // Half double-rounding trap: 1.5*(1366/2048)+2^-24 lies just above
        // the midpoint between 1 and 1+2^-10. FP32 FMA followed by half
        // conversion would produce 1, rather than the required 0x3c01.
        let trap = (
            [0xaaaa3e00, 0xbbbb3956, 0xcccc0001],
            0xdddd0001,
            0,
            [0xaaaa3c01, 0xbbbb3c01, 0xcccc3c01, 0xdddd3c01],
        );
        for (i, dst) in DESTINATIONS.into_iter().enumerate() {
            readback(&gpu, (3, 843, 843), dst, trap, i);
            count += 1;
        }
        for form in [(2, 54, 310), (3, 310, 310)] {
            for (i, dst) in [(2, 10), (3, 255)] {
                readback(&gpu, form, dst, trap, i);
                count += 1;
            }
        }
        // Literal DWORD high16 ignored for both required-literal half forms.
        for form in [(2, 55, 311), (2, 56, 312)] {
            let mut dirty = row(form.2);
            dirty.2 |= 0xa5a50000;
            for (i, dst) in DESTINATIONS.into_iter().enumerate() {
                readback(&gpu, form, dst, dirty, i);
                count += 1;
            }
        }
        // Exact FP32 fused cancellation: (1+2^-23)*(1-2^-23)-1 = -2^-46.
        let cancel = (
            [0x3f800001, 0x3f7ffffe, 0xbf800000],
            0x13579bdf,
            0,
            [0xa8800000; 4],
        );
        for (i, dst) in DESTINATIONS.into_iter().enumerate() {
            readback(&gpu, (3, 331, 331), dst, cancel, i);
            count += 1;
        }
        // Legacy 0*infinity is zero, then the captured accumulator is added.
        let legacy = (
            [0, 0x7f800000, 0x3f800000],
            0x40000000,
            0,
            [0, 0x7f800000, 0x3f800000, 0x40000000],
        );
        for form in [(2, 6, 262), (3, 262, 262)] {
            for (i, dst) in DESTINATIONS.into_iter().enumerate() {
                readback(&gpu, form, dst, legacy, i);
                count += 1;
            }
        }
        assert_eq!(count, 104, "planned one-pixel readbacks");
    }
    #[test]
    fn undefined_implicit_accumulators_and_retained_halves_rejected() {
        // No GPU creation or rendering: v255 is deliberately never defined.
        // Eight implicit-accumulator forms plus three other scalar half forms.
        let mut count = 0;
        for &form in FORMS {
            if !implicit(form.2) && !half(form.2) {
                continue;
            }
            let ps = shader(form, 255, row(form.2).2, None);
            let mut types = GraphicsPipelineTypes::default();
            types.colors[0] = GraphicsExportType::Uint;
            assert!(
                compile_graphics_pipeline_typed(Architecture::Gfx1030, VS, &ps, types).is_err(),
                "undefined accumulator/retained high must fail: {form:?}"
            );
            count += 1;
        }
        assert_eq!(count, 11);
    }
}

mod final_packed_graphics {
    use super::*;
    const ANSWERS: &[(u32, u32, u32, u32, u32)] = &[
        (258, 0x3c003c00, 0x40004000, 0x3f800000, 0x40a00000),
        (1019, 0x3c003c00, 0x40004000, 0xbf800000, 0x40400000),
        (1019, 0xbc003c00, 0x3c003c00, 0x3f800000, 0x3f800000),
        (1014, 0x3c003c00, 0x40004000, 0xbc003c00, 0x3c004200),
        (1014, 0xbe003e00, 0x39563956, 0x80010001, 0xbc013c01),
        (1032, 0x3f800001, 0x3f7ffffe, 0xbf800000, 0xa8800000),
        (1033, 0x3f801000, 0x3f800000, 0x33800000, 0x33803c01),
        (1034, 0x3f801000, 0x3f800000, 0x33800000, 0x3c010000),
        (1033, 0x3f801000, 0x3f800000, 0, 0x00003c00),
        (1034, 0x3f801000, 0x3f800000, 0, 0x3c000000),
        (351, 0x3f000000, 0xc0000000, 0x3f800000, 0xbf000000),
        (351, 0x12345678, 0, 0, 0xffc00000),
        (351, 0, 0x80000000, 0x3f800000, 0xff800000),
        (351, 0, 0x7f800000, 0x3f800000, 0),
        (351, 0, 0x7f800001, 0xff800123, 0xffc00123),
        (863, 0xdead3800, 0xc000, 0x12343c00, 0x1234b800),
        (863, 0, 0, 0xabcd0000, 0xabcdfe00),
        (863, 0, 0x7c01, 0x1234fc03, 0x1234fe03),
    ];
    #[test]
    fn packed_mixed_fixup_and_reciprocal_pixels() {
        assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
        assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
        let gpu = NativeCompute::new().unwrap();
        for &(op, a, b, c, want) in ANSWERS {
            for d in [8, 9, 10, 255] {
                if op == 258 && d != 10 {
                    continue;
                }
                let mut ps = pixel(331, d, [264, 265, 266], None, false);
                let words = if op == 258 {
                    vec![2 << 25 | d << 17 | 9 << 9 | 264]
                } else if op >= 1000 {
                    vec![
                        0xcc000000 | (op - 1000) << 16 | d | if op < 1032 { 0x4000 } else { 0 },
                        264 | 265 << 9 | 266 << 18 | if op < 1032 { 0x18000000 } else { 0 },
                    ]
                } else {
                    vec![0xd4000000 | op << 16 | d, 264 | 265 << 9 | 266 << 18]
                };
                ps.splice(16..24, words.into_iter().flat_map(u32::to_le_bytes));
                if d == 255 {
                    ps.splice(
                        16..16,
                        [0x7ffe02ff, 0x1234abcd]
                            .into_iter()
                            .flat_map(u32::to_le_bytes),
                    );
                }
                let old = match d {
                    8 => a,
                    9 => b,
                    10 => c,
                    _ => 0x1234abcd,
                };
                let expected = if matches!(op, 863 | 1033) {
                    want & 65535 | old & 0xffff0000
                } else if op == 1034 {
                    want & 0xffff0000 | old & 65535
                } else {
                    want
                };
                assert_eq!(
                    render(&gpu, &ps, [a, b, c, 0, 0, 0, 0, 0]),
                    vec![expected.to_le_bytes().to_vec()],
                    "op={op} d={d}"
                );
            }
        }
        for wide in [false, true] {
            for (a, want) in [
                (0, 0x7f800000u32),
                (0x80000000, 0xff800000),
                (0x40000000, 0x3f000000),
            ] {
                let mut ps = pixel(331, 8, [264, 265, 266], None, false);
                let w = if wide {
                    vec![0xd5ab0008, 264 | 128 << 9 | 128 << 18]
                } else {
                    vec![0x7e105708]
                };
                ps.splice(16..24, w.into_iter().flat_map(u32::to_le_bytes));
                assert_eq!(
                    render(&gpu, &ps, [a, 0, 0, 0, 0, 0, 0, 0]),
                    vec![want.to_le_bytes().to_vec()]
                );
            }
        }
    }
    #[test]
    fn fp64_unary_pixels() {
        let gpu = NativeCompute::new().unwrap();
        for (op, input, want) in [
            (431, 0x4000000000000000u64, 0x3fe0000000000000u64),
            (433, 0x4010000000000000, 0x3fe0000000000000),
            (436, 0x4010000000000000, 0x4000000000000000),
            (431, 0, 0x7ff0000000000000),
            (436, 0x8000000000000000, 0x8000000000000000),
        ] {
            for wide in [false, true] {
                for d in [8, 9, 254] {
                    for high in [false, true] {
                        let mut ps = pixel(331, d + u32::from(high), [264, 265, 266], None, false);
                        let w = if wide {
                            vec![0xd4000000 | op << 16 | d, 264 | 128 << 9 | 128 << 18]
                        } else {
                            vec![0x7e000000 | d << 17 | (op - 384) << 9 | 264]
                        };
                        ps.splice(16..24, w.into_iter().flat_map(u32::to_le_bytes));
                        let expected = (want >> if high { 32 } else { 0 }) as u32;
                        assert_eq!(
                            render(
                                &gpu,
                                &ps,
                                [input as u32, (input >> 32) as u32, 0, 0, 0, 0, 0, 0]
                            ),
                            vec![expected.to_le_bytes().to_vec()],
                            "op={op} wide={wide} d={d} high={high}"
                        );
                    }
                }
            }
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Append this module to tests/native/vop3_mad_sad_graphics.rs.
// Original literal answers: public RDNA2 ISA section 12.12, IEEE binary64 RNE,
// gradual underflow and the parent's canonical arithmetic-NaN contract.
// No reference interpreter or production arithmetic generates expected pixels.
// Seven VOP3 forms only; unary forms are already covered by the parent.
mod final_fp64_graphics {
    use super::render;
    use xenora_metal::NativeCompute;

    const DESTINATIONS: [u32; 7] = [8, 9, 10, 11, 12, 13, 254];
    type Case = ([u64; 3], u64);

    fn pixel(op: u32, dst: u32, part: u32) -> Vec<u8> {
        assert!(part < 2 && dst <= 254);
        // v20=0, then bit-preserving OR carriers from s24..s29 to v8..v13.
        // In particular, never use a floating add to transport NaN payloads.
        let mut words = vec![0x7e280280u32];
        for i in 0..6u32 {
            words.push((37 << 25) | ((8 + i) << 17) | (20 << 9) | (24 + i));
        }
        // VOP3 selectors include the VGPR bank offset (256).
        // LDEXP reads just v10 as signed i32; the poisoned v11 is not its high word.
        let src2 = if matches!(op, 332 | 352) { 268 } else { 128 };
        words.extend([
            0xd4000000 | (op << 16) | dst,
            264 | (266 << 9) | (src2 << 18),
            0xf800180f,
            (dst + part) * 0x01010101,
            0xbf810000,
        ]);
        words.into_iter().flat_map(u32::to_le_bytes).collect()
    }

    fn check(op: u32, cases: &[Case]) {
        let gpu = NativeCompute::new().unwrap();
        for &(args, expected) in cases {
            let uniforms = [
                args[0] as u32,
                (args[0] >> 32) as u32,
                args[1] as u32,
                (args[1] >> 32) as u32,
                args[2] as u32,
                (args[2] >> 32) as u32,
                0,
                0,
            ];
            for dst in DESTINATIONS {
                // Each render reinitializes all six inputs and independently
                // captures one word. No second instruction consumes a partly
                // overwritten pair, including odd aliases and v254:v255.
                for part in 0..2u32 {
                    let want = (expected >> (32 * part)) as u32;
                    let ps = pixel(op, dst, part);
                    assert_eq!(
                        render(&gpu, &ps, uniforms),
                        vec![want.to_le_bytes().to_vec()],
                        "fp64 op={op} dst={dst} part={part} args={args:016x?} expected={expected:016x}",
                    );
                }
            }
        }
    }

    #[test]
    fn fma_fused_cancellation_overflow_ties_and_nan_pixels() {
        check(
            332,
            &[
                // (1+2^-52)*(1-2^-52)-1 = -2^-104; separate mul/add loses it.
                (
                    [0x3ff0000000000001, 0x3feffffffffffffe, 0xbff0000000000000],
                    0xb970000000000000,
                ),
                // 2*MAX-MAX = MAX, although separately rounded multiplication overflows.
                (
                    [0x7fefffffffffffff, 0x4000000000000000, 0xffefffffffffffff],
                    0x7fefffffffffffff,
                ),
                // In units of minimum subnormal: 1*0.5+1 = 1.5 -> even 2.
                ([1, 0x3fe0000000000000, 1], 2),
                // An extremely distant product must not corrupt the addend.
                ([1, 1, 0x3ff0000000000001], 0x3ff0000000000001),
                (
                    [0x8000000000000000, 0x3ff0000000000000, 0x8000000000000000],
                    0x8000000000000000,
                ),
                ([0x8000000000000000, 0x3ff0000000000000, 0], 0),
                (
                    [0x7ff0000000000000, 0x3ff0000000000000, 0xfff0000000000000],
                    0x7ff8000000000000,
                ),
                (
                    [0, 0x7ff0000000000000, 0x3ff0000000000000],
                    0x7ff8000000000000,
                ),
                (
                    [0x7ff0000000000042, 0x3ff0000000000000, 0],
                    0x7ff8000000000000,
                ),
            ],
        );
    }

    #[test]
    fn div_fixup_nan_priority_payloads_sign_and_special_pixels() {
        check(
            352,
            &[
                // Quotient magnitude unchanged, sign comes solely from denominator XOR numerator.
                (
                    [0x3ff0000012345678, 0xbff0000000000000, 0x3ff0000000000000],
                    0xbff0000012345678,
                ),
                // Numerator NaN wins; otherwise denominator NaN wins. Quiet in place.
                (
                    [0, 0x7ff0000000000041, 0xfff0000000000042],
                    0xfff8000000000042,
                ),
                (
                    [0, 0x7ff0000000000041, 0x3ff0000000000000],
                    0x7ff8000000000041,
                ),
                ([0, 0x8000000000000000, 0], 0xfff8000000000000),
                (
                    [0, 0xfff0000000000000, 0x7ff0000000000000],
                    0xfff8000000000000,
                ),
                (
                    [0, 0x8000000000000000, 0x3ff0000000000000],
                    0xfff0000000000000,
                ),
                (
                    [1, 0xfff0000000000000, 0x3ff0000000000000],
                    0x8000000000000000,
                ),
                ([1, 0xbff0000000000000, 0], 0x8000000000000000),
            ],
        );
    }

    #[test]
    fn add_even_odd_midpoints_signed_zero_and_overflow_pixels() {
        check(
            356,
            &[
                // At 1, spacing is 2^-52; 2^-53 is precisely half an ULP.
                (
                    [0x3ff0000000000000, 0x3ca0000000000000, 0],
                    0x3ff0000000000000,
                ),
                (
                    [0x3ff0000000000001, 0x3ca0000000000000, 0],
                    0x3ff0000000000002,
                ),
                ([0x3ff0000000000000, 0xbff0000000000000, 0], 0),
                (
                    [0x8000000000000000, 0x8000000000000000, 0],
                    0x8000000000000000,
                ),
                ([0x8000000000000000, 0, 0], 0),
                ([1, 1, 0], 2),
                (
                    [0x0010000000000000, 0x8000000000000001, 0],
                    0x000fffffffffffff,
                ),
                (
                    [0x7fefffffffffffff, 0x7fefffffffffffff, 0],
                    0x7ff0000000000000,
                ),
                (
                    [0x7ff0000000000000, 0xfff0000000000000, 0],
                    0x7ff8000000000000,
                ),
            ],
        );
    }

    #[test]
    fn mul_low_product_bits_subnormal_ties_and_invalid_pixels() {
        check(
            357,
            &[
                // (1+2^-52)^2 = 1+2^-51+2^-104 -> 1+2^-51.
                (
                    [0x3ff0000000000001, 0x3ff0000000000001, 0],
                    0x3ff0000000000002,
                ),
                ([1, 0x3fe0000000000000, 0], 0),
                ([3, 0x3fe0000000000000, 0], 2),
                ([5, 0x3fe0000000000000, 0], 2),
                (
                    [0x8000000000000001, 0x3fe0000000000000, 0],
                    0x8000000000000000,
                ),
                ([0x8000000000000000, 0xbff0000000000000, 0], 0),
                (
                    [0x7fefffffffffffff, 0x4000000000000000, 0],
                    0x7ff0000000000000,
                ),
                ([0, 0x7ff0000000000000, 0], 0x7ff8000000000000),
            ],
        );
    }

    #[test]
    fn min_numeric_qnan_payload_and_negative_zero_pixels() {
        check(
            358,
            &[
                ([0, 0x8000000000000000, 0], 0x8000000000000000),
                ([0x8000000000000000, 0, 0], 0x8000000000000000),
                (
                    [0xbff0000000000000, 0xc000000000000000, 0],
                    0xc000000000000000,
                ),
                ([1, 2, 0], 1),
                (
                    [0x7ff8000000000042, 0x3ff0000000000001, 0],
                    0x3ff0000000000001,
                ),
                // Both quiet NaNs: public conditional selects S1, retaining its payload/sign.
                (
                    [0x7ff8000000000042, 0xfff8000000000043, 0],
                    0xfff8000000000043,
                ),
            ],
        );
    }

    #[test]
    fn max_numeric_qnan_payload_and_positive_zero_pixels() {
        check(
            359,
            &[
                ([0x8000000000000000, 0, 0], 0),
                ([0, 0x8000000000000000, 0], 0),
                (
                    [0xbff0000000000000, 0xc000000000000000, 0],
                    0xbff0000000000000,
                ),
                ([1, 2, 0], 2),
                (
                    [0x3ff0000000000001, 0xfff8000000000042, 0],
                    0x3ff0000000000001,
                ),
                (
                    [0x7ff8000000000042, 0xfff8000000000043, 0],
                    0xfff8000000000043,
                ),
            ],
        );
    }

    #[test]
    fn ldexp_scalar_count_subnormal_ties_extreme_counts_and_nan_pixels() {
        // High half of args[1] is poison: only its low32 is the signed count.
        // args[2] is unused but initialized so every requested destination alias is defined.
        check(
            360,
            &[
                (
                    [0x3ff0000000000001, 0xa5a55a5a00000001, 0x123456789abcdef0],
                    0x4000000000000001,
                ),
                ([1, 0xa5a55a5a00000034, 0], 0x0010000000000000),
                (
                    [0x0010000000000000, 0xa5a55a5affffffff, 0],
                    0x0008000000000000,
                ),
                // 2^-1022 * 2^-53 = half of minsub, even rounds to zero.
                ([0x0010000000000000, 0xa5a55a5affffffcb, 0], 0),
                ([0x0010000000000001, 0xa5a55a5affffffcb, 0], 1),
                ([3, 0xa5a55a5affffffff, 0], 2),
                ([5, 0xa5a55a5affffffff, 0], 2),
                (
                    [0x8000000000000001, 0xa5a55a5affffffff, 0],
                    0x8000000000000000,
                ),
                (
                    [0x7fefffffffffffff, 0xa5a55a5a00000001, 0],
                    0x7ff0000000000000,
                ),
                ([1, 0xa5a55a5a7fffffff, 0], 0x7ff0000000000000),
                (
                    [0xbff0000000000000, 0xa5a55a5a80000000, 0],
                    0x8000000000000000,
                ),
                (
                    [0x7ff0000000000042, 0xa5a55a5a00000001, 0],
                    0x7ff8000000000042,
                ),
                (
                    [0xfff8000000000042, 0xa5a55a5affffffff, 0],
                    0xfff8000000000042,
                ),
            ],
        );
    }
}
