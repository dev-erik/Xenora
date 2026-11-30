// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, BvhConfig, BvhLane, compile_bvh};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn code(wide: bool, dst: u32) -> Vec<u8> {
    bytes(&[
        if wide { 0xf19c9f01 } else { 0xf1989f01 },
        2 | (dst << 8),
        0xbf8c3f70,
        0xbf810000,
    ])
}
fn config() -> BvhConfig {
    BvhConfig {
        lane_count: 32,
        arena_bytes: 128,
        readback: [16, 17, 18, 19],
    }
}
const DESC: [u32; 4] = [0, 0x80000000, 0xffffffff, 0x800003ff];
fn arena() -> Vec<u8> {
    let mut w = [0; 32];
    for c in 0..4 {
        w[c] = 0x15 + (c as u32) * 16;
        for a in 0..3 {
            w[4 + c * 6 + a] = ((1 + c * 2) as f32).to_bits();
            w[7 + c * 6 + a] = ((2 + c * 2) as f32).to_bits();
        }
    }
    bytes(&w)
}
fn lanes(wide: bool) -> Vec<BvhLane> {
    let mut w = [0; 12];
    w[0] = 5;
    let b = usize::from(wide);
    w[1 + b] = 32f32.to_bits();
    w[5 + b..11 + b].fill(1f32.to_bits());
    vec![BvhLane { words: w }; 32]
}
#[test]
fn raw_inputs_and_prefix_are_preserved() {
    for wide in [false, true] {
        let s = compile_bvh(Gfx1030, &code(wide, 16), config()).unwrap();
        let a = arena();
        let l = lanes(wide);
        let p = s.pack_input(&DESC, &a, &l).unwrap();
        assert_eq!(p.len(), 548);
        assert_eq!(&p[..4], &DESC);
        assert_eq!(&p[36..48], &l[0].words);
        assert!(s.read_output(&DESC, &a, &l, &p).is_ok());
        let mut bad = p;
        bad[35] ^= 1;
        assert!(s.read_output(&DESC, &a, &l, &bad).is_err());
    }
}
#[test]
fn rejects_bounds_descriptor_and_last_lane_numeric_failures() {
    let s = compile_bvh(Gfx1030, &code(true, 16), config()).unwrap();
    let a = arena();
    let l = lanes(true);
    for slot in 0..4 {
        let mut d = DESC;
        d[slot] ^= 1;
        assert!(s.validate_input(&d, &a, &l).is_err());
    }
    assert!(s.validate_input(&DESC, &a[..127], &l).is_err());
    for (index, value) in [
        (0, 13),
        (1, 1),
        (2, 0),
        (3, 65f32.to_bits()),
        (6, 2f32.to_bits()),
        (9, (-1f32).to_bits()),
    ] {
        let mut bad = l.clone();
        bad[31].words[index] = value;
        assert!(s.validate_input(&DESC, &a, &bad).is_err(), "{index}");
    }
}
#[test]
fn waits_and_aliases_obey_four_word_vm_hazards() {
    let mut c = config();
    c.readback = [2, 3, 4, 5];
    compile_bvh(Gfx1030, &code(false, 2), c).unwrap();
    for wait in [0xbf8cc07f, 0xbbfd0000, 0xbcfd0000] {
        let bad = bytes(&[0xf1989f01, 0x1002, wait, 0xbf810000]);
        assert!(compile_bvh(Gfx1030, &bad, config()).is_err());
    }
    for mov in [0x7e280310, 0x7e200280] {
        let bad = bytes(&[0xf1989f01, 0x1002, mov, 0xbf8c3f70, 0xbf810000]);
        assert!(compile_bvh(Gfx1030, &bad, config()).is_err());
    }
}
#[test]
fn rejects_tangencies_clamped_ties_invalid_nodes_and_noninteger_values() {
    let s = compile_bvh(Gfx1030, &code(false, 16), config()).unwrap();
    let l = lanes(false);
    let put = |a: &mut Vec<u8>, word: usize, bits: u32| {
        a[word * 4..word * 4 + 4].copy_from_slice(&bits.to_le_bytes())
    };
    for bits in [
        f32::NAN.to_bits(),
        f32::INFINITY.to_bits(),
        1,
        0.5f32.to_bits(),
        65f32.to_bits(),
    ] {
        let mut a = arena();
        put(&mut a, 4, bits);
        assert!(s.validate_input(&DESC, &a, &l).is_err());
    }
    let mut tangent = l.clone();
    tangent[31].words[1] = 1f32.to_bits();
    assert!(s.validate_input(&DESC, &arena(), &tangent).is_err());
    let mut ties = arena();
    for child in 0..2 {
        for axis in 0..3 {
            put(&mut ties, 4 + child * 6 + axis, (-2f32).to_bits());
            put(&mut ties, 7 + child * 6 + axis, 2f32.to_bits());
        }
    }
    assert!(s.validate_input(&DESC, &ties, &l).is_err()); // Both hit distances clamp to zero.
    for word in [0, 28, 29, 30, 31] {
        let mut a = arena();
        put(&mut a, word, u32::MAX);
        assert!(s.validate_input(&DESC, &a, &l).is_err());
    }
}
#[test]
fn complete_spans_geometry_and_other_entrypoints_reject() {
    use xenora_shader::{compile, compile_graphics};
    for n in [0, 1, 31, 33, 129] {
        let mut c = config();
        c.lane_count = n;
        assert!(compile_bvh(Gfx1030, &code(false, 16), c).is_err());
    }
    for n in [0, 64, 127, 129, 4097] {
        let mut c = config();
        c.arena_bytes = n;
        assert!(compile_bvh(Gfx1030, &code(false, 16), c).is_err());
    }
    let raw = code(false, 16);
    for n in 0..raw.len() {
        assert!(compile_bvh(Gfx1030, &raw[..n], config()).is_err());
    }
    for words in [
        vec![0xf1989f01, 0x1003, 0xbf8c3f70, 0xbf810000],
        vec![0xf1989f01, 0x11002, 0xbf8c3f70, 0xbf810000],
        vec![
            0xf1989f01, 0x1002, 0xbf8c3f70, 0xf1989f01, 0x1002, 0xbf8c3f70, 0xbf810000,
        ],
        vec![0xf1989f01, 0x1002, 0xbf8c3f70, 0xbf810000, 0xbf810000],
    ] {
        assert!(compile_bvh(Gfx1030, &bytes(&words), config()).is_err());
    }
    assert!(compile(Gfx1030, &raw).is_err());
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    assert!(compile_graphics(Gfx1030, vs, &raw).is_err());
    let s = compile_bvh(Gfx1030, &raw, config()).unwrap();
    let a = arena();
    let l = lanes(false);
    let packed = s.pack_input(&DESC, &a, &l).unwrap();
    for i in [0, 4, 35, 36, 36 + 31 * 16 + 11] {
        let mut bad = packed.clone();
        bad[i] ^= 1;
        assert!(s.read_output(&DESC, &a, &l, &bad).is_err());
    }
    for n in [0, 547, 549] {
        assert!(s.read_output(&DESC, &a, &l, &vec![0; n]).is_err());
    }
}
#[test]
fn admission_uses_prequery_moves_and_readback_can_follow_postquery_moves() {
    // Restore extent from original v13 for BVH64, then overwrite v13 with an exact inverse.
    let mut w = vec![0x7e08030d, 0x7e1a02ff, 1f32.to_bits()];
    w.extend([0xf19c9f01, 0x1002, 0xbf8c3f70, 0x7ffe0310, 0xbf810000]);
    let mut c = config();
    c.readback = [255, 17, 18, 19];
    let s = compile_bvh(Gfx1030, &bytes(&w), c).unwrap();
    let mut l = lanes(true);
    for lane in &mut l {
        lane.words[2] = f32::NAN.to_bits();
        lane.words[11] = 32f32.to_bits();
    }
    s.validate_input(&DESC, &arena(), &l).unwrap();
    l[31].words[11] = 0;
    assert!(s.validate_input(&DESC, &arena(), &l).is_err());
}
