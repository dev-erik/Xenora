// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, ImageLodClamp, ImageLodConfig, compile_image_lod};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn config() -> ImageLodConfig {
    ImageLodConfig {
        exponent: 2,
        clamp: ImageLodClamp::ZeroToSix,
        readback: [16, 17, 16, 17],
    }
}
fn code() -> Vec<u8> {
    bytes(&[0xf1800308, 0x00401002, 0xbf8c3f70, 0xbf810000])
}
#[test]
fn admitted_domain_immutable_config_and_texture_shape() {
    for exponent in -2..=4 {
        for clamp in [
            ImageLodClamp::ZeroToSix,
            ImageLodClamp::ZeroToTwo,
            ImageLodClamp::OneToThree,
        ] {
            let mut c = config();
            c.exponent = exponent;
            c.clamp = clamp;
            let p = compile_image_lod(Gfx1030, &code(), c).unwrap();
            c.exponent = 99;
            assert_eq!(p.config().exponent, exponent);
            assert!(p.validate_texture(&vec![u32::MAX; 5461]).is_ok());
            for n in [0, 5460, 5462] {
                assert!(p.validate_texture(&vec![0; n]).is_err());
            }
        }
    }
    for exponent in [-128, -3, 5, 127] {
        let mut c = config();
        c.exponent = exponent;
        assert!(compile_image_lod(Gfx1030, &code(), c).is_err());
    }
}
#[test]
fn vm_pending_reads_overwrites_and_end_reject() {
    for wait in [0xbf8cc07f, 0xbbfd0000, 0xbcfd0000, 0xbf800000] {
        assert!(
            compile_image_lod(
                Gfx1030,
                &bytes(&[0xf1800308, 0x00401002, wait, 0xbf810000]),
                config()
            )
            .is_err()
        );
    }
    for mov in [0x7e280310, 0x7e280311, 0x7e200280, 0x7e220280] {
        assert!(
            compile_image_lod(
                Gfx1030,
                &bytes(&[0xf1800308, 0x00401002, mov, 0xbf8c3f70, 0xbf810000]),
                config()
            )
            .is_err()
        );
    }
}
#[test]
fn alias_capture_and_upper_register_copies() {
    for dst in [2u32, 3, 16, 253, 254] {
        let mut c = config();
        c.readback = [dst as u8, (dst + 1) as u8, dst as u8, (dst + 1) as u8];
        compile_image_lod(
            Gfx1030,
            &bytes(&[0xf1800308, 0x00400002 | (dst << 8), 0xbf8c3f70, 0xbf810000]),
            c,
        )
        .unwrap();
    }
    // Copy coordinates to v254:v255; query aliases both.
    let mut c = config();
    c.readback = [254, 255, 254, 255];
    compile_image_lod(
        Gfx1030,
        &bytes(&[
            0x7ffc0302, 0x7ffe0303, 0xf1800308, 0x0040fefe, 0xbf8c3f70, 0xbf810000,
        ]),
        c,
    )
    .unwrap();
}
#[test]
fn reject_wrong_coordinates_bindings_streams_and_readback() {
    for w in [
        vec![0x7e040280, 0xf1800308, 0x00401002, 0xbf8c3f70, 0xbf810000],
        vec![0xf1800308, 0x00401003, 0xbf8c3f70, 0xbf810000],
        vec![0xf1800308, 0x00421002, 0xbf8c3f70, 0xbf810000],
        vec![0xf1800308, 0x00601002, 0xbf8c3f70, 0xbf810000],
        vec![
            0xf1800308, 0x00401002, 0xbf8c3f70, 0xf1800308, 0x00401402, 0xbf8c3f70, 0xbf810000,
        ],
        vec![0xbf810000],
        vec![0xf1800308, 0x00401002, 0xbf8c3f70, 0xbf810000, 0xbf810000],
    ] {
        assert!(compile_image_lod(Gfx1030, &bytes(&w), config()).is_err());
    }
    for n in 0..code().len() {
        assert!(compile_image_lod(Gfx1030, &code()[..n], config()).is_err());
    }
    for r in [0, 1, 2, 3, 18, 255] {
        let mut c = config();
        c.readback[3] = r;
        assert!(compile_image_lod(Gfx1030, &code(), c).is_err());
    }
}
#[test]
fn ordinary_paths_reject_even_unreachable_query() {
    use xenora_shader::{compile, compile_graphics};
    for raw in [
        code(),
        bytes(&[0xbf820002, 0xf1800308, 0x00401002, 0xbf810000]),
    ] {
        assert!(matches!(
            compile(Gfx1030, &raw),
            Err(xenora_shader::CompileError::Verify {
                reason: "IMAGE_GET_LOD requires compile_image_lod and its dedicated fragment ABI",
                ..
            })
        ));
        let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
        let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
        for result in [
            compile_graphics(Gfx1030, &raw, ps),
            compile_graphics(Gfx1030, vs, &raw),
        ] {
            let Err(xenora_shader::CompileError::GraphicsStage { error, .. }) = result else {
                panic!("expected stage verification rejection: {result:?}");
            };
            assert!(matches!(
                *error,
                xenora_shader::CompileError::Verify {
                    reason: "bounded memory frames have no graphics contract",
                    ..
                }
            ));
        }
    }
}
