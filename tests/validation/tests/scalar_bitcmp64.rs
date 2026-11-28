// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile};
// AMD RDNA2 ISA 12.4: SOPC 14/15 test S0[S1 & 63], writing only SCC.
fn program(
    one: bool,
    value: u64,
    index: u32,
    source: u32,
    mask: u32,
    observed: u32,
) -> (Vec<u8>, u64) {
    let mut words = Vec::new();
    let mut pair = value;
    if source == 8 {
        pair = (pair & 0xffffffff00000000) | u64::from(index);
    }
    if source == 9 {
        pair = (pair & 0xffffffff) | u64::from(index) << 32;
    }
    for (r, v) in [(8, pair as u32), (9, (pair >> 32) as u32)] {
        words.extend([0xbe8003ff | r << 16, v]);
    }
    if source != 8 && source != 9 {
        words.extend([0xbe8003ff | source << 16, index]);
    }
    // Set the opposite old SCC; the compare must overwrite it even with EXEC=0.
    let set = (pair >> (index & 63)) & 1 != 0;
    let expected = if one { set } else { !set };
    words.push(if expected { 0xbf068180 } else { 0xbf068080 });
    words.extend([
        0xbefe03ff,
        mask,
        0xbf000000 | (14 + u32::from(one)) << 16 | source << 8 | 8,
    ]);
    // s24 gets 1/2 for true/false; restore EXEC before the vector export.
    words.extend([
        0x85188281,
        0xbefe03c1,
        0x7e020200 | observed,
        0xe0702000,
        0x80010100,
        0xbbfd0000,
        0xbf810000,
    ]);
    (words.into_iter().flat_map(u32::to_le_bytes).collect(), pair)
}
fn check(gpu: Option<&xenora_metal::NativeCompute>) {
    let mut dispatches = 0;
    for one in [false, true] {
        for bit in 0..64 {
            for value in [
                0,
                u64::MAX,
                1u64 << bit,
                !(1u64 << bit),
                0x55555555aaaaaaaa,
                0x8000000000000001,
            ] {
                for source in [8, 9, 12, 105] {
                    // The upper index bits must not affect selection; cover all EXEC cases.
                    let index = bit | 0xffffffc0;
                    let mask = match bit % 3 {
                        0 => u32::MAX,
                        1 => 0x80000005,
                        _ => 0,
                    };
                    let (code, pair) = program(one, value, index, source, mask, 24);
                    let set = (pair >> (index & 63)) & 1 != 0;
                    let expected = vec![if set == one { 1 } else { 2 }; 35];
                    assert_eq!(xenora_ref::execute(&code, &[0; 35]).unwrap(), expected);
                    let shader = compile(Gfx1030, &code).unwrap();
                    if let Some(gpu) = gpu {
                        assert_eq!(gpu.run_compiled_words(&shader, &[0; 35]).unwrap(), expected);
                    }
                    dispatches += 1;
                }
            }
        }
    }
    assert_eq!(dispatches, 3072);
}
#[test]
fn all_bits_aliases_values_and_exec() {
    check(None);
}
#[test]
fn compare_preserves_both_source_words() {
    for one in [false, true] {
        for source in [8, 9, 12, 105] {
            for observed in [8, 9] {
                let (code, pair) = program(one, 0x123456789abcdef0, 63, source, 0, observed);
                assert_eq!(
                    xenora_ref::execute(&code, &[0; 35]).unwrap(),
                    vec![(pair >> (32 * (observed - 8))) as u32; 35]
                );
                compile(Gfx1030, &code).unwrap();
            }
        }
    }
}
#[test]
fn rejects_missing_pair_word_and_index() {
    for one in [false, true] {
        for start in [0, 8, 16] {
            let (mut code, _) = program(one, 0, 0, 12, u32::MAX, 24);
            code.drain(start..start + 8);
            assert!(xenora_ref::execute(&code, &[0]).is_err());
            assert!(compile(Gfx1030, &code).is_err());
        }
    }
}
#[test]
#[ignore = "requires native Metal validation"]
fn native_scalar_bitcmp64() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    check(Some(&xenora_metal::NativeCompute::new().unwrap()));
}
