// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch9.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn batch9_known_answers() {
    assert_eq!(cases::OPS.len(), 34);
    for lanes in [1, 13, 32, 64] {
        let config = WaveConfig {
            size: if lanes == 64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if lanes >= 32 {
                WaveLaunch::FullWavesRequired
            } else {
                WaveLaunch::PartialAllowed
            },
        };
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
            assert_eq!(
                execute_with_wave_config(&c.code, &c.input, config)
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
        }
    }
}
#[test]
fn batch9_negative_contracts() {
    for c in cases::negative_cases()
        .into_iter()
        .chain(cases::input_negative_cases())
    {
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
}
#[test]
fn literal_gather_order() {
    // Boundary (1/2,1/2) on a 4x4 row-major ramp selects indices 9,10,6,5.
    // These literal answers do not call the fixture oracle's footprint evaluator.
    let input: Vec<u32> = (1..=24).map(|v| (v as f32).to_bits()).collect();
    for (op, expected) in [
        (
            64,
            [
                10f32.to_bits(),
                11f32.to_bits(),
                7f32.to_bits(),
                6f32.to_bits(),
            ],
        ),
        (72, [1f32.to_bits(), 1f32.to_bits(), 1f32.to_bits(), 0]),
    ] {
        let args = cases::gather_operands(op, 2, 2, 0, 0, 7f32.to_bits());
        let result = execute(
            &cases::words_bytes(&cases::program(op, &args, 10, 100, 0)),
            &input,
        )
        .unwrap();
        assert_eq!(&result[16..20], &expected);
        assert_eq!(&result[..16], &input[..16]);
        assert_eq!(&result[20..], &input[20..]);
    }
}
#[test]
fn batch9_decode_truncation() {
    for op in cases::OPS {
        let words = if cases::GATHER_OPS.contains(&op) {
            cases::gather(op, 10, 100)
        } else if cases::SAMPLE_OPS.contains(&op) {
            cases::sample(op, 10, 100)
        } else {
            cases::packed(op, 100)
        };
        let bytes = cases::words_bytes(&words);
        assert!(xenora_ref::decode(&bytes).is_ok(), "opcode {op}");
        for len in 1..8 {
            assert!(
                xenora_ref::decode(&bytes[..len]).is_err(),
                "op {op} len {len}"
            );
        }
    }
}

#[test]
fn literal_offset_clamps_each_axis() {
    let input: Vec<u32> = (1..=24).map(|v| (v as f32).to_bits()).collect();
    // At the central boundary, +1 x / -1 y selects row-major indices 6,7,3,2.
    // Extreme x/y offsets clamp to distinct corners and must not wrap rows.
    for (dx, dy, expected) in [
        (1, -1, [7f32, 8., 4., 3.]),
        (-32, 31, [13.; 4]),
        (31, -32, [4.; 4]),
    ] {
        let args = cases::gather_operands(80, 2, 2, dx, dy, 0);
        let actual = execute(
            &cases::words_bytes(&cases::program(80, &args, 10, 252, 4)),
            &input,
        )
        .unwrap();
        assert_eq!(&actual[20..24], &expected.map(f32::to_bits));
    }
}
#[test]
fn image_unrm_is_required_independently_of_opcode_identity() {
    for op in [
        0, 1, 2, 3, 4, 5, 9, 10, 11, 15, 16, 17, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28,
    ] {
        let mut raw = cases::packed(op, 100);
        if op == 16 {
            raw[0] |= 2 << 8;
        }
        assert!(
            xenora_ref::decode(&cases::words_bytes(&raw)).is_ok(),
            "UNRM op {op}"
        );
        raw[0] &= !(1 << 12);
        assert!(
            xenora_ref::decode(&cases::words_bytes(&raw)).is_err(),
            "normalized op {op}"
        );
    }
    let mut raw = cases::packed(14, 100);
    raw[0] &= !(1 << 12);
    assert!(xenora_ref::decode(&cases::words_bytes(&raw)).is_ok());
    raw[0] |= 1 << 12;
    assert!(xenora_ref::decode(&cases::words_bytes(&raw)).is_err());
}
#[test]
fn gather_requires_full_wave_populations_when_requested() {
    let c = cases::matrix(13).remove(0);
    for size in [WaveSize::Wave32, WaveSize::Wave64] {
        assert!(
            execute_with_wave_config(
                &c.code,
                &c.input,
                WaveConfig {
                    size,
                    launch: WaveLaunch::FullWavesRequired
                }
            )
            .is_err()
        );
    }
}

#[test]
fn shared_api_counts() {
    for lanes in [1, 13, 32, 64] {
        assert_eq!(cases::matrix(lanes).len(), 909);
        assert_eq!(cases::interaction_cases(lanes).len(), 320);
    }
    let negative = cases::negative_cases().len();
    let input_negative = cases::input_negative_cases().len();
    assert_eq!(negative, 2406);
    println!(
        "batch9 matrix=909 interactions=320 negatives={negative} input_negatives={input_negative}"
    );
    assert_eq!(input_negative, 1172);
    let mut ops = cases::OPS.to_vec();
    ops.sort();
    ops.dedup();
    assert_eq!(ops.len(), 34);
}
