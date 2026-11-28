// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
#[ignore = "requires python3 scripts/qa/trig_preop_oracle.py"]
fn all_exponents_and_segments_match_llvm() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../artifacts/trig-preop-oracle.bin");
    let oracle = std::fs::read(path).expect("generate LLVM oracle first");
    assert_eq!(oracle.len(), 2048 * 3 * 8);
    for exponent in 0..2048u32 {
        for selector in 0..3u32 {
            let index = (exponent as usize * 3 + selector as usize) * 8;
            let expected = u64::from_le_bytes(oracle[index..index + 8].try_into().unwrap());
            for high in [false, true] {
                let words = [
                    0x7e0202ff,
                    0x12345678,
                    0x7e0402ff,
                    0x800abcde | exponent << 20,
                    0x7e0602ff,
                    selector + 32,
                    0xd5740002,
                    257 | 259 << 9 | 128 << 18,
                    0xe0702000,
                    0x80010000 | (2 + u32::from(high)) << 8,
                    0xbbfd0000,
                    0xbf810000,
                ];
                let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
                let actual = xenora_ref::execute(&code, &[0; 32]).unwrap();
                assert_eq!(
                    actual,
                    vec![(expected >> if high { 32 } else { 0 }) as u32; 32],
                    "E={exponent} segment={selector} high={high}"
                );
            }
        }
    }
}
