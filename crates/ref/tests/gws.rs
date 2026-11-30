// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_ref::gws::execute;

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
const END: u32 = 0xbf810000;
const WAIT: u32 = 0xbf8cc07f;
fn mov(dst: u32, value: u32) -> u32 {
    0x7e000200 | dst << 17 | (128 + value)
}
fn ds(op: u32, r: u32) -> u32 {
    0xd8020000 | op << 18 | r
}
fn input() -> [[u32; 32]; 3] {
    std::array::from_fn(|w| {
        std::array::from_fn(|l| 0xa5000000 | ((w as u32) << 16) | ((l as u32) * 257))
    })
}
fn run(a: &[u32], b: &[u32], c: &[u32], budget: u32) -> [u32; 160] {
    execute([&bytes(a), &bytes(b), &bytes(c)], &input(), budget).unwrap()
}
#[test]
fn init_preserves_every_lane_and_reports_exact_steps() {
    let out = run(&[mov(4, 0), ds(25, 0), 4, WAIT, END], &[END], &[END], 64);
    assert_eq!(&out[..96], input().as_flattened());
    assert_eq!(
        &out[96..112],
        &[0, 6, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(&out[112..124], &[4, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1]);
    assert_eq!(&out[124..], &[0; 36]);
}
#[test]
fn budget_checks_completion_first() {
    let a = [mov(4, 1), ds(25, 0), 4, WAIT, END];
    assert_eq!(run(&a, &[END], &[END], 6)[96], 0);
    let out = run(&a, &[END], &[END], 5);
    assert_eq!(&out[96..98], &[2, 5]);
    assert_eq!(&out[112..116], &[3, 0, 0, 0]);
}
#[test]
fn unmatched_acquire_deadlocks_without_mutating_data() {
    let out = run(
        &[mov(4, 0), ds(25, 0), 4, WAIT, ds(28, 0), 0, WAIT, END],
        &[END],
        &[END],
        64,
    );
    assert_eq!(&out[96..105], &[1, 6, 0, 0, 1, 1, 1, 0, 0]);
    assert_eq!(&out[112..116], &[4, 1, 0, 0]);
    assert_eq!(&out[..96], input().as_flattened());
}
#[test]
fn dynamic_bad_value_and_uninitialized_resource_are_not_decode_errors() {
    let invalid_value = run(&[mov(4, 2), ds(25, 0), 4, WAIT, END], &[END], &[END], 64);
    assert_eq!(&invalid_value[96..98], &[4, 4]);
    assert_eq!(&invalid_value[112..116], &[1, 0, 0, 0]);
    assert_eq!(&invalid_value[98..112], &[0; 14]);
    let invalid_state = run(&[ds(26, 0), 0, WAIT, END], &[END], &[END], 64);
    assert_eq!(&invalid_state[96..98], &[3, 1]);
    assert_eq!(&invalid_state[112..124], &[0; 12]);
    assert_eq!(&invalid_state[..96], input().as_flattened());
}
#[test]
fn wrong_waits_cannot_discharge_pending() {
    for wait in [0xbf8c3f70, 0xbc7d0000, 0xbbfd0000, 0xbcfd0000] {
        let a = bytes(&[mov(4, 0), ds(25, 0), 4, wait, END]);
        let e = bytes(&[END]);
        assert!(execute([&a, &e, &e], &input(), 64).is_err());
        let a = bytes(&[mov(4, 0), ds(25, 0), 4, wait, WAIT, END]);
        assert_eq!(execute([&a, &e, &e], &input(), 64).unwrap()[96], 0);
    }
}
#[test]
fn canonical_encoding_and_register_admission() {
    let e = bytes(&[END]);
    for words in [
        vec![ds(25, 0) & !0x20000, 3, WAIT, END],
        vec![ds(25, 0) | 0x10000, 3, WAIT, END],
        vec![ds(25, 2), 3, WAIT, END],
        vec![ds(25, 0), 0x103, WAIT, END],
        vec![ds(26, 1), 0, WAIT, END],
        vec![ds(29, 0), 3, WAIT, END],
        vec![ds(25, 0), 7, WAIT, END],
        vec![ds(25, 0), 3, END],
        vec![ds(25, 0), 3, WAIT, END, END],
        vec![mov(0, 1), ds(25, 0), 3, WAIT, END],
    ] {
        assert!(
            execute([&bytes(&words), &e, &e], &input(), 64).is_err(),
            "{words:x?}"
        );
    }
    assert!(execute([&e, &e, &e], &input(), 64).is_err());
    assert!(execute([&e, &e, &e], &input(), 0).is_err());
    assert!(execute([&e, &e, &e], &input(), 4097).is_err());
    for n in 0..8 {
        let a = bytes(&[ds(25, 0), 3]);
        assert!(execute([&a[..n], &e, &e], &input(), 64).is_err());
    }
}

// Four MOVs in consumers establish initialization and its LGKM acknowledgement
// before either consumer issues. These are real scheduled instructions.
fn delayed(op: u32, r: u32) -> Vec<u32> {
    vec![
        mov(4, 1),
        mov(5, 0),
        mov(5, 0),
        mov(5, 0),
        ds(op, r),
        if op == 29 { 4 } else { 0 },
        WAIT,
        END,
    ]
}
#[test]
fn fifo_bulk_releases_consume_once_and_retain_only_unused_credit() {
    for credit in 0..=3 {
        let producer = [
            mov(4, 0),
            ds(25, 0),
            4,
            WAIT,
            mov(4, credit),
            mov(5, 0),
            ds(27, 0),
            4,
            WAIT,
            END,
        ];
        let consumer = delayed(28, 0);
        let out = run(&producer, &consumer, &consumer, 128);
        assert_eq!(out[96], if credit < 2 { 1 } else { 0 });
        assert_eq!(out[98], credit.saturating_sub(2));
        assert_eq!(
            out[101],
            match credit {
                0 => 6,
                1 => 4,
                _ => 0,
            }
        );
        assert_eq!(out[102], 2);
        assert_eq!(out[103], credit.min(2));
        assert_eq!(&out[..96], input().as_flattened());
    }
}
#[test]
fn release_all_drains_queue_and_positive_counter_rejects() {
    let p = [
        mov(4, 0),
        ds(25, 0),
        4,
        WAIT,
        mov(5, 0),
        mov(5, 0),
        ds(24, 0),
        0,
        WAIT,
        END,
    ];
    let c = delayed(28, 0);
    let out = run(&p, &c, &c, 128);
    assert_eq!(out[96], 0);
    assert_eq!(&out[98..105], &[0, 0, 1, 0, 2, 2, 0]);
    let out = run(
        &[mov(4, 1), ds(25, 0), 4, WAIT, ds(24, 0), 0, WAIT, END],
        &[END],
        &[END],
        64,
    );
    assert_eq!(out[96], 3);
    assert_eq!(out[98], 1);
}
#[test]
fn three_barrier_generations_preserve_data_and_latched_completion() {
    let producer = [mov(4, 1), ds(25, 1), 4, WAIT, END];
    let mut c = delayed(29, 1);
    c.pop();
    c.extend([ds(29, 1), 4, WAIT, ds(29, 1), 4, WAIT, END]);
    let out = run(&producer, &c, &c, 128);
    assert_eq!(&out[96..98], &[0, 26]);
    assert_eq!(&out[105..112], &[1, 1, 1, 0, 6, 6, 3]);
    assert_eq!(&out[..96], input().as_flattened());
    // An unmatched participant cannot complete merely by decrementing to zero.
    let out = run(&producer, &delayed(29, 1), &[END], 128);
    assert_eq!(out[96], 1);
    assert_eq!(&out[105..112], &[0, 0, 1, 2, 1, 0, 0]);
}
#[test]
fn barrier_participant_stream_limit_is_static() {
    let a = bytes(&[ds(29, 1), 3, WAIT, END]);
    assert!(execute([&a, &a, &a], &input(), 128).is_err());
}
#[test]
fn barrier_init_zero_and_two_are_invalid_without_resource_mutation() {
    for value in [0, 2] {
        let out = run(
            &[mov(4, value), ds(25, 1), 4, WAIT, END],
            &[END],
            &[END],
            128,
        );
        assert_eq!(&out[96..98], &[4, 4]);
        assert_eq!(&out[98..112], &[0; 14]);
        assert_eq!(&out[112..116], &[1, 0, 0, 0]);
        assert_eq!(&out[..96], input().as_flattened());
    }
}
#[test]
fn semaphore_init_zero_and_one_remain_admitted() {
    for value in [0, 1] {
        let out = run(
            &[mov(4, value), ds(25, 0), 4, WAIT, END],
            &[END],
            &[END],
            128,
        );
        assert_eq!(&out[96..98], &[0, 6]);
        assert_eq!(&out[98..105], &[value, 0, 1, 0, 0, 0, 0]);
        assert_eq!(&out[..96], input().as_flattened());
    }
}

#[test]
fn first_lane_only_and_vector_copy_preserve_distinct_payloads() {
    let a = bytes(&[ds(25, 0), 3, WAIT, 0x7e080302, ds(27, 0), 4, WAIT, END]);
    let e = bytes(&[END]);
    let mut data = input();
    data[0][0] = 1;
    let out = execute([&a, &e, &e], &data, 128).unwrap();
    assert_eq!(out[96], 0);
    assert_eq!(out[98], 1);
    assert_eq!(&out[..96], data.as_flattened());
}
#[test]
fn ready_but_undrained_init_cannot_be_reset() {
    // W0 INIT at turn2, W1 INIT immediately after it, before W0 LGKM.
    let a = [mov(4, 0), ds(25, 0), 4, WAIT, END];
    let out = run(&a, &a, &[END], 128);
    assert_eq!(out[96], 3);
    assert_eq!(&out[112..116], &[2, 1, 1, 0]);
    assert_eq!(out[97], 5);
    assert_eq!(&out[116..120], &[1, 0, 0, 0]);
}

#[test]
fn both_resources_are_reported_and_nonzero_offsets_do_not_alias() {
    let producer = [
        mov(4, 0),
        ds(25, 0),
        4,
        WAIT,
        mov(4, 1),
        ds(25, 1),
        4,
        WAIT,
        END,
    ];
    let mut c = vec![mov(4, 1); 7];
    c.extend([ds(29, 1), 4, WAIT, END]);
    let out = run(&producer, &c, &c, 128);
    assert_eq!(out[96], 0);
    assert_eq!(&out[98..105], &[0, 0, 1, 0, 0, 0, 0]);
    assert_eq!(&out[105..112], &[1, 1, 1, 0, 2, 2, 1]);
}
#[test]
fn literal_is_one_instruction_and_same_register_copy_is_defined() {
    let a = [0x7e0802ff, 1, ds(25, 0), 4, WAIT, 0x7e060303, END];
    let out = run(&a, &[END], &[END], 7);
    assert_eq!(&out[96..98], &[0, 7]);
    assert_eq!(out[112], 5);
    assert_eq!(&out[..96], input().as_flattened());
}
#[test]
fn malformed_lengths_instruction_limits_and_pending_moves_reject() {
    let end = bytes(&[END]);
    let valid = bytes(&[mov(4, 0), ds(25, 0), 4, WAIT, END]);
    for size in 0..valid.len() {
        assert!(execute([&valid[..size], &end, &end], &input(), 64).is_err());
    }
    let mut too_many = vec![mov(4, 0); 253];
    too_many.extend([ds(25, 0), 4, WAIT, END]);
    assert!(execute([&bytes(&too_many), &end, &end], &input(), 64).is_ok());
    too_many.insert(0, mov(4, 0));
    assert!(execute([&bytes(&too_many), &end, &end], &input(), 64).is_err());
    for second in [mov(4, 0), ds(26, 0)] {
        let a = bytes(&[ds(25, 0), 3, second, 0, WAIT, END]);
        assert!(execute([&a, &end, &end], &input(), 64).is_err());
    }
}
