// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile, compile_graphics,
    compile_with_wave_config,
};
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn forms() -> Vec<(bool, u32)> {
    let mut rows = vec![];
    for wide in [false, true] {
        for op in [136, 143, 168]
            .into_iter()
            .chain(32..=47)
            .chain(160..=167)
            .chain(224..=231)
        {
            rows.push((wide, op));
        }
    }
    rows.extend([207].into_iter().chain(232..=238).map(|op| (true, op)));
    rows
}
fn pair(op: u32) -> bool {
    matches!(op, 32..=47 | 160..=168 | 224..=231)
}
fn cmp(wide: bool, op: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![0xd400006a | op << 16, a | b << 9 | 128 << 18]
    } else {
        vec![0x7c000000 | op << 17 | (b - 256) << 9 | a]
    }
}
fn program(body: &[u32]) -> Vec<u8> {
    let mut words = vec![
        0xe0302000, 0x80000100, 0xbf8c3f70, 0x7e040280, 0x7e060280, 0x7e080280,
    ];
    words.extend(body);
    words.extend([0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000]);
    bytes(&words)
}
fn config(wave64: bool) -> WaveConfig {
    WaveConfig {
        size: if wave64 {
            WaveSize::Wave64
        } else {
            WaveSize::Wave32
        },
        launch: if wave64 {
            WaveLaunch::FullWavesRequired
        } else {
            WaveLaunch::PartialAllowed
        },
    }
}
#[test]
fn seventy_eight_forms_compile_for_both_waves_with_zero_sparse_and_full_exec() {
    assert_eq!(forms().len(), 78);
    for (wide, op) in forms() {
        for wave64 in [false, true] {
            for mask in [0, 0x80000001, u32::MAX] {
                let mut body = vec![0xbefe03ff, mask];
                if wave64 {
                    body.extend([0xbeff03ff, mask.rotate_left(1)]);
                }
                body.extend(cmp(wide, op, 257, 259));
                body.extend([0xbefe03c1]);
                if wave64 {
                    body.push(0xbeff03c1);
                }
                body.push(if wave64 { 0x7e06026b } else { 0x7e06026a });
                let shader = compile_with_wave_config(Gfx1030, &program(&body), config(wave64))
                    .unwrap_or_else(|e| {
                        panic!("wide={wide} op={op} wave64={wave64} mask={mask:08x}: {e}")
                    });
                assert!(shader.disassembly.contains("v_cmp_"));
                for n in [1, 31, 32, 33, 63, 65] {
                    assert_eq!(shader.validate_launch(n).is_ok(), !wave64);
                }
                assert!(shader.validate_launch(64).is_ok());
                assert!(shader.validate_launch(128).is_ok());
            }
        }
    }
}
#[test]
fn source_initialization_load_hazard_and_wave32_high_half_are_checked() {
    for (wide, op) in forms() {
        for source in [261, 510] {
            let mut body = cmp(wide, op, source, 258);
            body.push(0x7e06026a);
            assert!(
                compile(Gfx1030, &program(&body)).is_err(),
                "wide={wide} op={op} src={source}"
            );
        }
        let mut words = vec![0xe0302000, 0x80000100, 0x7e040280];
        words.extend(cmp(wide, op, 257, 259));
        words.extend([
            0xbf8c3f70, 0x7e06026a, 0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000,
        ]);
        assert!(
            compile(Gfx1030, &bytes(&words)).is_err(),
            "pending load wide={wide} op={op}"
        );
        let mut body = cmp(wide, op, 257, 259);
        body.push(0x7e06026b);
        assert!(
            compile(Gfx1030, &program(&body)).is_err(),
            "unknown VCC_HI wide={wide} op={op}"
        );
    }
}
#[test]
fn comparison_in_runtime_branch_region_is_rejected() {
    for (wide, op) in forms() {
        let comparison = cmp(wide, op, 257, 259);
        let mut body = vec![0x7d8a0280, 0xbf870000 | comparison.len() as u32];
        body.extend(comparison);
        assert!(
            compile(Gfx1030, &program(&body)).is_err(),
            "wide={wide} op={op}"
        );
    }
}
#[test]
fn malformed_e64_and_wave64_vcc_overlap_reject_even_when_skipped() {
    for (wide, op) in forms() {
        if wide {
            let mut bad = cmp(wide, op, 257, 259);
            bad[1] &= !(511 << 18);
            for skip in [false, true] {
                let mut body = if skip { vec![0xbf820002] } else { vec![] };
                body.extend(&bad);
                assert!(compile(Gfx1030, &program(&body)).is_err());
            }
        } else if op < 16 {
            for source in [106, 107] {
                for prefix in [vec![0xbf820001], vec![0xbefe0380, 0xbeff0380]] {
                    let mut body = prefix;
                    body.extend(cmp(false, op, source, 258));
                    body.extend([0xbefe03c1, 0xbeff03c1]);
                    let error = compile_with_wave_config(Gfx1030, &program(&body), config(true))
                        .unwrap_err();
                    assert!(error.to_string().contains("overlap"), "{error}");
                }
            }
        }
    }
}
#[test]
fn graphics_rejects_comparisons_even_on_skipped_paths() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    for (wide, op) in forms() {
        for skip in [false, true] {
            let comparison = cmp(wide, op, 257, 259);
            let mut words = if skip {
                vec![0xbf820000 | comparison.len() as u32]
            } else {
                vec![]
            };
            words.extend(comparison);
            for vertex in [false, true] {
                let mut code = bytes(&words);
                code.extend_from_slice(if vertex { vs } else { ps });
                assert!(
                    if vertex {
                        compile_graphics(Gfx1030, &code, ps)
                    } else {
                        compile_graphics(Gfx1030, vs, &code)
                    }
                    .is_err(),
                    "wide={wide} op={op} vertex={vertex} skip={skip}"
                );
            }
        }
    }
}

#[test]
fn either_pair_upper_word_must_be_initialized_and_waited() {
    for (wide, op) in forms().into_iter().filter(|r| pair(r.1)) {
        for missing in [2, 4] {
            if op == 168 && missing == 4 {
                continue;
            }
            for pending in [false, true] {
                let mut words = vec![];
                for reg in 1..=4 {
                    if reg != missing {
                        words.push(0x7e000280 | reg << 17);
                    }
                }
                if pending {
                    words.extend([0xe0302000, 0x80000000 | missing << 8]);
                }
                words.extend(cmp(wide, op, 257, 259));
                if pending {
                    words.push(0xbf8c3f70);
                }
                words.push(0xbf810000);
                assert!(
                    compile(Gfx1030, &bytes(&words)).is_err(),
                    "op={op} wide={wide} missing={missing} pending={pending}"
                );
            }
        }
    }
}
