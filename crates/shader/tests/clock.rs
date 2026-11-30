// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::CompileError;
use xenora_shader::{ClockConfig, CompiledClock, compile_clock};
const END: u32 = 0xbf810000;
const LGKM: u32 = 0xbf8cc07f;
const VM: u32 = 0xbf8c3f70;
const VS: u32 = 0xbbfd0000;
fn clock(dst: u8) -> [u32; 2] {
    [0xf4940000 | u32::from(dst) << 6, 0]
}
fn mov(dst: u8, src: u8) -> u32 {
    0xbe800300 | u32::from(dst) << 16 | u32::from(src)
}
fn alu(op: u32, dst: u8, a: u8, b: u8) -> u32 {
    0x80000000 | op << 23 | u32::from(dst) << 16 | u32::from(b) << 8 | u32::from(a)
}
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn config() -> ClockConfig {
    ClockConfig {
        waves: 1,
        readback_pairs: [0, 0],
    }
}
fn run(words: &[u32]) -> Result<CompiledClock, CompileError> {
    compile_clock(&bytes(words), config())
}
fn basic(dst: u8) -> Vec<u32> {
    let mut w = clock(dst).to_vec();
    w.extend([LGKM, END]);
    w
}
fn rejected(words: &[u32]) {
    assert!(
        matches!(run(words), Err(CompileError::Verify { .. })),
        "{words:x?}"
    );
}
#[test]
fn every_bounded_destination_and_wave_population() {
    for waves in 1..=32 {
        for dst in (0..32).step_by(2) {
            let c = compile_clock(
                &bytes(&basic(dst)),
                ClockConfig {
                    waves,
                    readback_pairs: [dst, dst],
                },
            )
            .unwrap();
            assert_eq!(c.wave_count(), waves);
            assert_eq!(c.state_words(), waves as usize * 36);
            assert_eq!(c.output_words(), waves as usize * 4);
            assert_eq!(c.clock_words(), 2);
            assert_eq!(c.bounds_words(), 4);
            assert_eq!(c.clock_count(), 1);
            assert_eq!(c.entry_points().len(), 2);
            assert_eq!(c.readback_pairs(), [dst, dst]);
        }
    }
}
#[test]
fn generated_continuation_checks_sample_before_exposing_pair() {
    let c = run(&basic(0)).unwrap();
    let continuation = c
        .msl()
        .split("kernel void xenora_clock_segment_1")
        .nth(1)
        .unwrap();
    let check = continuation.find("if(timestamp == 0ul").unwrap();
    for condition in [
        "timestamp == ~0ul",
        "lower >= upper",
        "timestamp < lower",
        "timestamp > upper",
        "timestamp < previous",
    ] {
        assert!(continuation.contains(condition));
    }
    assert!(check < continuation.find("s[0]=uint(timestamp)").unwrap());
    assert!(check < continuation.find("s[1]=uint(timestamp >> 32)").unwrap());
    assert!(continuation.contains("s[32]=1u; return;"));
    assert!(continuation.contains("if(s[32] != 0u) return;"));
    assert!(continuation.contains("bounds[0]"));
    assert!(continuation.contains("bounds[1]"));
}
#[test]
fn both_pending_halves_reject_reads_and_overwrites() {
    for r in [0, 1] {
        for instruction in [
            mov(4, r),
            mov(r, 128),
            alu(0, 4, r, 129),
            alu(18, r, 128, 129),
        ] {
            let mut w = clock(0).to_vec();
            w.extend([instruction, LGKM, END]);
            rejected(&w);
        }
    }
    let mut w = clock(0).to_vec();
    w.extend(clock(0));
    w.extend([LGKM, END]);
    rejected(&w);
}
#[test]
fn unrelated_moves_and_arithmetic_allowed_while_pending() {
    let mut w = clock(0).to_vec();
    w.extend([
        mov(4, 129),
        mov(5, 130),
        alu(0, 4, 4, 5),
        alu(18, 5, 4, 5),
        LGKM,
        END,
    ]);
    run(&w).unwrap();
}
#[test]
fn wrong_waits_do_not_release_lgkm() {
    for wait in [VM, VS, 0xbc7d0000, 0xbcfd0000] {
        let mut w = clock(0).to_vec();
        w.extend([wait, mov(4, 0), LGKM, END]);
        rejected(&w);
        let mut w = clock(0).to_vec();
        w.extend([wait, END]);
        rejected(&w);
        let mut w = clock(0).to_vec();
        w.extend([wait, LGKM, END]);
        run(&w).unwrap();
    }
}
#[test]
fn distinct_pending_pairs_and_reuse_after_wait() {
    let mut w = clock(0).to_vec();
    w.extend(clock(2));
    w.extend([mov(4, 129), LGKM, alu(18, 0, 0, 2)]);
    w.extend(clock(2));
    w.extend([LGKM, END]);
    let c = compile_clock(
        &bytes(&w),
        ClockConfig {
            waves: 3,
            readback_pairs: [0, 2],
        },
    )
    .unwrap();
    assert_eq!(c.clock_count(), 3);
    assert!(c.msl().contains("ulong timestamp=clocks[2]"));
    assert!(c.msl().contains("bounds[4]"));
    assert!(c.msl().contains("bounds[5]"));
}
#[test]
fn uninitialized_special_and_out_of_contract_registers_rejected() {
    for instruction in [
        mov(4, 2),
        mov(4, 106),
        mov(32, 128),
        alu(0, 4, 2, 128),
        alu(18, 4, 128, 3),
    ] {
        let mut w = clock(0).to_vec();
        w.extend([LGKM, instruction, END]);
        rejected(&w);
    }
    assert!(compile_clock(&bytes(&basic(32)), config()).is_err());
    assert!(
        compile_clock(
            &bytes(&basic(0)),
            ClockConfig {
                waves: 1,
                readback_pairs: [0, 2]
            }
        )
        .is_err()
    );
}
#[test]
fn only_supported_straight_line_programs_admitted() {
    for instruction in [
        0xbf820000,
        0xbf840000,
        0xbf8a0000,
        0x7e000280,
        alu(2, 4, 128, 129),
    ] {
        let mut w = clock(0).to_vec();
        w.extend([LGKM, instruction, END]);
        rejected(&w);
    }
    rejected(&[mov(0, 128), mov(1, 128), END]);
    let mut w = basic(0);
    w.push(END);
    rejected(&w);
    let mut w = basic(0);
    w.pop();
    rejected(&w);
    let mut w = clock(0).to_vec();
    w.push(END);
    rejected(&w);
}
#[test]
fn malformed_clock_fields_truncation_and_memtime_rejected() {
    for mask in [1, 1 << 5, 1 << 13, 1 << 14, 1 << 15, 1 << 16, 1 << 17] {
        assert!(run(&[clock(0)[0] | mask, 0, LGKM, END]).is_err());
    }
    for second in [1, 0x100000, 0xffffffff] {
        assert!(run(&[clock(0)[0], second, LGKM, END]).is_err());
    }
    assert!(run(&[0xf4900000, 0, LGKM, END]).is_err()); // MEMTIME is not realtime.
    for dst in [1, 31, 105, 106, 126] {
        assert!(run(&basic(dst)).is_err());
    }
    for n in 0..8 {
        assert!(compile_clock(&bytes(&clock(0))[..n], config()).is_err());
    }
    let mut bad = bytes(&basic(0));
    bad.push(0);
    assert!(compile_clock(&bad, config()).is_err());
}
#[test]
fn configuration_and_program_bounds() {
    for waves in [0, 33, u32::MAX] {
        assert!(compile_clock(&bytes(&basic(0)), ClockConfig { waves, ..config() }).is_err());
    }
    for pair in [1, 31, 32, 255] {
        assert!(
            compile_clock(
                &bytes(&basic(0)),
                ClockConfig {
                    readback_pairs: [0, pair],
                    ..config()
                }
            )
            .is_err()
        );
    }
    let mut w = Vec::new();
    for _ in 0..16 {
        w.extend(clock(0));
        w.push(LGKM);
    }
    w.push(END);
    assert_eq!(run(&w).unwrap().clock_count(), 16);
    w.pop();
    w.extend(clock(0));
    w.extend([LGKM, END]);
    rejected(&w);
    let mut w = basic(0);
    w.pop();
    w.extend(std::iter::repeat_n(mov(4, 128), 253));
    w.push(END);
    run(&w).unwrap();
    w.insert(w.len() - 1, mov(4, 128));
    rejected(&w);
    assert!(compile_clock(&vec![0; 2052], config()).is_err());
}

#[test]
fn sopk_lgkm_zero_releases_both_halves_but_exp_does_not() {
    let mut w = clock(0).to_vec();
    w.extend([0xbd7d0000, mov(4, 0), mov(5, 1), END]);
    compile_clock(
        &bytes(&w),
        ClockConfig {
            waves: 1,
            readback_pairs: [0, 4],
        },
    )
    .unwrap();
    let mut w = clock(0).to_vec();
    w.extend([0xbcfd0000, mov(4, 128), 0xbd7d0000, mov(5, 1), END]);
    run(&w).unwrap();
    for r in [0, 1] {
        let mut w = clock(0).to_vec();
        w.extend([0xbcfd0000, mov(4, r), 0xbd7d0000, END]);
        rejected(&w);
    }
    for wait in [0xbd7d0001, 0xbcfd0001, 0xbd000000, 0xbc800000] {
        let mut w = clock(0).to_vec();
        w.extend([wait, LGKM, END]);
        assert!(run(&w).is_err(), "noncanonical wait {wait:x}");
    }
}
