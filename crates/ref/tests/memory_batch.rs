// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "support/memory_batch.rs"]
mod cases;
use xenora_ref::{WaveConfig, WaveLaunch, WaveSize, execute, execute_with_wave_config};
#[test]
fn fixed_global_load_store_known_answer() {
    // global_load_dword v3,v[0:1],off; vmcnt(0);
    // global_store_dword v[0:1],v3,off offset:4; vscnt(0); end.
    let code = cases::words_bytes(&[
        0xdc308000,
        0x037d0000,
        cases::VM,
        0xdc708004,
        0x007d0300,
        cases::VS,
        cases::END,
    ]);
    let mut input = vec![0x55667788; 24];
    input[0] = 0x12345678;
    let mut expected = input.clone();
    expected[1] = 0x12345678;
    assert_eq!(execute(&code, &input).unwrap(), expected);
}
#[test]
fn fifty_forms_widths_sign_halves_last_fit_and_lane_frames() {
    assert_eq!(cases::forms().len(), 50);
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes) {
            assert_eq!(
                execute(&c.code, &c.input).unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
            if lanes == 64 {
                assert_eq!(
                    execute_with_wave_config(
                        &c.code,
                        &c.input,
                        WaveConfig {
                            size: WaveSize::Wave64,
                            launch: WaveLaunch::FullWavesRequired
                        }
                    )
                    .unwrap(),
                    c.expected,
                    "{}",
                    c.label
                );
            }
        }
    }
}

