// SPDX-License-Identifier: GPL-3.0-or-later
// Original byte fixtures derived from AMD RDNA2 sections 12.3 and 12.8.
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn scalar(d: u32, value: u32) -> [u32; 2] {
    [0xbe8003ff | d << 16, value]
}
fn vector(d: u32, value: u32) -> [u32; 2] {
    [0x7e0002ff | d << 17, value]
}
fn relative(k: u32, d: u32, s: u32, wide: bool) -> Vec<u32> {
    if wide {
        vec![
            0xd4000000 | (k + 384) << 16 | d,
            (256 + s) | 128 << 9 | 128 << 18,
        ]
    } else {
        vec![0x7e000000 | d << 17 | k << 9 | (256 + s)]
    }
}
fn program(mut w: Vec<u32>, out: u32) -> Vec<u8> {
    w.extend([0xe0702000, 0x80010000 | out << 8, 0xbbfd0000, 0xbf810000]);
    bytes(&w)
}
fn all_fifteen_forms_have_executable_cases(runner: &Runner) {
    for k in [46, 47, 48, 49, 73] {
        let mut w = scalar(124, if k == 73 { 2 | 4 << 16 } else { 2 }).to_vec();
        for (d, v) in [(10, 11), (11, 12), (12, 21), (13, 22), (20, 31), (21, 32)] {
            w.extend(scalar(d, v));
        }
        w.push(0xbe800000 | 20 << 16 | k << 8 | 10);
        let d = if k == 73 {
            24
        } else if k >= 48 {
            22
        } else {
            20
        };
        w.push(0x7e020200 | d); // v_mov_b32 v1, sD
        runner.uniform(
            &program(w.clone(), 1),
            if k == 73 || k <= 47 { 21 } else { 11 },
        );
        if k == 47 || k == 49 {
            *w.last_mut().unwrap() = 0x7e020200 | (d + 1);
            runner.uniform(&program(w, 1), if k == 47 { 22 } else { 12 });
        }
    }
    for (k, wide) in [
        (66, false),
        (67, false),
        (68, false),
        (72, false),
        (101, false),
        (104, false),
        (66, true),
        (67, true),
        (68, true),
        (72, true),
    ] {
        let m0 = if k == 72 || k == 104 { 2 | 4 << 16 } else { 2 };
        let mut w = scalar(124, m0).to_vec();
        for (d, v) in [(1, 10), (3, 30), (5, 50), (7, 70), (9, 90)] {
            w.extend(vector(d, v));
        }
        w.extend(relative(k, 5, 1, wide));
        let out = match k {
            66 | 68 => 7,
            72 | 104 => 9,
            _ => 5,
        };
        runner.uniform(
            &program(w.clone(), out),
            if matches!(k, 67 | 68 | 72 | 104) {
                30
            } else {
                10
            },
        );
        if matches!(k, 101 | 104) {
            runner.uniform(
                &program(w, if k == 101 { 1 } else { 3 }),
                if k == 101 { 50 } else { 90 },
            );
        }
    }
}
fn swaps_snapshot_aliases_and_preserve_inactive_lanes(runner: &Runner) {
    let mut w = vector(1, 11).to_vec();
    w.extend(vector(2, 22));
    w.extend(scalar(126, 1));
    w.extend(relative(101, 1, 2, false));
    w.extend(scalar(126, u32::MAX));
    runner.first_lane(&program(w, 1), &[22, 11, 11]);
    let mut w = vector(1, 11).to_vec();
    w.extend(relative(101, 1, 1, false));
    runner.uniform(&program(w, 1), 11);
}
fn rejects_unknown_m0_overflow_pairs_and_pending_writes() {
    reject(&program(relative(67, 1, 1, false), 1));
    for m in [256, 0xffffffff, 1 << 8, 1 << 9] {
        let mut w = scalar(124, m).to_vec();
        w.extend(vector(1, 11));
        w.extend(relative(67, 1, 1, false));
        reject(&program(w, 1));
    }
    let mut w = scalar(124, 1).to_vec();
    w.extend(scalar(10, 11));
    w.push(0xbe942f0a);
    reject(&program(w, 1));
    let mut w = scalar(124, 0).to_vec();
    w.extend(vector(2, 22));
    w.extend([0xe0302000, 0x80000100]);
    w.extend(relative(66, 1, 2, false));
    w.push(0xbf8c3f70);
    reject(&program(w, 1));
    let mut w = scalar(124, 0).to_vec();
    w.extend(vector(1, 11));
    w.extend(scalar(126, 1));
    w.extend(relative(66, 2, 1, false));
    w.extend(scalar(126, u32::MAX));
    reject(&program(w, 2));
    // A lane-derived SGPR cannot initialize compile-time M0.
    let mut w = vector(1, 11).to_vec();
    w.push(0x7e100501);
    w.extend(scalar(124, 0));
    // Replace the literal M0 move with s_mov_b32 m0,s8.
    w.truncate(w.len() - 2);
    w.push(0xbefc0308);
    w.extend(relative(67, 1, 1, false));
    reject(&program(w, 1));
}

