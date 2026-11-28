// SPDX-License-Identifier: GPL-3.0-or-later
//! Compute admission tests for bounded TRIG_PREOP; no GPU execution here.
use xenora_shader::{Architecture::Gfx1030, compile};

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn setup(selector: u32) -> Vec<u32> {
    vec![
        0x7e0202ff, 0x12345678, 0x7e0402ff, 0x434abcde, 0x7e0602ff, selector,
    ]
}

fn finish(mut words: Vec<u32>, dst: u32, high: bool) -> Vec<u8> {
    words.extend([
        0xe0702000,
        0x80010000 | (dst + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    bytes(&words)
}

fn trig(words: &mut Vec<u32>, dst: u32) {
    words.extend([0xd5740000 | dst, 257 | 259 << 9 | 128 << 18]);
}

#[test]
fn known_masked_selectors_and_overlapping_pairs_are_admitted() {
    for selector in [0, 1, 2, 32, 33, 34] {
        for dst in 1..=4 {
            for high in [false, true] {
                let mut words = setup(selector);
                trig(&mut words, dst);
                let shader = compile(Gfx1030, &finish(words, dst, high)).unwrap();
                assert!(shader.disassembly.contains("v_trig_preop_f64"));
                assert!(shader.msl.contains("xenora_wide_math(372u"));
            }
        }
    }
}

#[test]
fn unsupported_masked_selectors_are_rejected() {
    for selector in [3, 31, u32::MAX, 35, 63] {
        let mut words = setup(selector);
        trig(&mut words, 4);
        assert!(
            compile(Gfx1030, &finish(words, 4, false)).is_err(),
            "selector={selector}"
        );
    }
}

#[test]
fn runtime_selector_is_rejected_even_after_load_wait() {
    for wait in [0xbf8c3f70, 0xbc7d0000] {
        let mut words = setup(0);
        words.extend([0xe0302000, 0x80000300, wait]);
        trig(&mut words, 4);
        assert!(compile(Gfx1030, &finish(words, 4, false)).is_err());
    }
    // v0 is initialized but lane-dependent, so it is not a known selector.
    let mut words = setup(0);
    words.extend([0xd5740004, 257 | 256 << 9 | 128 << 18]);
    assert!(compile(Gfx1030, &finish(words, 4, false)).is_err());
}

#[test]
fn source_pair_and_scalar_selector_must_be_initialized() {
    for omitted in 0..3 {
        let mut words = setup(0);
        words.drain(omitted * 2..omitted * 2 + 2);
        trig(&mut words, 4);
        assert!(
            compile(Gfx1030, &finish(words, 4, false)).is_err(),
            "missing operand word={omitted}"
        );
    }
    // v4 is deliberately absent: src1 is scalar and must not read v3:v4.
    let mut words = setup(2);
    trig(&mut words, 4);
    assert!(compile(Gfx1030, &finish(words, 4, true)).is_ok());
}

#[test]
fn pending_source_or_destination_word_is_rejected_and_wait_repairs_pair() {
    for reg in 1..=5 {
        let mut words = setup(1);
        words.extend([0xe0302000, 0x80000000 | reg << 8]);
        let mut waited = words.clone();
        trig(&mut words, 4);
        assert!(
            compile(Gfx1030, &finish(words, 4, false)).is_err(),
            "pending v{reg}"
        );
        waited.push(0xbf8c3f70);
        trig(&mut waited, 4);
        // A waited load initializes a pair word, but cannot prove a selector.
        assert_eq!(
            compile(Gfx1030, &finish(waited, 4, true)).is_ok(),
            reg != 3,
            "waited v{reg}"
        );
    }
}

#[test]
fn partial_exec_preserves_initialized_pairs_and_rejects_missing_old_words() {
    for dst in 1..=4 {
        for high in [false, true] {
            let mut words = setup(1);
            words.push(0xbefe0381); // EXEC = lane zero
            trig(&mut words, dst);
            words.push(0xbefe03c1); // full EXEC for store
            assert_eq!(
                compile(Gfx1030, &finish(words, dst, high)).is_ok(),
                dst <= 2
            );
        }
    }
    // Once both old destination words exist, partial and empty EXEC are legal.
    for mask in [0, 1, 0x80000000, 0x55555555] {
        let mut words = setup(2);
        words.extend([
            0x7e0802ff, 0xdeadbeef, 0x7e0a02ff, 0xcafebabe, 0xbefe03ff, mask,
        ]);
        trig(&mut words, 4);
        words.push(0xbefe03c1);
        assert!(compile(Gfx1030, &finish(words, 4, true)).is_ok());
    }
}

#[test]
fn modifiers_and_non_vector_sources_are_rejected() {
    for modifier in [1 << 8, 1 << 9, 1 << 15] {
        // abs src0/src1, clamp
        let mut words = setup(0);
        words.extend([0xd5740004 | modifier, 257 | 259 << 9 | 128 << 18]);
        assert!(compile(Gfx1030, &finish(words, 4, false)).is_err());
    }
    for modifier in [1 << 27, 2 << 27, 3 << 27, 1 << 29, 1 << 30] {
        // omod, neg
        let mut words = setup(0);
        words.extend([0xd5740004, 257 | 259 << 9 | 128 << 18 | modifier]);
        assert!(compile(Gfx1030, &finish(words, 4, false)).is_err());
    }
    for sources in [128 | 259 << 9 | 128 << 18, 257 | 128 << 9 | 128 << 18] {
        let mut words = setup(0);
        words.extend([0xd5740004, sources]);
        assert!(compile(Gfx1030, &finish(words, 4, false)).is_err());
    }
}

#[test]
fn index_and_buffer_contract_remain_enforced() {
    let mut words = setup(0);
    trig(&mut words, 0);
    assert!(compile(Gfx1030, &finish(words, 1, false)).is_err());
    for mask in [0, 1] {
        let mut words = setup(0);
        trig(&mut words, 4);
        words.extend([0xbefe03ff, mask]);
        assert!(compile(Gfx1030, &finish(words, 4, false)).is_err());
    }
    for store in [0x80000400, 0x80010401, 0x80190400] {
        let mut words = setup(0);
        trig(&mut words, 4);
        words.extend([0xe0702000, store, 0xbbfd0000, 0xbf810000]);
        assert!(compile(Gfx1030, &bytes(&words)).is_err());
    }
}
