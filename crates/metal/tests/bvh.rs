// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::NativeCompute;
use xenora_shader::{Architecture::Gfx1030, BvhConfig, BvhLane, compile_bvh};
const DESC: [u32; 4] = [0, 0x80000000, 0xffffffff, 0x800003ff];
const END: u32 = 0xbf810000;
const WAIT: u32 = 0xbf8c3f70;
const POINTER: u32 = 0x12345005;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn code(wide: bool, dst: u32) -> Vec<u32> {
    vec![
        if wide { 0xf19c9f01 } else { 0xf1989f01 },
        2 | (dst << 8),
        WAIT,
        END,
    ]
}
fn gpu() -> NativeCompute {
    for name in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(name).as_deref(), Ok("1"));
    }
    NativeCompute::new().unwrap()
}
fn scene(
    wide: bool,
    n: usize,
    root: usize,
    signs: [i32; 3],
    origin: [i32; 3],
    order: [usize; 4],
) -> (Vec<u8>, Vec<BvhLane>) {
    let mut arena = vec![0x87654321; root / 4 + 32];
    let node = root / 4;
    arena[node..].fill(0);
    for (slot, rank) in order.into_iter().enumerate() {
        arena[node + slot] = POINTER + rank as u32 * 8;
        for axis in 0..3 {
            let a = origin[axis] + signs[axis] * (1 + rank as i32 * 2);
            let b = origin[axis] + signs[axis] * (2 + rank as i32 * 2);
            arena[node + 4 + slot * 6 + axis] = (a.min(b) as f32).to_bits();
            arena[node + 7 + slot * 6 + axis] = (a.max(b) as f32).to_bits();
        }
    }
    let mut q = [0; 12];
    q[0] = ((root / 64) as u32 * 8) | 5;
    let b = usize::from(wide);
    q[b + 1] = 32f32.to_bits();
    for axis in 0..3 {
        q[b + 2 + axis] = (origin[axis] as f32).to_bits();
        q[b + 5 + axis] = (signs[axis] as f32).to_bits();
        q[b + 8 + axis] = q[b + 5 + axis];
    }
    (bytes(&arena), vec![BvhLane { words: q }; n])
}
fn run(
    gpu: &NativeCompute,
    words: &[u32],
    arena: &[u8],
    lanes: &[BvhLane],
    readback: [u8; 4],
    count: &mut usize,
) -> Vec<[u32; 4]> {
    let code = bytes(words);
    let shader = compile_bvh(
        Gfx1030,
        &code,
        BvhConfig {
            lane_count: lanes.len(),
            arena_bytes: arena.len(),
            readback,
        },
    )
    .unwrap();
    let input = shader.pack_input(&DESC, arena, lanes).unwrap();
    let expected = xenora_ref::bvh::execute(
        &code,
        &DESC,
        arena,
        &lanes.iter().map(|l| l.words).collect::<Vec<_>>(),
        readback,
    )
    .unwrap();
    let actual = gpu.run_words(shader.msl(), "xenora_bvh", &input).unwrap();
    assert_eq!(actual, expected, "full packed ABI, case{}", *count);
    *count += 1;
    shader.read_output(&DESC, arena, lanes, &actual).unwrap()
}
fn known_sorted(out: &[[u32; 4]]) {
    for lane in out {
        assert_eq!(*lane, [POINTER, POINTER + 8, POINTER + 16, POINTER + 24]);
    }
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn permutations_signs_geometry_and_aliases() {
    let gpu = gpu();
    let mut count = 0;
    for wide in [false, true] {
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let order = [a, b, c, d];
                        if order
                            .iter()
                            .enumerate()
                            .any(|(i, x)| order[..i].contains(x))
                        {
                            continue;
                        }
                        let (arena, lanes) = scene(wide, 32, 0, [1; 3], [0; 3], order);
                        known_sorted(&run(
                            &gpu,
                            &code(wide, 16),
                            &arena,
                            &lanes,
                            [16, 17, 18, 19],
                            &mut count,
                        ));
                    }
                }
            }
        }
        for mask in 0..8 {
            let signs = std::array::from_fn(|a| if mask & (1 << a) == 0 { 1 } else { -1 });
            let (arena, lanes) = scene(wide, 64, 64, signs, [-11, 7, -4], [3, 1, 0, 2]);
            known_sorted(&run(
                &gpu,
                &code(wide, 16),
                &arena,
                &lanes,
                [16, 17, 18, 19],
                &mut count,
            ));
        }
        for (n, root) in [(32, 0), (64, 128), (128, 3968)] {
            let (arena, mut lanes) = scene(wide, n, root, [1; 3], [0; 3], [2, 0, 3, 1]);
            // Lane-distinct origins/extent still leave four strictly ordered hits.
            let b = usize::from(wide);
            for (i, lane) in lanes.iter_mut().enumerate() {
                lane.words[b + 1] = (16.0 + (i % 8) as f32).to_bits();
                for a in 0..3 {
                    lane.words[b + 2 + a] = (-((i % 5) as f32)).to_bits();
                }
            }
            known_sorted(&run(
                &gpu,
                &code(wide, 16),
                &arena,
                &lanes,
                [16, 17, 18, 19],
                &mut count,
            ));
        }
        for dst in (2u32..=13).chain([252]) {
            let (arena, lanes) = scene(wide, 32, 128, [1; 3], [0; 3], [3, 2, 1, 0]);
            let readback = std::array::from_fn(|j| (dst + j as u32) as u8);
            known_sorted(&run(
                &gpu,
                &code(wide, dst),
                &arena,
                &lanes,
                readback,
                &mut count,
            ));
        }
    }
    assert_eq!(count, 96);
    eprintln!("BVH permutations/signs/geometry/aliases: {count} native raw dispatches");
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn clamped_hits_misses_extent_and_moves() {
    let gpu = gpu();
    let mut count = 0;
    for wide in [false, true] {
        for case in 0..5 {
            let (mut arena, mut lanes) = scene(wide, 32, 0, [1; 3], [0; 3], [0, 1, 2, 3]);
            let b = usize::from(wide);
            let mut expected = [POINTER, POINTER + 8, POINTER + 16, POINTER + 24];
            let mut words = code(wide, 16);
            let mut readback = [16, 17, 18, 19];
            let put = |arena: &mut Vec<u8>, index: usize, x: f32| {
                arena[index * 4..index * 4 + 4].copy_from_slice(&x.to_bits().to_le_bytes())
            };
            match case {
                0 => {
                    for a in 0..3 {
                        put(&mut arena, 4 + a, -2.0);
                        put(&mut arena, 7 + a, 2.0);
                    }
                }
                1 => {
                    put(&mut arena, 4, -4.0);
                    put(&mut arena, 7, -3.0);
                    expected = [POINTER + 8, POINTER + 16, POINTER + 24, u32::MAX];
                }
                2 => {
                    for l in &mut lanes {
                        l.words[b + 1] = 4f32.to_bits();
                    }
                    expected = [POINTER, POINTER + 8, u32::MAX, u32::MAX];
                }
                3 => {
                    for l in &mut lanes {
                        for a in 0..3 {
                            l.words[b + 2 + a] = 16f32.to_bits();
                        }
                    }
                    expected = [u32::MAX; 4];
                }
                4 => {
                    // Pre-query actual extent replacement; post-query raw result move.
                    for l in &mut lanes {
                        l.words[b + 1] = f32::NAN.to_bits();
                    }
                    words.insert(0, 32f32.to_bits());
                    words.insert(0, 0x7e0002ff | (((b + 3) as u32) << 17));
                    words.insert(words.len() - 1, 0x7ffe0310);
                    readback = [255, 17, 18, 19];
                }
                _ => unreachable!(),
            }
            let out = run(&gpu, &words, &arena, &lanes, readback, &mut count);
            for r in out {
                assert_eq!(r, expected, "case{case}");
            }
        }
    }
    assert_eq!(count, 10);
    eprintln!("BVH clamp/miss/extent/moves: {count} native raw dispatches");
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn public_wrapper_and_invalid_last_lane() {
    let gpu = gpu();
    let mut count = 0;
    for wide in [false, true] {
        let (arena, lanes) = scene(wide, 128, 64, [1; 3], [0; 3], [3, 0, 2, 1]);
        let shader = compile_bvh(
            Gfx1030,
            &bytes(&code(wide, 16)),
            BvhConfig {
                lane_count: 128,
                arena_bytes: arena.len(),
                readback: [16, 17, 18, 19],
            },
        )
        .unwrap();
        known_sorted(
            &gpu.run_compiled_bvh(&shader, &DESC, &arena, &lanes)
                .unwrap(),
        );
        count += 1;
        let mut bad = lanes;
        bad[127].words[usize::from(wide) + 8] = 0;
        let e = gpu
            .run_compiled_bvh(&shader, &DESC, &arena, &bad)
            .unwrap_err();
        assert!(e.to_string().contains("BVH input"));
    }
    eprintln!(
        "BVH wrapper: {count} positive native dispatches, 2 negative admission checks (no dispatch)"
    );
}