fn zero_exec_and_scalar_aliases_use_snapshots(runner: &Runner) {
    let mut w = scalar(124, 0).to_vec();
    w.extend(vector(1, 19));
    w.extend(scalar(126, 0));
    w.extend(relative(67, 1, 200, false));
    w.extend(scalar(126, u32::MAX));
    runner.uniform(&program(w, 1), 19);
    let mut w = scalar(124, 0).to_vec();
    w.extend(scalar(10, 41));
    w.extend(scalar(11, 42));
    w.push(0xbe8a2f0a);
    w.push(0x7e02020b);
    runner.uniform(&program(w, 1), 42);
    // s_movrels uses the current M0, while earlier VGPR values keep their snapshots.
    let mut w = scalar(124, 2).to_vec();
    w.extend(vector(3, 31));
    w.extend(relative(67, 1, 1, false));
    w.extend(vector(3, 99));
    w.extend(scalar(124, 0));
    runner.uniform(&program(w, 1), 31);
}
fn rejects_pending_sources_and_scalar_reserved_destinations() {
    let mut w = scalar(124, 0).to_vec();
    w.extend([0xe0302000, 0x80000100]);
    w.extend(relative(67, 2, 1, false));
    w.push(0xbf8c3f70);
    reject(&program(w, 2));
    let mut w = scalar(124, 0).to_vec();
    w.extend(scalar(10, 11));
    w.push(0xbe802e0a);
    reject(&program(w, 1));
    // Split indices use ten bits, including bits 8 and 9, and cannot wrap the bank.
    for m in [256, 512, 256 << 16, 512 << 16] {
        let mut w = scalar(124, m).to_vec();
        w.extend(vector(1, 11));
        w.extend(relative(72, 1, 1, false));
        reject(&program(w, 1));
    }
}

