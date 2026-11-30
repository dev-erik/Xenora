// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../src/shared_memory.rs"]
mod shared_memory;
use shared_memory::{Config, permitted_outcomes, verify_output};
const END: u32 = 0xbf810000;
const LGKM: u32 = 0xbf8cc07f;
const BARRIER: u32 = 0xbf8a0000;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn atomic(add: bool, dst: u8, offset: u16) -> [u32; 2] {
    [
        0xd8000000 | (if add { 62 } else { 61 }) << 18 | u32::from(offset),
        u32::from(dst) << 24,
    ]
}
fn frame(initial: u32) -> Vec<u32> {
    let mut v: Vec<_> = (0..128).map(|i| 0xdead0000 + i).collect();
    v[64..80].fill(initial);
    v
}
fn sequence(ops: &[(bool, u8, u16)], barrier: bool) -> Vec<u32> {
    let mut w = vec![];
    for &(add, dst, offset) in ops {
        w.extend(atomic(add, dst, offset));
        w.push(LGKM);
        if barrier {
            w.push(BARRIER);
        }
    }
    w.push(END);
    w
}
fn outcomes(w: &[u32], input: &[u32]) -> Vec<Vec<Vec<u32>>> {
    permitted_outcomes(&bytes(w), input, Config::default()).unwrap()
}
#[test]
fn preoperation_broadcast_both_orders_endpoints_and_groups() {
    for offset in [0, 60] {
        for add in [false, true] {
            let w = sequence(&[(add, 3, offset)], false);
            let mut input = frame(256);
            input.extend(frame(512));
            let groups = outcomes(&w, &input);
            assert_eq!(groups.len(), 2);
            for (g, states) in groups.iter().enumerate() {
                assert_eq!(states.len(), 2);
                for state in states {
                    let initial = 256 + g as u32 * 256;
                    let mut old = [state[0], state[32]];
                    old.sort();
                    assert_eq!(
                        old,
                        if add {
                            [initial, initial + 32]
                        } else {
                            [initial - 32, initial]
                        }
                    );
                    assert!(state[..32].iter().all(|v| *v == state[0]));
                    assert!(state[32..64].iter().all(|v| *v == state[32]));
                    let mut expected = input[g * 128..g * 128 + 128].to_vec();
                    expected[..64].copy_from_slice(&state[..64]);
                    expected[64 + offset as usize / 4] =
                        if add { initial + 64 } else { initial - 64 };
                    assert_eq!(*state, expected);
                }
            }
            let mut actual = groups[0][0].clone();
            actual.extend(&groups[1][1]);
            verify_output(&bytes(&w), &input, &actual, Config::default()).unwrap();
            actual[1] ^= 1;
            assert!(verify_output(&bytes(&w), &input, &actual, Config::default()).is_err());
        }
    }
}
#[test]
fn interwave_communication_and_barrier_are_observable() {
    let input = frame(256);
    let ops = [(true, 4, 0), (false, 3, 0)];
    let free = outcomes(&sequence(&ops, false), &input);
    let fenced = outcomes(&sequence(&ops, true), &input);
    assert!(free[0].iter().any(|s| s[..64] == [288; 64]));
    assert!(!fenced[0].iter().any(|s| s[..64] == [288; 64]));
    assert_eq!(fenced[0].len(), 2);
    for s in &fenced[0] {
        let mut old = [s[0], s[32]];
        old.sort();
        assert_eq!(old, [288, 320]);
        assert_eq!(s[64], 256);
    }
    let mut impossible = input.clone();
    impossible[..64].fill(288);
    assert!(
        verify_output(
            &bytes(&sequence(&ops, true)),
            &input,
            &impossible,
            Config::default()
        )
        .is_err()
    );
}
#[test]
fn local_moves_capture_aliases_and_preservation() {
    let input = frame(1000);
    let mut w = sequence(&[(true, 4, 60)], false);
    let result = outcomes(&w, &input);
    assert_eq!(result[0].len(), 1);
    assert_eq!(&result[0][0][..64], &input[..64]);
    assert_eq!(&result[0][0][80..], &input[80..]);
    w.pop();
    w.extend([0x7e060302, END]);
    assert_eq!(
        &outcomes(&w, &input)[0][0][..64],
        &(0..64).collect::<Vec<u32>>()
    );
    let mut w = sequence(&[(true, 4, 0)], false);
    w.pop();
    w.extend([0x7e0602ff, 0xdeadbeef, END]);
    assert_eq!(&outcomes(&w, &input)[0][0][..64], &[0xdeadbeef; 64]);
    let mut w = atomic(true, 4, 0).to_vec();
    w.extend([LGKM, 0x7e060304, 0x7e080280, END]);
    let result = outcomes(&w, &input);
    assert_eq!(result[0].len(), 2);
    assert!(
        result[0]
            .iter()
            .all(|s| s[..64].contains(&1000) && s[..64].contains(&1032))
    );
    for dst in [2, 3, 255] {
        let mut w = atomic(true, dst, 0).to_vec();
        w.extend([LGKM, 0x7e060300 | u32::from(dst), END]);
        assert_eq!(outcomes(&w, &input)[0].len(), 2);
    }
}
#[test]
fn waits_and_pending_hazards() {
    let input = frame(256);
    for wait in [0xbf8c3f70, 0xbc7d0000, 0xbbfd0000, 0xbcfd0000] {
        let mut w = atomic(true, 3, 0).to_vec();
        w.extend([wait, END]);
        assert!(
            permitted_outcomes(&bytes(&w), &input, Config::default())
                .unwrap_err()
                .to_string()
                .contains("pending")
        );
        w.pop();
        w.extend([0xbd7d0000, END]);
        assert_eq!(outcomes(&w, &input)[0].len(), 2);
    }
    for suffix in [
        vec![BARRIER, END],
        vec![0x7e080303, LGKM, END],
        vec![0x7e060280, LGKM, END],
        vec![atomic(true, 4, 60)[0], atomic(true, 4, 60)[1], LGKM, END],
    ] {
        let mut w = atomic(true, 3, 0).to_vec();
        w.extend(suffix);
        assert!(permitted_outcomes(&bytes(&w), &input, Config::default()).is_err());
    }
}
#[test]
fn malformed_input_reserved_fields_and_explicit_state_limit() {
    let w = sequence(&[(true, 3, 0)], false);
    let code = bytes(&w);
    let input = frame(256);
    for size in [0, 1, 32, 63, 65, 128, 256] {
        assert!(
            permitted_outcomes(
                &code,
                &input,
                Config {
                    workgroup_size: size,
                    ..Config::default()
                }
            )
            .is_err()
        );
    }
    for n in [0, 1, 64, 127, 129, 4097] {
        assert!(permitted_outcomes(&code, &vec![256; n], Config::default()).is_err());
    }
    for n in 0..code.len() {
        assert!(permitted_outcomes(&code[..n], &input, Config::default()).is_err());
    }
    for bit in [0, 1, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17] {
        let mut bad = w.clone();
        bad[0] ^= 1 << bit;
        assert!(permitted_outcomes(&bytes(&bad), &input, Config::default()).is_err());
    }
    for bit in 0..24 {
        let mut bad = w.clone();
        bad[1] ^= 1 << bit;
        assert!(permitted_outcomes(&bytes(&bad), &input, Config::default()).is_err());
    }
    for dst in [0, 1] {
        let mut bad = atomic(true, dst, 0).to_vec();
        bad.extend([LGKM, END]);
        assert!(permitted_outcomes(&bytes(&bad), &input, Config::default()).is_err());
    }
    for bad in [
        vec![END],
        vec![BARRIER, END],
        vec![0x7e060204, END],
        vec![0x7e0602ff],
        vec![0xbf820000, END],
        vec![0xbf8a0001, END],
        vec![0xbd7d0001, END],
        vec![0xbf8cc17f, END],
    ] {
        assert!(permitted_outcomes(&bytes(&bad), &input, Config::default()).is_err());
    }
    let mut after = code.clone();
    after.extend(END.to_le_bytes());
    assert!(permitted_outcomes(&after, &input, Config::default()).is_err());
    assert!(permitted_outcomes(&code, &frame(u32::MAX - 63), Config::default()).is_err());
    assert!(
        permitted_outcomes(
            &bytes(&sequence(&[(false, 3, 0)], false)),
            &frame(63),
            Config::default()
        )
        .is_err()
    );
    for max_states in [0, 1] {
        assert!(
            permitted_outcomes(
                &code,
                &input,
                Config {
                    max_states,
                    ..Config::default()
                }
            )
            .unwrap_err()
            .to_string()
            .contains("state limit")
        );
    }
    assert!(verify_output(&code, &input, &input[..127], Config::default()).is_err());
}

