// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch4.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn fourth_fifty_literal_answers() {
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
            assert!(c.input.len() <= 4096);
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
fn fourth_batch_negative_contracts() {
    for c in cases::negative_cases() {
        assert!(execute(&c.code, &c.input).is_err(), "{}", c.label);
    }
}
#[test]
fn shared_api_counts() {
    println!(
        "batch4 matrix={} interactions={} negatives={}",
        cases::matrix(1).len(),
        cases::interaction_cases(1).len(),
        cases::negative_cases().len()
    );
    assert_eq!(cases::DS_OPS.len(), 50);
    assert_eq!(cases::matrix(1).len(), 288);
    assert_eq!(cases::interaction_cases(1).len(), 200);
    assert_eq!(cases::negative_cases().len(), 1865);
}
#[test]
fn raw_decode_spans_fields_and_truncations() {
    for op in cases::DS_OPS {
        let n = cases::width(op).div_ceil(4) as u32;
        let r = cases::result_words(op) as u32;
        let data = if cases::reading(op) { 0 } else { 256 - n };
        let data1 = if cases::two_sources(op) { 256 - n } else { 0 };
        let dst = cases::returning(op).then_some(256 - r);
        let code = cases::words_bytes(&cases::ds(
            op,
            2,
            data,
            data1,
            dst,
            if cases::dual(op) { 0x0700 } else { 0 },
        ));
        let decoded = xenora_ref::decode(&code).unwrap_or_else(|e| panic!("op={op}: {e}"));
        assert_eq!(
            decoded[0].op,
            xenora_ref::Op::LocalMemory {
                opcode: op as u8,
                address: 2,
                data: data as u8,
                data1: data1 as u8,
                dst: dst.map(|d| d as u8),
                offset: if cases::dual(op) { 0x0700 } else { 0 },
            }
        );
        for (field, span) in [
            (8, if cases::reading(op) { 0 } else { n }),
            (16, if cases::two_sources(op) { n } else { 0 }),
            (24, r),
        ] {
            if span > 1 {
                let mut raw = cases::ds(
                    op,
                    2,
                    data,
                    data1,
                    dst,
                    if cases::dual(op) { 0x0700 } else { 0 },
                );
                raw[1] = (raw[1] & !(255 << field)) | (257 - span) << field;
                assert!(
                    xenora_ref::decode(&cases::words_bytes(&raw)).is_err(),
                    "op={op} field={field}"
                );
            }
        }
        for cut in 1..8 {
            assert!(
                xenora_ref::decode(&code[..cut]).is_err(),
                "op={op} cut={cut}"
            );
        }
        if cases::dual(op) {
            let code = cases::words_bytes(&cases::ds(op, 2, data, data1, dst, 0));
            assert!(
                xenora_ref::decode(&code).is_ok(),
                "equal offsets valid raw op={op}"
            );
        }
    }
}
#[test]
fn fixed_cmpst64_uses_comparison_then_replacement() {
    let mut w = vec![];
    for (r, v) in [
        (3, 0x87654321),
        (4, 0x12345678),
        (5, 0x76543210),
        (6, 0xfedcba98),
    ] {
        cases::mov(&mut w, r, v);
    }
    w.extend([
        0xd9c00000,
        0x08050302,
        cases::LGKM,
        0xd8340020,
        0x00000802,
        cases::LGKM,
        0xd8340024,
        0x00000902,
        cases::LGKM,
        cases::END,
    ]);
    let mut input = cases::input(1);
    input[0] = 0x87654321;
    input[1] = 0x12345678;
    let mut expected = input.clone();
    expected[0] = 0x76543210;
    expected[1] = 0xfedcba98;
    expected[8] = 0x87654321;
    expected[9] = 0x12345678;
    assert_eq!(execute(&cases::words_bytes(&w), &input).unwrap(), expected);
}