// Implementer-authored hand answers, not independent acceptance evidence.
struct Runner<'a> {
    gpu: Option<&'a xenora_metal::NativeCompute>,
}
impl Runner<'_> {
    fn expected(&self, code: &[u8], input: &[u32], expected: &[u32]) {
        assert_eq!(
            xenora_ref::execute(code, input).unwrap(),
            expected,
            "reference bytes={code:02x?}"
        );
        let shader = xenora_shader::compile(xenora_shader::Architecture::Gfx1030, code).unwrap();
        if let Some(gpu) = self.gpu {
            assert_eq!(
                gpu.run_compiled_words(&shader, input).unwrap(),
                expected,
                "Metal bytes={code:02x?}"
            );
        }
    }
    fn uniform(&self, code: &[u8], expected: u32) {
        self.expected(code, &[0; 67], &[expected; 67]);
    }
    fn first_lane(&self, code: &[u8], pattern: &[u32]) {
        assert_eq!(pattern[1], pattern[2]);
        let expected: Vec<_> = (0..67)
            .map(|i| if i % 32 == 0 { pattern[0] } else { pattern[1] })
            .collect();
        self.expected(code, &[0; 67], &expected);
    }
}
fn reject(code: &[u8]) {
    assert!(
        xenora_ref::execute(code, &[0; 67]).is_err(),
        "reference accepted {code:02x?}"
    );
    assert!(
        xenora_shader::compile(xenora_shader::Architecture::Gfx1030, code).is_err(),
        "compiler accepted {code:02x?}"
    );
}
fn all_vector_masks_aliases_and_loaded_values(runner: &Runner) {
    for (k, wide) in [
        (66, false),
        (67, false),
        (68, false),
        (72, false),
        (101, false),
        (104, false),
        (66, true),
        (67, true),
        (68, true),
        (72, true),
    ] {
        // Each tuple spells out resolved source/destination registers, not interpreter results.
        let (m0, source, destination) = match k {
            66 => (2, 1, 7),
            67 => (2, 3, 5),
            68 => (2, 3, 7),
            72 | 104 => (2 | 4 << 16, 3, 9),
            101 => (0, 1, 5),
            _ => unreachable!(),
        };
        for mask in [0, 1, 0x80000002, u32::MAX] {
            let mut w = scalar(124, m0).to_vec();
            w.extend(vector(destination, 0xdeadbeef));
            w.extend([0xe0302000, 0x80000000 | source << 8, 0xbf8c3f70]);
            w.extend(scalar(126, mask));
            w.extend(relative(k, 5, 1, wide));
            w.extend(scalar(126, u32::MAX));
            let input: Vec<u32> = (0..67).map(|i| 0x12340000 + i).collect();
            let expected: Vec<u32> = input
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    if mask & (1 << (i % 32)) != 0 {
                        v
                    } else {
                        0xdeadbeef
                    }
                })
                .collect();
            runner.expected(&program(w.clone(), destination), &input, &expected);
            if matches!(k, 101 | 104) {
                let expected: Vec<u32> = input
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| {
                        if mask & (1 << (i % 32)) != 0 {
                            0xdeadbeef
                        } else {
                            v
                        }
                    })
                    .collect();
                runner.expected(&program(w, source), &input, &expected);
            }
        }
        // Make the two effective addresses identical, with nonzero M0 where applicable.
        let (d, s) = match k {
            66 => (3, 5),
            67 => (5, 3),
            68 => (3, 3),
            72 | 104 => (1, 3),
            101 => (5, 5),
            _ => unreachable!(),
        };
        let mut w = scalar(124, m0).to_vec();
        w.extend(vector(5, 0x76543210));
        w.extend(relative(k, d, s, wide));
        runner.uniform(&program(w, 5), 0x76543210);
        // A pending destination must reject before native dispatch.
        let mut w = scalar(124, m0).to_vec();
        w.extend(vector(source, 11));
        w.extend([0xe0302000, 0x80000000 | destination << 8]);
        w.extend(relative(k, 5, 1, wide));
        w.push(0xbf8c3f70);
        reject(&program(w, destination));
    }
}
fn scalar_nonzero_aliases(runner: &Runner) {
    for (k, d, s, m0) in [
        (46, 12, 10, 2),
        (47, 12, 10, 2),
        (48, 10, 12, 2),
        (49, 10, 12, 2),
        (73, 8, 10, 2 | 4 << 16),
    ] {
        let mut w = scalar(124, m0).to_vec();
        w.extend(scalar(12, 0x89abcdef));
        w.extend(scalar(13, 0x12345678));
        w.push(0xbe800000 | d << 16 | k << 8 | s);
        w.push(0x7e02020c);
        runner.uniform(&program(w.clone(), 1), 0x89abcdef);
        if matches!(k, 47 | 49) {
            *w.last_mut().unwrap() = 0x7e02020d;
            runner.uniform(&program(w, 1), 0x12345678);
        }
    }
}
fn suite(gpu: Option<&xenora_metal::NativeCompute>) {
    let runner = Runner { gpu };
    all_fifteen_forms_have_executable_cases(&runner);
    swaps_snapshot_aliases_and_preserve_inactive_lanes(&runner);
    zero_exec_and_scalar_aliases_use_snapshots(&runner);
    all_vector_masks_aliases_and_loaded_values(&runner);
    scalar_nonzero_aliases(&runner);
    rejects_unknown_m0_overflow_pairs_and_pending_writes();
    rejects_pending_sources_and_scalar_reserved_destinations();
}
#[test]
fn hand_answers_reference_and_lowering() {
    suite(None);
}
#[test]
#[ignore = "requires native Metal with validation; parent runs acceptance"]
fn native_relative_moves_hand_answers() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    suite(Some(&gpu));
}