#[test]
fn all_counters_have_independent_addresses_and_bounds() {
    let mut input = frame(1024);
    for counter in 0..16 {
        input[64 + counter] = 1024 + counter as u32 * 128;
    }
    for counter in 0..16 {
        let w = sequence(&[(true, 3, (counter * 4) as u16)], false);
        for actual in &outcomes(&w, &input)[0] {
            let mut old = [actual[0], actual[32]];
            old.sort();
            assert_eq!(old, [input[64 + counter], input[64 + counter] + 32]);
            for c in 0..16 {
                assert_eq!(
                    actual[64 + c],
                    input[64 + c] + if c == counter { 64 } else { 0 }
                );
            }
        }
    }
    let append = bytes(&sequence(&[(true, 3, 60)], false));
    let consume = bytes(&sequence(&[(false, 3, 60)], false));
    let mut boundary = frame(0);
    boundary[79] = u32::MAX - 64;
    assert_eq!(
        permitted_outcomes(&append, &boundary, Config::default()).unwrap()[0][0][79],
        u32::MAX
    );
    boundary[79] = 64;
    assert_eq!(
        permitted_outcomes(&consume, &boundary, Config::default()).unwrap()[0][0][79],
        0
    );
    // A different counter's initial value must not rescue the selected counter.
    boundary[64] = 1024;
    boundary[79] = 63;
    assert!(permitted_outcomes(&consume, &boundary, Config::default()).is_err());
    let mut full = vec![];
    for group in 0..32 {
        full.extend(frame(128 + group * 64));
    }
    let groups = permitted_outcomes(&append, &full, Config::default()).unwrap();
    assert_eq!(groups.len(), 32);
    let actual: Vec<_> = groups
        .iter()
        .enumerate()
        .flat_map(|(g, states)| states[g % 2].clone())
        .collect();
    verify_output(&append, &full, &actual, Config::default()).unwrap();
    let mut broken = actual.clone();
    broken[80] ^= 1;
    assert!(verify_output(&append, &full, &broken, Config::default()).is_err());
    full.extend(frame(128));
    assert!(permitted_outcomes(&append, &full, Config::default()).is_err());
}

