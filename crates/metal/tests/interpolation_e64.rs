// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::{
    Architecture::Gfx1030, PIXEL_ENTRY_POINT, VERTEX_ENTRY_POINT, compile_graphics,
};
#[path = "../../shader/tests/support/interpolation_e64.rs"]
mod cases;
#[test]
#[ignore = "requires coordinated native Metal graphics run"]
fn mixed_and_e64_pairs_render_perspective_varyings() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let positions = [[-1., -1., 0.5, 1.], [6., -2., 1., 2.], [-1., 3., 0.5, 1.]];
    let colors = [
        [0., 0., 0., 1.],
        [128. / 255., 0., 64. / 255., 1.],
        [0., 128. / 255., 64. / 255., 1.],
    ];
    // Independent rational pixel-center weights: projective W=[1,2,1].
    // u=(2*x+1), v=2*(7-2*y); normalized weights u/(32-u),v/(32-u).
    let expected: Vec<u8> = (0..4)
        .flat_map(|y| {
            (0..4).flat_map(move |x| {
                let u = 2 * x + 1;
                let v = 2 * (7 - 2 * y);
                let d = 32 - u;
                let byte = |n| ((n + d / 2) / d) as u8;
                [byte(128 * u), byte(128 * v), byte(64 * (u + v)), 255]
            })
        })
        .collect();
    let mut count = 0;
    for (a, b) in [(true, true), (true, false), (false, true)] {
        let shader = compile_graphics(
            Gfx1030,
            include_bytes!("../../../fixtures/rdna2/x9-varying-vs.bin"),
            &cases::pixel(a, b),
        )
        .unwrap();
        for swap in [false, true] {
            let colors = if swap {
                colors.map(|[r, g, b, a]| [g, r, b, a])
            } else {
                colors
            };
            let mut expected = expected.clone();
            if swap {
                for pixel in expected.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 1);
                }
            }
            let actual = gpu
                .render_rgba8(
                    &shader.msl,
                    [VERTEX_ENTRY_POINT, PIXEL_ENTRY_POINT],
                    &positions,
                    &colors,
                    [4, 4],
                    [19, 43, 93, 251],
                )
                .unwrap();
            assert_eq!(actual, expected, "P1e64={a} P2e64={b} swap={swap}");
            count += 1;
        }
    }
    assert_eq!(count, 6);
}
