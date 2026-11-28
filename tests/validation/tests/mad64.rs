// SPDX-License-Identifier: GPL-3.0-or-later
//! Signed MAD64 uses literal concatenation semantics for `{vcc_out,D.i64}`:
//! VCC receives bit 64 of the sign-extended exact sum, not signed-overflow status.
//! Independent semantic acceptance remains pending; native tests compare this policy.
use xenora_shader::{Architecture::Gfx1030, compile};
fn mov(w: &mut Vec<u32>, r: u32, value: u32) {
    w.extend([0x7e0002ff | r << 17, value]);
}
fn scalar(w: &mut Vec<u32>, r: u32, value: u32) {
    w.extend([0xbe8003ff | r << 16, value]);
}
fn mad(w: &mut Vec<u32>, signed: bool, dst: u32) {
    w.extend([
        0xd4006a00 | (if signed { 375 } else { 374 }) << 16 | dst,
        257 | 258 << 9 | 259 << 18,
    ]);
}
fn finish(mut w: Vec<u32>, r: u32) -> Vec<u8> {
    w.extend([0xe0702000, 0x80010000 | r << 8, 0xbbfd0000, 0xbf810000]);
    w.into_iter().flat_map(u32::to_le_bytes).collect()
}
fn check_literal_results_and_bit64_flags_with_aliases_and_partial_exec(
    gpu: Option<&xenora_metal::NativeCompute>,
) {
    // Exact 65-bit results: negative signed results retain bit 64, while
    // positive signed overflow into bit 63 does not set bit 64.
    for (signed, a, b, acc, answer, carry) in [
        (
            false,
            u32::MAX,
            u32::MAX,
            u64::MAX,
            0xfffffffe00000000u64,
            true,
        ),
        (false, 1, 1, u64::MAX, 0, true),
        (false, 0x80000000, 2, 3, 0x100000003, false),
        (true, u32::MAX, 1, 0, u64::MAX, true),
        (true, u32::MAX, u32::MAX, u64::MAX, 0, false),
        (true, 1, 1, 0x7fffffffffffffff, 0x8000000000000000, false),
        (
            true,
            u32::MAX,
            1,
            0x8000000000000000,
            0x7fffffffffffffff,
            true,
        ),
        (true, 0x80000000, 0x80000000, 0, 0x4000000000000000, false),
    ] {
        for dst in [1, 2, 3, 4, 8, 254] {
            for mask in [0, 0x80000005, u32::MAX] {
                for projection in 0..3 {
                    let mut w = Vec::new();
                    for r in [1, 2, 3, 4, 5, 8, 9, 254, 255] {
                        mov(&mut w, r, 0x12345678);
                    }
                    mov(&mut w, 1, a);
                    mov(&mut w, 2, b);
                    mov(&mut w, 3, acc as u32);
                    mov(&mut w, 4, (acc >> 32) as u32);
                    scalar(&mut w, 106, u32::MAX);
                    scalar(&mut w, 126, mask);
                    mad(&mut w, signed, dst);
                    scalar(&mut w, 126, u32::MAX);
                    let r = if projection == 2 {
                        w.push(0x7e14026a); // v_mov_b32 v10, vcc_lo
                        10
                    } else {
                        dst + projection
                    };
                    let code = finish(w, r);
                    let old = match r {
                        1 => a,
                        2 => b,
                        3 => acc as u32,
                        4 => (acc >> 32) as u32,
                        _ => 0x12345678,
                    };
                    let expected: Vec<u32> = (0..35)
                        .map(|lane| {
                            if projection == 2 {
                                let present = if lane < 32 { u32::MAX } else { 7 };
                                if carry { mask & present } else { 0 }
                            } else if mask & (1 << (lane % 32)) != 0 {
                                (answer >> (projection * 32)) as u32
                            } else {
                                old
                            }
                        })
                        .collect();
                    assert_eq!(xenora_ref::execute(&code, &[0; 35]).unwrap(), expected);
                    let shader = compile(Gfx1030, &code).unwrap();
                    if let Some(gpu) = gpu {
                        assert_eq!(gpu.run_compiled_words(&shader, &[0; 35]).unwrap(), expected);
                    }
                }
            }
        }
    }
}
fn check_runtime_carry_both_wave64_halves(gpu: Option<&xenora_metal::NativeCompute>) {
    for signed in [false, true] {
        for projection in [106, 107] {
            let mut w = vec![0xe0302000, 0x80000100, 0xbf8c3f70]; // load v1
            mov(&mut w, 2, 1);
            mov(&mut w, 3, if signed { 0 } else { u32::MAX });
            mov(&mut w, 4, if signed { 0 } else { u32::MAX });
            mov(&mut w, 8, 0);
            mov(&mut w, 9, 0);
            scalar(&mut w, 126, 0xaaaaaaaa);
            scalar(&mut w, 127, 0x55555555);
            mad(&mut w, signed, 8);
            scalar(&mut w, 126, u32::MAX);
            scalar(&mut w, 127, u32::MAX);
            w.push(0x7e140200 | projection);
            let code = finish(w, 10);
            let input: Vec<u32> = (0..64)
                .map(|i| if i % 3 == 0 { u32::MAX } else { 0 })
                .collect();
            let half = if projection == 106 { 0 } else { 32 };
            let mask = if half == 0 { 0xaaaaaaaau32 } else { 0x55555555 };
            let expected = (0..32)
                .filter(|i| (i + half) % 3 == 0)
                .fold(0u32, |bits, i| bits | (mask & (1 << i)));
            let actual = xenora_ref::execute_with_wave_config(
                &code,
                &input,
                xenora_ref::WaveConfig {
                    size: xenora_ref::WaveSize::Wave64,
                    launch: xenora_ref::WaveLaunch::FullWavesRequired,
                },
            )
            .unwrap();
            assert_eq!(actual, vec![expected; 64]);
            let shader = xenora_shader::compile_with_wave_config(
                Gfx1030,
                &code,
                xenora_shader::WaveConfig {
                    size: xenora_shader::WaveSize::Wave64,
                    launch: xenora_shader::WaveLaunch::FullWavesRequired,
                },
            )
            .unwrap();
            if let Some(gpu) = gpu {
                assert_eq!(
                    gpu.run_compiled_words(&shader, &input).unwrap(),
                    vec![expected; 64]
                );
            }
        }
    }
}
#[test]
fn pending_pair_sources_and_destinations_and_empty_exec() {
    for signed in [false, true] {
        for pending in [1, 2, 3, 4, 8, 9] {
            for mask in [0, 1, u32::MAX] {
                let mut w = Vec::new();
                for r in 1..=9 {
                    mov(&mut w, r, 0);
                }
                w.extend([0xe0302000, 0x80000000 | pending << 8]);
                scalar(&mut w, 126, mask);
                mad(&mut w, signed, 8);
                scalar(&mut w, 126, u32::MAX);
                w.push(0xbf8c3f70);
                let code = finish(w, pending);
                let actual = xenora_ref::execute(&code, &[42; 35]);
                let shader = compile(Gfx1030, &code);
                if mask == 0 {
                    assert_eq!(actual.unwrap(), vec![42; 35]);
                    shader.unwrap();
                } else {
                    assert!(actual.is_err());
                    assert!(shader.is_err());
                }
            }
        }
    }
}
fn check_flags_drive_branch_and_survive_operand_snapshot(
    gpu: Option<&xenora_metal::NativeCompute>,
) {
    for signed in [false, true] {
        let mut w = Vec::new();
        mov(&mut w, 1, u32::MAX);
        mov(&mut w, 2, 1);
        mov(&mut w, 3, if signed { 0 } else { u32::MAX });
        mov(&mut w, 4, if signed { 0 } else { u32::MAX });
        mad(&mut w, signed, 8);
        // Capture the first mask in a VGPR used by a second, overlapping MAD.
        w.push(0x7e02026a); // v_mov_b32 v1, vcc_lo
        mov(&mut w, 3, 0);
        mov(&mut w, 4, 0);
        mad(&mut w, signed, 1);
        mov(&mut w, 10, 7);
        w.extend([0xbf870001, 0x7e140289]); // branch on second VCC, otherwise v10=9
        let code = finish(w, 10);
        // In Wave32, first VCC is all ones. The second signed product is -1;
        // the unsigned product is 0xffffffff and carries no bit 64.
        assert_eq!(
            xenora_ref::execute(&code, &[0; 32]).unwrap(),
            vec![if signed { 7 } else { 9 }; 32]
        );
        let shader = compile(Gfx1030, &code).unwrap();
        if let Some(gpu) = gpu {
            assert_eq!(
                gpu.run_compiled_words(&shader, &[0; 32]).unwrap(),
                vec![if signed { 7 } else { 9 }; 32]
            );
        }
    }
}
#[test]
fn uninitialized_words_and_partial_destination_are_rejected() {
    for signed in [false, true] {
        for missing in [1, 2, 3, 4, 8, 9] {
            let mut w = Vec::new();
            for r in [1, 2, 3, 4, 8, 9] {
                if r != missing {
                    mov(&mut w, r, 1);
                }
            }
            scalar(&mut w, 126, 1);
            mad(&mut w, signed, 8);
            scalar(&mut w, 126, u32::MAX);
            let code = finish(w, 8);
            assert!(xenora_ref::execute(&code, &[0; 32]).is_err());
            assert!(compile(Gfx1030, &code).is_err());
        }
        let mut w = Vec::new();
        scalar(&mut w, 106, u32::MAX);
        scalar(&mut w, 126, 0);
        mad(&mut w, signed, 0); // empty EXEC neither reads sources nor writes v0
        scalar(&mut w, 126, u32::MAX);
        w.push(0x7e14026a);
        let code = finish(w, 10);
        assert_eq!(xenora_ref::execute(&code, &[0; 32]).unwrap(), vec![0; 32]);
        compile(Gfx1030, &code).unwrap();
    }
}

#[test]
fn literal_results_and_bit64_flags_with_aliases_and_partial_exec() {
    check_literal_results_and_bit64_flags_with_aliases_and_partial_exec(None);
}

#[test]
fn runtime_carry_both_wave64_halves() {
    check_runtime_carry_both_wave64_halves(None);
}

#[test]
fn flags_drive_branch_and_survive_operand_snapshot() {
    check_flags_drive_branch_and_survive_operand_snapshot(None);
}

#[test]
#[ignore = "requires native Metal with API and shader validation; acceptance pending"]
fn native_mad64_literals_aliases_masks_wave64_and_branches() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    check_literal_results_and_bit64_flags_with_aliases_and_partial_exec(Some(&gpu));
    check_runtime_carry_both_wave64_halves(Some(&gpu));
    check_flags_drive_branch_and_survive_operand_snapshot(Some(&gpu));
}