#[test]
fn final_counter_and_per_wave_returns_remain_correlated() {
    // A counter distinct from the output-producing operation remains observable
    // in the frame, and both waves must contribute exactly once to each counter.
    let input = frame(256);
    let w = sequence(&[(true, 4, 0), (false, 3, 60)], true);
    let allowed = outcomes(&w, &input);
    assert_eq!(allowed[0].len(), 2);
    for state in &allowed[0] {
        assert_eq!(state[64], 320);
        assert_eq!(state[79], 192);
    }
    let mut forged = allowed[0][0].clone();
    forged[32..64].copy_from_slice(&allowed[0][1][32..64]);
    assert!(verify_output(&bytes(&w), &input, &forged, Config::default()).is_err());
    let mut wrong_counter = allowed[0][0].clone();
    wrong_counter[64] -= 32;
    assert!(verify_output(&bytes(&w), &input, &wrong_counter, Config::default()).is_err());
}

#[test]
fn scalar_exec_other_memory_and_limits_are_explicitly_rejected() {
    let input = frame(256);
    for first in [
        0x7e060200, 0xbe800080, 0xbe80007e, 0xd8000000, 0xf0001100, 0xbf8c0000,
    ] {
        let mut w = vec![first];
        w.extend(sequence(&[(true, 3, 0)], false));
        assert!(permitted_outcomes(&bytes(&w), &input, Config::default()).is_err());
    }
    let mut too_long = vec![0xbf8c3f70; 256];
    too_long.extend(sequence(&[(true, 3, 0)], false));
    assert!(permitted_outcomes(&bytes(&too_long), &input, Config::default()).is_err());
    // Conservative admission rejects possible consumption without relying on
    // a preceding append to rescue it, matching the explicit bounded ABI.
    let w = sequence(&[(true, 4, 0), (false, 3, 0)], true);
    assert!(permitted_outcomes(&bytes(&w), &frame(0), Config::default()).is_err());
}
