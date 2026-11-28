// SPDX-License-Identifier: GPL-3.0-or-later
fn program(
    op: u32,
    args: [u64; 3],
    numerator: bool,
    mask: Option<u32>,
    dst: u32,
    output: u32,
) -> Vec<u8> {
    let mut words = Vec::new();
    for (i, bits) in args.into_iter().enumerate() {
        for part in 0..2 {
            words.extend([
                0x7e0002ff | (1 + i as u32 * 2 + part) << 17,
                (bits >> (part * 32)) as u32,
            ]);
        }
    }
    if let Some(mask) = mask {
        words.extend([0xbeea03ff, mask]);
    }
    let scale = op <= 366;
    let a = if scale {
        if numerator { 261 } else { 259 }
    } else {
        257
    };
    words.extend([
        0xd4000000 | op << 16 | if scale { 106 << 8 } else { 0 } | dst,
        a | 259 << 9 | 261 << 18,
    ]);
    let store = if output == 2 {
        words.push(0x7e12026a);
        9
    } else {
        dst + output
    };
    words.extend([0xe0702000, 0x80010000 | store << 8, 0xbbfd0000, 0xbf810000]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
fn four_forms_compile_overlaps_and_check_mask_initialization() {
    for op in 365..=368 {
        for dst in [3, 4, 5, 10] {
            let code = program(op, [1; 3], false, Some(0xaaaaaaaa), dst, 0);
            let compiled =
                xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).unwrap();
            assert!(compiled.msl.contains("xenora_division("));
            if op <= 366 {
                assert!(compiled.ir.contains("wave.mask"));
            }
        }
        let code = program(op, [1; 3], false, None, 10, 0);
        assert_eq!(
            xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).is_ok(),
            op <= 366
        );
        assert!(
            xenora_shader::compile(
                xenora_shader::Architecture::Gfx1030,
                &program(op, [1; 3], false, Some(0), 0, 0)
            )
            .is_err()
        );
    }
}

// Runtime numerator is one input word (the high word for FP64). SCALE produces
// a nonuniform VCC mask consumed by FMAS without any scalar reinitialization.
fn linked(single: bool, output: u32) -> Vec<u8> {
    let mut w = Vec::new();
    let one = if single {
        0x3f800000u64
    } else {
        0x3ff0000000000000
    };
    for (r, bits) in [
        (1u32, one as u32),
        (2, (one >> 32) as u32),
        (3, one as u32),
        (4, (one >> 32) as u32),
        (5, 0),
        (6, 0),
        (9, 0),
    ] {
        w.extend([0x7e0002ff | r << 17, bits]);
    }
    w.extend([
        0xe0302000,
        0x80000000 | (if single { 5 } else { 6 }) << 8,
        0xbf8c3f70,
    ]);
    w.extend([
        0xd4006a07 | (if single { 365 } else { 366 }) << 16,
        259 | 259 << 9 | 261 << 18,
        0xd400000a | (if single { 367 } else { 368 }) << 16,
        257 | 257 << 9 | 265 << 18,
    ]);
    // c is v9 for FP32; FP64 needs initialized v9:v10 before the FMAS.
    if !single {
        // Insert v10=0 before SCALE/FMAs; FMAS aliases this old addend high word.
        w.splice(17..17, [0x7e140280]);
    }
    let store = if output == 2 {
        w.push(0x7e18026a);
        12
    } else {
        10 + output
    };
    w.extend([0xe0702000, 0x80010000 | store << 8, 0xbbfd0000, 0xbf810000]);
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
fn runtime_scale_masks_are_admitted_in_both_wave_sizes() {
    for single in [false, true] {
        for size in [
            xenora_shader::WaveSize::Wave32,
            xenora_shader::WaveSize::Wave64,
        ] {
            let compiled = xenora_shader::compile_with_wave_config(
                xenora_shader::Architecture::Gfx1030,
                &linked(single, 0),
                xenora_shader::WaveConfig {
                    size,
                    launch: xenora_shader::WaveLaunch::FullWavesRequired,
                },
            )
            .unwrap();
            assert!(compiled.ir.contains("wave.mask"));
        }
    }
}

#[test]
fn graphics_division_is_explicitly_rejected() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    for op in 365..=368 {
        let compute = program(op, [1; 3], false, Some(0), 10, 0);
        // Keep initialized registers and division, replace memory tail with export.
        let mut ps = compute[..64].to_vec();
        ps.extend(
            [0xf800180fu32, 0x0a0a0a0a, 0xbf810000]
                .into_iter()
                .flat_map(u32::to_le_bytes),
        );
        assert!(
            xenora_shader::compile_graphics_pipeline(xenora_shader::Architecture::Gfx1030, vs, &ps)
                .is_err()
        );
    }
}
