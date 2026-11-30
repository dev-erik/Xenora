// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../src/clock.rs"]
mod clock;
use clock::execute;
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
#[test]
fn known_clock_and_scalar_results() {
    let code = bytes(&[
        0xf4940000, 0, 0xbf8cc07f, 0x80028100, 0x8903ff01, 0x01020304, 0xbf810000,
    ]);
    assert_eq!(
        execute(
            &code,
            &[0x1122334455667788],
            &[[0x1122334455667700, 0x11223344556677ff]],
            [0, 2]
        )
        .unwrap(),
        [0x55667788, 0x11223344, 0x55667789, 0x10203040]
    );
}

fn program(pair: u32) -> Vec<u8> {
    bytes(&[0xf4940000 | pair << 6, 0, 0xbf8cc07f, 0xbf810000])
}
fn trace_program(count: usize, wait: bool) -> Vec<u8> {
    let mut words = Vec::new();
    for i in 0..count {
        words.extend([0xf4940000 | ((i % 16) as u32 * 2) << 6, 0]);
        if wait {
            words.push(0xbd7d0000);
        }
    }
    if !wait {
        words.push(0xbf8cc07f);
    }
    words.push(0xbf810000);
    bytes(&words)
}
#[test]
fn every_pair_and_inclusive_bracket_endpoints() {
    for pair in (0..=30).step_by(2) {
        assert_eq!(
            execute(
                &program(pair),
                &[0x123456789abcdef0],
                &[[0x123456789abcdef0, 0x123456789abcdef1]],
                [pair as u8; 2]
            )
            .unwrap(),
            [0x9abcdef0, 0x12345678, 0x9abcdef0, 0x12345678]
        );
    }
}
#[test]
fn all_16_pending_events_and_zero_wait() {
    let times: Vec<u64> = (1..=16).map(|i| (i << 32) | i).collect();
    assert_eq!(
        execute(
            &trace_program(16, false),
            &times,
            &[[1, u64::MAX - 1]; 16],
            [0, 30]
        )
        .unwrap(),
        [1, 1, 16, 16]
    );
}
#[test]
fn repeated_timestamps_are_permitted() {
    assert_eq!(
        execute(&trace_program(2, true), &[5, 5], &[[4, 6]; 2], [0, 2]).unwrap(),
        [5, 0, 5, 0]
    );
}
#[test]
fn bad_sample_is_not_consumed() {
    for value in [0, u64::MAX, 9, 21] {
        let err = execute(&program(0), &[value], &[[10, 20]], [0, 0]).unwrap_err();
        assert_eq!(err.detail, "invalid timestamp");
        assert_eq!(err.consumed_samples, 0);
    }
    for (times, bounds) in [
        ([20, 19], [[1, 30]; 2]),
        ([20, 21], [[1, 30], [25, 24]]),
        ([20, 0], [[0, 30]; 2]),
    ] {
        let err = execute(&trace_program(2, true), &times, &bounds, [0, 2]).unwrap_err();
        assert_eq!(err.detail, "invalid timestamp");
        assert_eq!(err.consumed_samples, 1);
    }
}
#[test]
fn exact_trace_lengths_required() {
    for times in [vec![], vec![1, 2]] {
        assert_eq!(
            execute(&program(0), &times, &[[1, 2]], [0, 0])
                .unwrap_err()
                .detail,
            "trace length"
        );
    }
    for bounds in [vec![], vec![[1, 2]; 2]] {
        assert_eq!(
            execute(&program(0), &[1], &bounds, [0, 0])
                .unwrap_err()
                .detail,
            "trace length"
        );
    }
}
#[test]
fn unrelated_waits_do_not_release_lgkm() {
    for wait in [0xbf8c3f70, 0xbc7d0000, 0xbbfd0000, 0xbcfd0000] {
        let bad = bytes(&[0xf4940000, 0, wait, 0xbf810000]);
        assert_eq!(
            execute(&bad, &[1], &[[1, 2]], [0, 0]).unwrap_err().detail,
            "pending LGKM at END"
        );
        let good = bytes(&[0xf4940000, 0, wait, 0xbd7d0000, 0xbf810000]);
        assert!(execute(&good, &[1], &[[1, 2]], [0, 0]).is_ok());
    }
}
#[test]
fn pending_source_destination_and_clock_overwrite() {
    for r in [0, 1] {
        for word in [
            0xbe820300 | r,
            0xbe800381 | (r << 16),
            0x80028100 | r,
            0x89028100 | r,
        ] {
            let code = bytes(&[0xf4940000, 0, word, 0xbf8cc07f, 0xbf810000]);
            assert!(execute(&code, &[1], &[[1, 2]], [0, 0]).is_err());
        }
    }
    let code = bytes(&[0xf4940000, 0, 0xf4940000, 0, 0xbf8cc07f, 0xbf810000]);
    let err = execute(&code, &[1, 2], &[[1, 2]; 2], [0, 0]).unwrap_err();
    assert_eq!(err.detail, "pending clock destination");
    assert_eq!(err.consumed_samples, 1);
}
#[test]
fn independent_alu_allowed_while_clock_pending() {
    let code = bytes(&[
        0xf4940000, 0, 0xbe8203c1, 0x80038202, 0xbf8cc07f, 0xbf810000,
    ]);
    assert_eq!(
        execute(&code, &[7], &[[1, 10]], [0, 2]).unwrap(),
        [7, 0, u32::MAX, 1]
    );
}
#[test]
fn scalar_aliases_wrap_and_single_literal() {
    let code = bytes(&[
        0xf4940000, 0, 0xbf8cc07f, 0x80008100, 0x89010100, 0x8902ff00, 0xaabbccdd, 0xbe830302,
        0xbf810000,
    ]);
    assert_eq!(
        execute(&code, &[0x12345678ffffffff], &[[1, u64::MAX - 1]], [0, 2]).unwrap(),
        [0, 0x12345678, 0xaabbccdd, 0xaabbccdd]
    );
}
#[test]
fn malformed_encodings_and_truncations() {
    let base = program(0);
    for len in 0..base.len() {
        assert!(execute(&base[..len], &[1], &[[1, 2]], [0, 0]).is_err());
    }
    for bit in (0..32).filter(|b| !(6..=12).contains(b)) {
        let code = bytes(&[0xf4940000 ^ (1 << bit), 0, 0xbf8cc07f, 0xbf810000]);
        assert!(
            execute(&code, &[1], &[[1, 2]], [0, 0]).is_err(),
            "bit {bit}"
        );
    }
    for bit in 0..32 {
        let code = bytes(&[0xf4940000, 1 << bit, 0xbf8cc07f, 0xbf810000]);
        assert!(execute(&code, &[1], &[[1, 2]], [0, 0]).is_err());
    }
    let mut trailing = base;
    trailing.extend(bytes(&[0xbf810000]));
    assert!(execute(&trailing, &[1], &[[1, 2]], [0, 0]).is_err());
}
#[test]
fn pair_and_operand_class_rejections() {
    for pair in 0..128 {
        if pair <= 30 && pair % 2 == 0 {
            continue;
        }
        assert!(execute(&program(pair), &[1], &[[1, 2]], [0, 0]).is_err());
    }
    for pair in [1, 3, 31, 32, 254, 255] {
        assert!(execute(&program(0), &[1], &[[1, 2]], [0, pair]).is_err());
    }
    for source in [32, 105, 106, 124, 125, 126, 127, 209, 235, 251, 253, 254] {
        let code = bytes(&[0xf4940000, 0, 0xbf8cc07f, 0xbe820300 | source, 0xbf810000]);
        assert!(execute(&code, &[1], &[[1, 2]], [0, 0]).is_err());
    }
}
#[test]
fn uninitialized_reads_and_output_reject() {
    for word in [0xbe820303, 0x80020300, 0x89020300] {
        let code = bytes(&[0xf4940000, 0, 0xbf8cc07f, word, 0xbf810000]);
        assert_eq!(
            execute(&code, &[1], &[[1, 2]], [0, 0]).unwrap_err().detail,
            "uninitialized scalar source"
        );
    }
    assert_eq!(
        execute(&program(0), &[1], &[[1, 2]], [0, 2])
            .unwrap_err()
            .detail,
        "uninitialized readback"
    );
}
#[test]
fn counts_and_limits() {
    assert!(execute(&bytes(&[0xbf810000]), &[], &[], [0, 0]).is_err());
    assert!(execute(&trace_program(17, true), &[1; 17], &[[1, 2]; 17], [0, 0]).is_err());
    let mut words = vec![0xbf8c3f70; 253];
    words.extend([0xf4940000, 0, 0xbf8cc07f, 0xbf810000]);
    assert!(execute(&bytes(&words), &[1], &[[1, 2]], [0, 0]).is_ok());
    words.insert(0, 0xbf8c3f70);
    assert!(execute(&bytes(&words), &[1], &[[1, 2]], [0, 0]).is_err());
    assert!(execute(&vec![0; 2052], &[1], &[[1, 2]], [0, 0]).is_err());
}

#[test]
fn equal_bracket_rejects_without_consuming_sample() {
    let err = execute(&program(0), &[7], &[[7, 7]], [0, 0]).unwrap_err();
    assert_eq!(err.detail, "invalid timestamp");
    assert_eq!(err.consumed_samples, 0);
    let err = execute(&trace_program(2, true), &[7, 8], &[[6, 9], [8, 8]], [0, 2]).unwrap_err();
    assert_eq!(err.detail, "invalid timestamp");
    assert_eq!(err.consumed_samples, 1);
}
#[test]
fn both_sop2_sources_literal_reject_before_execution() {
    for op in [0x8002ffff, 0x8902ffff] {
        let code = bytes(&[0xf4940000, 0, 0xbf8cc07f, op, 0x12345678, 0xbf810000]);
        let err = execute(&code, &[7], &[[6, 8]], [0, 2]).unwrap_err();
        assert_eq!(err.detail, "two literal sources");
        assert_eq!(err.consumed_samples, 0);
    }
}