fn check(w: &[u32], input: &[u32]) -> Vec<u32> {
    execute(&cases::words_bytes(w), input).unwrap()
}
fn reject(w: &[u32]) {
    assert!(
        execute(&cases::words_bytes(w), &cases::input(1)).is_err(),
        "accepted {w:x?}"
    );
}
#[test]
fn flat_global_overlap_and_store_source_capture() {
    let mut w = vec![];
    cases::mov(&mut w, 3, 0x11223344);
    w.extend(cases::memory(0, 28, 3, 0));
    cases::mov(&mut w, 3, 0xaabbccdd); // Store owns the issued bytes, not the later VGPR value.
    w.extend([cases::LGKM, cases::VS]);
    w.extend(cases::memory(2, 12, 4, 0));
    w.push(cases::VM_ALT);
    w.extend(cases::memory(2, 28, 4, 4));
    w.extend([cases::VS, cases::END]);
    let input = cases::input(13);
    let mut expected = input.clone();
    for frame in expected.as_chunks_mut::<24>().0.iter_mut() {
        frame[0] = 0x11223344;
        frame[1] = 0x11223344;
    }
    assert_eq!(check(&w, &input), expected);
}
#[test]
fn scratch_offset_and_fixed_signed_d16_results() {
    let mut w = vec![];
    cases::mov(&mut w, 2, 8);
    w.extend(cases::memory(1, 9, 3, -7));
    w.push(cases::VM);
    w.extend(cases::memory(2, 28, 3, 0));
    w.push(cases::VS);
    cases::mov(&mut w, 4, 0x12345678);
    w.extend(cases::memory(2, 35, 4, 0));
    w.push(cases::VM);
    w.extend(cases::memory(2, 28, 4, 4));
    w.extend([cases::VS, cases::END]);
    let mut input = cases::input(1);
    input[16] = 0x11228033;
    let mut expected = input.clone();
    expected[0] = 0xffffff80;
    expected[1] = 0xff805678;
    assert_eq!(check(&w, &input), expected);
}
#[test]
fn load_pending_range_is_reserved_and_all_memory_serialized() {
    for f in cases::forms().into_iter().filter(|f| !f.store) {
        for i in 0..f.bytes.div_ceil(4) {
            let mut prefix = vec![];
            for j in 0..4 {
                cases::mov(&mut prefix, 3 + j, 0);
            }
            prefix.extend(cases::memory(f.segment, f.op, 3, 0));
            let mut read = prefix.clone();
            cases::copy(&mut read, 10, 3 + i as u32);
            cases::wait(&mut read, f.segment, false);
            read.push(cases::END);
            reject(&read);
            let mut write = prefix.clone();
            cases::mov(&mut write, 3 + i as u32, 1);
            cases::wait(&mut write, f.segment, false);
            write.push(cases::END);
            reject(&write);
            let mut next = prefix;
            next.extend(cases::memory(2, 12, 10, 0));
            cases::wait(&mut next, f.segment, false);
            next.push(cases::END);
            reject(&next);
        }
    }
}
#[test]
fn waits_must_match_and_flat_needs_both_in_either_order() {
    for segment in [0, 1, 2] {
        for store in [false, true] {
            if segment == 1 && store {
                continue;
            }
            let mut prefix = vec![];
            cases::mov(&mut prefix, 3, 0x12345678);
            prefix.extend(cases::memory(segment, if store { 28 } else { 12 }, 3, 0));
            for waits in [
                vec![],
                vec![if store { cases::VM } else { cases::VS }],
                vec![cases::LGKM],
            ] {
                let mut w = prefix.clone();
                w.extend(waits);
                w.push(cases::END);
                reject(&w);
            }
            if segment == 0 {
                let required = if store { cases::VS } else { cases::VM };
                let mut wrong = prefix.clone();
                wrong.extend([required, cases::END]);
                reject(&wrong);
                for waits in [[required, cases::LGKM], [cases::LGKM, required]] {
                    let mut w = prefix.clone();
                    w.extend(waits);
                    w.push(cases::END);
                    check(&w, &cases::input(1));
                }
            }
            let mut next = prefix;
            next.extend(cases::memory(2, 12, 7, 0));
            next.extend([cases::VM, cases::VS, cases::LGKM, cases::END]);
            reject(&next);
        }
    }
}
#[test]
fn complete_spans_alignment_and_register_boundaries_fail_closed() {
    for f in cases::forms() {
        let limit = if f.segment == 1 { 32 } else { 64 };
        for offset in [limit - f.bytes + 1, limit, 4095] {
            let mut w = vec![];
            for d in 3..7 {
                cases::mov(&mut w, d, 0);
            }
            w.extend(cases::memory(f.segment, f.op, 3, offset as i16));
            cases::wait(&mut w, f.segment, f.store);
            w.push(cases::END);
            reject(&w);
        }
        if f.bytes > 1 {
            let mut w = vec![];
            for d in 3..7 {
                cases::mov(&mut w, d, 0);
            }
            w.extend(cases::memory(f.segment, f.op, 3, 1));
            cases::wait(&mut w, f.segment, f.store);
            w.push(cases::END);
            reject(&w);
        }
        for d in [0, 1, 2] {
            let mut w = cases::memory(f.segment, f.op, d, 0);
            cases::wait(&mut w, f.segment, f.store);
            w.push(cases::END);
            reject(&w);
        }
        if f.bytes > 4 {
            let w = cases::memory(f.segment, f.op, 255, 0);
            assert!(xenora_ref::decode(&cases::words_bytes(&w)).is_err());
        }
    }
}
#[test]
fn address_contract_and_unknown_data_are_rejected() {
    for segment in [0, 1, 2] {
        let good = cases::memory(segment, 12, 3, 0);
        for addr in [1, 3, 254, 255] {
            let mut w = good.clone();
            w[1] = (w[1] & !255) | addr;
            cases::wait(&mut w, segment, false);
            w.push(cases::END);
            reject(&w);
        }
    }
    for (dst, src) in [(0, 128), (1, 128), (3, 256), (3, 257), (2, 259), (3, 8)] {
        let mut w = vec![0x7e000200 | dst << 17 | src];
        w.extend(cases::memory(2, 12, 4, 0));
        w.extend([cases::VM, cases::END]);
        reject(&w);
    }
    for op in [24, 28, 32, 33, 34, 35, 36, 37] {
        let mut w = cases::memory(2, op, 3, 0);
        cases::wait(&mut w, 2, (24..=31).contains(&op));
        w.push(cases::END);
        reject(&w);
    }
    let mut w = vec![];
    cases::mov(&mut w, 2, u32::MAX);
    w.extend(cases::memory(1, 8, 3, 1));
    w.extend([cases::VM, cases::END]);
    reject(&w);
}
#[test]
fn malformed_raw_memory_and_noncanonical_fields() {
    for f in cases::forms() {
        let good = cases::memory(f.segment, f.op, 3, 0);
        let bytes = cases::words_bytes(&good);
        for cut in 1..8 {
            assert!(xenora_ref::decode(&bytes[..cut]).is_err());
        }
        for bit in [12, 13, 16, 17, 25] {
            let mut w = good.clone();
            w[0] ^= 1 << bit;
            assert!(xenora_ref::decode(&cases::words_bytes(&w)).is_err());
        }
        for field in [0u32, 106, 127] {
            let mut w = good.clone();
            w[1] = (w[1] & !(127 << 16)) | field << 16;
            assert!(xenora_ref::decode(&cases::words_bytes(&w)).is_err());
        }
        let mut w = good.clone();
        w[1] |= 1 << 23;
        assert!(xenora_ref::decode(&cases::words_bytes(&w)).is_err());
        let mut w = good;
        w[1] |= if f.store { 1 << 24 } else { 1 << 8 };
        assert!(xenora_ref::decode(&cases::words_bytes(&w)).is_err());
    }
    for (seg, op) in [(3, 8), (1, 14), (1, 24), (0, 16), (2, 48)] {
        assert!(xenora_ref::decode(&cases::words_bytes(&cases::memory(seg, op, 3, 0))).is_err());
    }
}
#[test]
fn sidecar_rejects_other_instructions_and_invalid_termination() {
    let mut good = cases::memory(2, 12, 3, 0);
    good.extend([cases::VM, cases::END]);
    for other in [0xbf820000, 0xbefe0380, 0x7e060208, 0xe0302000] {
        let mut w = vec![other];
        if other == 0xe0302000 {
            w.push(0x80000400);
        }
        w.extend(&good);
        reject(&w);
    }
    let mut w = good.clone();
    w.push(cases::END);
    reject(&w);
    let mut w = vec![cases::END];
    w.extend(&good);
    reject(&w);
    let mut w = good;
    w.pop();
    reject(&w);
}
#[test]
fn input_words_are_frames_and_full_waves_count_logical_lanes() {
    let mut w = cases::memory(2, 12, 3, 0);
    w.extend([cases::VM, cases::END]);
    let code = cases::words_bytes(&w);
    for n in [0, 1, 23, 25, 4096, 4104] {
        assert!(execute(&code, &vec![0; n]).is_err(), "words={n}");
    }
    assert!(execute(&code, &vec![0; 4080]).is_ok());
    for (size, lanes) in [(WaveSize::Wave32, 32), (WaveSize::Wave64, 64)] {
        let config = WaveConfig {
            size,
            launch: WaveLaunch::FullWavesRequired,
        };
        assert!(execute_with_wave_config(&code, &cases::input(lanes), config).is_ok());
        assert!(execute_with_wave_config(&code, &cases::input(lanes / 2), config).is_err());
    }
    assert!(
        execute_with_wave_config(
            &code,
            &cases::input(64),
            WaveConfig {
                size: WaveSize::Wave64,
                launch: WaveLaunch::PartialAllowed
            }
        )
        .is_err()
    );
}

#[test]
fn shared_interactions_and_negatives() {
    for lanes in [1, 13, 32, 64] {
        for c in cases::interaction_cases(lanes) {
            assert_eq!(
                execute(&c.code, &c.input).unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
        }
    }
    for c in cases::negative_cases() {
        assert!(execute(&c.code, &c.input).is_err(), "accepted {}", c.label);
    }
}
#[test]
fn flat_bit11_is_rejected_by_raw_decode() {
    for f in cases::forms().into_iter().filter(|f| f.segment == 0) {
        let mut w = cases::memory(0, f.op, 3, 0);
        w[0] |= 1 << 11;
        assert!(
            xenora_ref::decode(&cases::words_bytes(&w)).is_err(),
            "{f:?}"
        );
    }
}
