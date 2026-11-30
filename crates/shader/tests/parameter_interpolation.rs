// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{
    Architecture::Gfx1030, InterpolationLane, ParameterBankMode, ParameterInterpolationConfig,
    ParameterLds, compile_parameter_interpolation,
};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn config(bank_mode: ParameterBankMode) -> ParameterInterpolationConfig {
    ParameterInterpolationConfig {
        bank_mode,
        lane_count: 32,
        readback: [4, 5, 2, 3],
    }
}
fn params() -> ParameterLds {
    ParameterLds {
        p0: [0x3c003800; 4],
        p10: [0x40003c00; 4],
        p20: [0x3c004000; 4],
    }
}
fn lanes() -> Vec<InterpolationLane> {
    vec![
        InterpolationLane {
            i_bits: 0x3e800000,
            j_bits: 0x3f000000,
            seed_bits: 0xa5a51234,
            extra_bits: 0x38003e00
        };
        32
    ]
}
fn half(op: u32, dst: u32, coord: u32, src: u32, high: bool) -> [u32; 2] {
    [
        0xd4000000 | (op << 16) | dst,
        (u32::from(high) << 8) | ((256 + coord) << 9) | (src << 18),
    ]
}
fn program() -> Vec<u8> {
    let mut w = vec![0x7e0a0302];
    w.extend(half(834, 4, 0, 128, false));
    w.extend(half(858, 5, 1, 260, false));
    w.push(0xbf810000);
    bytes(&w)
}
#[test]
fn exact_domain_packing_and_preserved_prefix() {
    let shader =
        compile_parameter_interpolation(Gfx1030, &program(), config(ParameterBankMode::Banks32))
            .unwrap();
    let p = params();
    let input = lanes();
    shader.validate_input(&p, &input).unwrap();
    let packed = shader.pack_input(&p, &input).unwrap();
    assert_eq!(packed.len(), 140);
    assert_eq!(&packed[..4], &p.p0);
    assert_eq!(&packed[4..8], &p.p10);
    assert_eq!(&packed[8..12], &p.p20);
    assert_eq!(shader.lane_count(), 32);
    assert_eq!(shader.readback(), [4, 5, 2, 3]);
    assert!(shader.read_output(&p, &packed).is_ok());
    let mut wrong = packed;
    wrong[11] ^= 1;
    assert!(shader.read_output(&p, &wrong).is_err());
}
#[test]
fn per_lane_integer_guard_rejects_off_grid_and_zero_cancellation() {
    let shader =
        compile_parameter_interpolation(Gfx1030, &program(), config(ParameterBankMode::Banks32))
            .unwrap();
    for bad in [
        0, 0x80000000, 0x7f800000, 0x7fc00000, 1, 0x3d000000, 0x3f800000, 0x3e800001,
    ] {
        let mut input = lanes();
        input[31].i_bits = bad;
        let e = shader.validate_input(&params(), &input).unwrap_err();
        assert_eq!(e.lane, Some(31));
    }
    let mut p = params();
    p.p0[0] = 0x3c00b400;
    assert!(shader.validate_input(&p, &lanes()).is_err());
    let mut p = params();
    p.p0[0] = 0x7e003800;
    shader.validate_input(&p, &lanes()).unwrap();
}
#[test]
fn bank_and_initialization_admission() {
    assert!(
        compile_parameter_interpolation(Gfx1030, &program(), config(ParameterBankMode::Banks16))
            .is_err()
    );
    let mut w = Vec::from(half(858, 5, 1, 259, false));
    w.push(0xbf810000);
    assert!(
        compile_parameter_interpolation(Gfx1030, &bytes(&w), config(ParameterBankMode::Banks32))
            .is_err()
    );
    for n in [0, 1, 31, 33, 513] {
        let mut c = config(ParameterBankMode::Banks32);
        c.lane_count = n;
        assert!(compile_parameter_interpolation(Gfx1030, &program(), c).is_err());
    }
}
#[test]
fn raw_parameter_moves_all_selectors_components_encodings() {
    for e64 in [false, true] {
        for selector in 0..3 {
            for component in 0..4 {
                let mut w = if e64 {
                    vec![0xd60200ff, (component << 6) | (selector << 9) | (128 << 18)]
                } else {
                    vec![0xc8020000 | (255 << 18) | (component << 8) | selector]
                };
                w.push(0xbf810000);
                let mut c = config(ParameterBankMode::Banks16);
                c.readback = [255, 0, 1, 2];
                let s = compile_parameter_interpolation(Gfx1030, &bytes(&w), c).unwrap();
                let p = ParameterLds {
                    p0: [0, 1, 0x7fc00001, 0xffffffff],
                    p10: [0x80000000; 4],
                    p20: [0x7f800000; 4],
                };
                let mut l = lanes();
                l[0].i_bits = 0x7fc00001;
                s.validate_input(&p, &l).unwrap();
            }
        }
    }
}
#[test]
fn independent_stages_and_aliases_in_both_half_selections() {
    for high in [false, true] {
        // Explicit packed SRC2 is v3, not P0. Destination aliases that source.
        let mut w = Vec::from(half(835, 3, 0, 259, high));
        w.push(0xbf810000);
        let mut c = config(ParameterBankMode::Banks16);
        c.readback = [3, 2, 0, 1];
        let s = compile_parameter_interpolation(Gfx1030, &bytes(&w), c).unwrap();
        s.validate_input(&params(), &lanes()).unwrap();
        let mut bad = lanes();
        bad[31].extra_bits = if high { 0x7e003e00 } else { 0x38007e00 };
        assert_eq!(
            s.validate_input(&params(), &bad).unwrap_err().lane,
            Some(31)
        );
        // P2 independent seed in v2; output aliases its explicit float SRC2.
        let mut w = Vec::from(half(858, 2, 1, 258, high));
        w.push(0xbf810000);
        let mut c = config(ParameterBankMode::Banks32);
        c.readback = [2, 3, 0, 1];
        let s = compile_parameter_interpolation(Gfx1030, &bytes(&w), c).unwrap();
        let mut l = lanes();
        for lane in &mut l {
            lane.seed_bits = 0x3e000000;
        }
        s.validate_input(&params(), &l).unwrap();
        l[31].seed_bits = 0x41100000;
        assert_eq!(s.validate_input(&params(), &l).unwrap_err().lane, Some(31));
    }
}
#[test]
fn signed_exact_domain_boundaries_and_all_lanes() {
    // P1 result is independent; exercise every coefficient/coordinate in the declared lattice.
    let mut w = Vec::from(half(834, 2, 0, 128, false));
    w.push(0xbf810000);
    let mut c = config(ParameterBankMode::Banks32);
    c.lane_count = 512;
    c.readback = [2, 3, 0, 1];
    let s = compile_parameter_interpolation(Gfx1030, &bytes(&w), c).unwrap();
    for k in -32i32..=32 {
        if k == 0 {
            continue;
        }
        for m in 1..=15 {
            let value = (k as f32) / 8.0;
            let b = value.to_bits();
            let h = (((b >> 16) & 0x8000) | ((((b >> 23) & 255) - 112) << 10) | ((b >> 13) & 1023))
                as u16;
            let mut p = params();
            p.p10[0] = u32::from(h);
            p.p0[0] = 0x3800;
            let mut l = vec![lanes()[0]; 512];
            for lane in &mut l {
                lane.i_bits = ((m as f32) / 16.0).to_bits();
            }
            assert_eq!(
                s.validate_input(&p, &l).is_ok(),
                k * m + 64 != 0,
                "k={k} m={m}"
            );
        }
    }
    let mut l = vec![lanes()[0]; 512];
    l[511].i_bits = 0;
    assert_eq!(s.validate_input(&params(), &l).unwrap_err().lane, Some(511));
    assert!(s.validate_input(&params(), &l[..511]).is_err());
}
#[test]
fn byte_program_rejects_unsupported_attributes_destinations_and_trailing_code() {
    for mut w in [
        vec![0xd7420000, 0x02020000, 0xbf810000],
        vec![0xd7420002, 0x02020001, 0xbf810000],
        vec![0xbf810000],
        vec![0xd7420002, 0x02020000],
        vec![0xd7420002, 0x02020000, 0xbf810000, 0xbf810000],
    ] {
        let mut c = config(ParameterBankMode::Banks32);
        c.readback = [2, 3, 0, 1];
        assert!(compile_parameter_interpolation(Gfx1030, &bytes(&w), c).is_err());
        w.clear();
    }
}
