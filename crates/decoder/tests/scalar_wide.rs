// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_decoder::{Architecture::Gfx1030, decode};
#[test]
fn scalar_pairs_decode() {
    assert_eq!(
        decode(Gfx1030, &3197371400u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_mov_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197371912u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_cmov_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197372424u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_not_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197373448u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_brev_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197373960u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bcnt0_i32_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197374472u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bcnt1_i32_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197374984u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_ff0_i32_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197375496u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_ff1_i32_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197376008u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_flbit_i32_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197376520u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_flbit_i32_i64"
    );
    assert_eq!(
        decode(Gfx1030, &3197377544u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bitset0_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197378056u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bitset1_b64"
    );
    assert_eq!(
        decode(Gfx1030, &3197385480u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bitreplicate_b64_b32"
    );
    assert_eq!(
        decode(Gfx1030, &2241072136u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_cselect_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2274626568u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_and_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2291403784u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_or_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2308181000u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_xor_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2324958216u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_andn2_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2341735432u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_orn2_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2358512648u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_nand_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2375289864u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_nor_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2392067080u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_xnor_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2408844296u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_lshl_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2425621512u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_lshr_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2442398728u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_ashr_i64"
    );
    assert_eq!(
        decode(Gfx1030, &2459175944u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bfm_b64"
    );
    assert_eq!(
        decode(Gfx1030, &2492730376u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bfe_u64"
    );
    assert_eq!(
        decode(Gfx1030, &2501118984u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_bfe_i64"
    );
    assert_eq!(
        decode(Gfx1030, &3205630984u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_cmp_eq_u64"
    );
    assert_eq!(
        decode(Gfx1030, &3205696520u32.to_le_bytes()).unwrap()[0]
            .instruction
            .mnemonic(),
        "s_cmp_lg_u64"
    );
}

#[test]
#[ignore = "requires native LLVM"]
fn exact_llvm_encodings() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bin = std::env::var("LLVM_BIN").unwrap_or_else(|_| "/opt/homebrew/opt/llvm/bin".into());
    let rows: Vec<(String, Vec<u8>)> = vec![
        (
            "s_mov_b64 s[0:1], s[0:1]".into(),
            3196060672u32.to_le_bytes().to_vec(),
        ),
        (
            "s_mov_b64 s[20:21], s[8:9]".into(),
            3197371400u32.to_le_bytes().to_vec(),
        ),
        (
            "s_mov_b64 s[104:105], s[104:105]".into(),
            3202876520u32.to_le_bytes().to_vec(),
        ),
        (
            "s_mov_b64 s[8:9], s[12:13]".into(),
            3196584972u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmov_b64 s[0:1], s[0:1]".into(),
            3196061184u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmov_b64 s[20:21], s[8:9]".into(),
            3197371912u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmov_b64 s[104:105], s[104:105]".into(),
            3202877032u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmov_b64 s[8:9], s[12:13]".into(),
            3196585484u32.to_le_bytes().to_vec(),
        ),
        (
            "s_not_b64 s[0:1], s[0:1]".into(),
            3196061696u32.to_le_bytes().to_vec(),
        ),
        (
            "s_not_b64 s[20:21], s[8:9]".into(),
            3197372424u32.to_le_bytes().to_vec(),
        ),
        (
            "s_not_b64 s[104:105], s[104:105]".into(),
            3202877544u32.to_le_bytes().to_vec(),
        ),
        (
            "s_not_b64 s[8:9], s[12:13]".into(),
            3196585996u32.to_le_bytes().to_vec(),
        ),
        (
            "s_brev_b64 s[0:1], s[0:1]".into(),
            3196062720u32.to_le_bytes().to_vec(),
        ),
        (
            "s_brev_b64 s[20:21], s[8:9]".into(),
            3197373448u32.to_le_bytes().to_vec(),
        ),
        (
            "s_brev_b64 s[104:105], s[104:105]".into(),
            3202878568u32.to_le_bytes().to_vec(),
        ),
        (
            "s_brev_b64 s[8:9], s[12:13]".into(),
            3196587020u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt0_i32_b64 s0, s[0:1]".into(),
            3196063232u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt0_i32_b64 s20, s[8:9]".into(),
            3197373960u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt0_i32_b64 s104, s[104:105]".into(),
            3202879080u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt0_i32_b64 s8, s[12:13]".into(),
            3196587532u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt1_i32_b64 s0, s[0:1]".into(),
            3196063744u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt1_i32_b64 s20, s[8:9]".into(),
            3197374472u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt1_i32_b64 s104, s[104:105]".into(),
            3202879592u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bcnt1_i32_b64 s8, s[12:13]".into(),
            3196588044u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff0_i32_b64 s0, s[0:1]".into(),
            3196064256u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff0_i32_b64 s20, s[8:9]".into(),
            3197374984u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff0_i32_b64 s104, s[104:105]".into(),
            3202880104u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff0_i32_b64 s8, s[12:13]".into(),
            3196588556u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff1_i32_b64 s0, s[0:1]".into(),
            3196064768u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff1_i32_b64 s20, s[8:9]".into(),
            3197375496u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff1_i32_b64 s104, s[104:105]".into(),
            3202880616u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ff1_i32_b64 s8, s[12:13]".into(),
            3196589068u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_b64 s0, s[0:1]".into(),
            3196065280u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_b64 s20, s[8:9]".into(),
            3197376008u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_b64 s104, s[104:105]".into(),
            3202881128u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_b64 s8, s[12:13]".into(),
            3196589580u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_i64 s0, s[0:1]".into(),
            3196065792u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_i64 s20, s[8:9]".into(),
            3197376520u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_i64 s104, s[104:105]".into(),
            3202881640u32.to_le_bytes().to_vec(),
        ),
        (
            "s_flbit_i32_i64 s8, s[12:13]".into(),
            3196590092u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset0_b64 s[0:1], s0".into(),
            3196066816u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset0_b64 s[20:21], s8".into(),
            3197377544u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset0_b64 s[104:105], s104".into(),
            3202882664u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset0_b64 s[8:9], s12".into(),
            3196591116u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset1_b64 s[0:1], s0".into(),
            3196067328u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset1_b64 s[20:21], s8".into(),
            3197378056u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset1_b64 s[104:105], s104".into(),
            3202883176u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitset1_b64 s[8:9], s12".into(),
            3196591628u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitreplicate_b64_b32 s[0:1], s0".into(),
            3196074752u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitreplicate_b64_b32 s[20:21], s8".into(),
            3197385480u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitreplicate_b64_b32 s[104:105], s104".into(),
            3202890600u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bitreplicate_b64_b32 s[8:9], s12".into(),
            3196599052u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cselect_b64 s[0:1], s[0:1], s[2:3]".into(),
            2239758848u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cselect_b64 s[20:21], s[8:9], s[12:13]".into(),
            2241072136u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cselect_b64 s[104:105], s[104:105], s[104:105]".into(),
            2246600808u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cselect_b64 s[8:9], s[12:13], s[8:9]".into(),
            2240284684u32.to_le_bytes().to_vec(),
        ),
        (
            "s_and_b64 s[0:1], s[0:1], s[2:3]".into(),
            2273313280u32.to_le_bytes().to_vec(),
        ),
        (
            "s_and_b64 s[20:21], s[8:9], s[12:13]".into(),
            2274626568u32.to_le_bytes().to_vec(),
        ),
        (
            "s_and_b64 s[104:105], s[104:105], s[104:105]".into(),
            2280155240u32.to_le_bytes().to_vec(),
        ),
        (
            "s_and_b64 s[8:9], s[12:13], s[8:9]".into(),
            2273839116u32.to_le_bytes().to_vec(),
        ),
        (
            "s_or_b64 s[0:1], s[0:1], s[2:3]".into(),
            2290090496u32.to_le_bytes().to_vec(),
        ),
        (
            "s_or_b64 s[20:21], s[8:9], s[12:13]".into(),
            2291403784u32.to_le_bytes().to_vec(),
        ),
        (
            "s_or_b64 s[104:105], s[104:105], s[104:105]".into(),
            2296932456u32.to_le_bytes().to_vec(),
        ),
        (
            "s_or_b64 s[8:9], s[12:13], s[8:9]".into(),
            2290616332u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xor_b64 s[0:1], s[0:1], s[2:3]".into(),
            2306867712u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xor_b64 s[20:21], s[8:9], s[12:13]".into(),
            2308181000u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xor_b64 s[104:105], s[104:105], s[104:105]".into(),
            2313709672u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xor_b64 s[8:9], s[12:13], s[8:9]".into(),
            2307393548u32.to_le_bytes().to_vec(),
        ),
        (
            "s_andn2_b64 s[0:1], s[0:1], s[2:3]".into(),
            2323644928u32.to_le_bytes().to_vec(),
        ),
        (
            "s_andn2_b64 s[20:21], s[8:9], s[12:13]".into(),
            2324958216u32.to_le_bytes().to_vec(),
        ),
        (
            "s_andn2_b64 s[104:105], s[104:105], s[104:105]".into(),
            2330486888u32.to_le_bytes().to_vec(),
        ),
        (
            "s_andn2_b64 s[8:9], s[12:13], s[8:9]".into(),
            2324170764u32.to_le_bytes().to_vec(),
        ),
        (
            "s_orn2_b64 s[0:1], s[0:1], s[2:3]".into(),
            2340422144u32.to_le_bytes().to_vec(),
        ),
        (
            "s_orn2_b64 s[20:21], s[8:9], s[12:13]".into(),
            2341735432u32.to_le_bytes().to_vec(),
        ),
        (
            "s_orn2_b64 s[104:105], s[104:105], s[104:105]".into(),
            2347264104u32.to_le_bytes().to_vec(),
        ),
        (
            "s_orn2_b64 s[8:9], s[12:13], s[8:9]".into(),
            2340947980u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nand_b64 s[0:1], s[0:1], s[2:3]".into(),
            2357199360u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nand_b64 s[20:21], s[8:9], s[12:13]".into(),
            2358512648u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nand_b64 s[104:105], s[104:105], s[104:105]".into(),
            2364041320u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nand_b64 s[8:9], s[12:13], s[8:9]".into(),
            2357725196u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nor_b64 s[0:1], s[0:1], s[2:3]".into(),
            2373976576u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nor_b64 s[20:21], s[8:9], s[12:13]".into(),
            2375289864u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nor_b64 s[104:105], s[104:105], s[104:105]".into(),
            2380818536u32.to_le_bytes().to_vec(),
        ),
        (
            "s_nor_b64 s[8:9], s[12:13], s[8:9]".into(),
            2374502412u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xnor_b64 s[0:1], s[0:1], s[2:3]".into(),
            2390753792u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xnor_b64 s[20:21], s[8:9], s[12:13]".into(),
            2392067080u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xnor_b64 s[104:105], s[104:105], s[104:105]".into(),
            2397595752u32.to_le_bytes().to_vec(),
        ),
        (
            "s_xnor_b64 s[8:9], s[12:13], s[8:9]".into(),
            2391279628u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshl_b64 s[0:1], s[0:1], s2".into(),
            2407531008u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshl_b64 s[20:21], s[8:9], s12".into(),
            2408844296u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshl_b64 s[104:105], s[104:105], s104".into(),
            2414372968u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshl_b64 s[8:9], s[12:13], s8".into(),
            2408056844u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshr_b64 s[0:1], s[0:1], s2".into(),
            2424308224u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshr_b64 s[20:21], s[8:9], s12".into(),
            2425621512u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshr_b64 s[104:105], s[104:105], s104".into(),
            2431150184u32.to_le_bytes().to_vec(),
        ),
        (
            "s_lshr_b64 s[8:9], s[12:13], s8".into(),
            2424834060u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ashr_i64 s[0:1], s[0:1], s2".into(),
            2441085440u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ashr_i64 s[20:21], s[8:9], s12".into(),
            2442398728u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ashr_i64 s[104:105], s[104:105], s104".into(),
            2447927400u32.to_le_bytes().to_vec(),
        ),
        (
            "s_ashr_i64 s[8:9], s[12:13], s8".into(),
            2441611276u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfm_b64 s[0:1], s0, s2".into(),
            2457862656u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfm_b64 s[20:21], s8, s12".into(),
            2459175944u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfm_b64 s[104:105], s104, s104".into(),
            2464704616u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfm_b64 s[8:9], s12, s8".into(),
            2458388492u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_u64 s[0:1], s[0:1], s2".into(),
            2491417088u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_u64 s[20:21], s[8:9], s12".into(),
            2492730376u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_u64 s[104:105], s[104:105], s104".into(),
            2498259048u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_u64 s[8:9], s[12:13], s8".into(),
            2491942924u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_i64 s[0:1], s[0:1], s2".into(),
            2499805696u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_i64 s[20:21], s[8:9], s12".into(),
            2501118984u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_i64 s[104:105], s[104:105], s104".into(),
            2506647656u32.to_le_bytes().to_vec(),
        ),
        (
            "s_bfe_i64 s[8:9], s[12:13], s8".into(),
            2500331532u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_eq_u64 s[0:1], s[2:3]".into(),
            3205628416u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_eq_u64 s[8:9], s[12:13]".into(),
            3205630984u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_eq_u64 s[104:105], s[104:105]".into(),
            3205654632u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_eq_u64 s[12:13], s[8:9]".into(),
            3205629964u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_lg_u64 s[0:1], s[2:3]".into(),
            3205693952u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_lg_u64 s[8:9], s[12:13]".into(),
            3205696520u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_lg_u64 s[104:105], s[104:105]".into(),
            3205720168u32.to_le_bytes().to_vec(),
        ),
        (
            "s_cmp_lg_u64 s[12:13], s[8:9]".into(),
            3205695500u32.to_le_bytes().to_vec(),
        ),
    ];
    let mut child = Command::new(std::path::Path::new(&bin).join("llvm-mc"))
        .args([
            "-triple=amdgcn-amd-amdhsa",
            "-mcpu=gfx1030",
            "-show-encoding",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            rows.iter()
                .map(|r| format!("{}\n", r.0))
                .collect::<String>()
                .as_bytes(),
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let actual: Vec<Vec<u8>> = text
        .lines()
        .filter_map(|l| l.split_once("; encoding: ["))
        .map(|(_, r)| {
            r.trim_end_matches(']')
                .split(',')
                .map(|x| u8::from_str_radix(x.trim().trim_start_matches("0x"), 16).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(actual.len(), rows.len());
    for (got, (_, want)) in actual.iter().zip(rows) {
        assert_eq!(got, &want);
    }
}

#[test]
fn selector_domains() {
    for &op in &[
        4u32, 6u32, 8u32, 12u32, 14u32, 16u32, 18u32, 20u32, 22u32, 24u32, 28u32, 30u32, 59u32,
        267u32, 271u32, 273u32, 275u32, 277u32, 279u32, 281u32, 283u32, 285u32, 287u32, 289u32,
        291u32, 293u32, 297u32, 298u32, 530u32, 531u32,
    ] {
        let pd = !matches!(op, 14 | 16 | 18 | 20 | 22 | 24 | 530 | 531);
        let pa = !matches!(op, 28 | 30 | 59 | 293);
        let pb = matches!(
            op,
            267 | 271 | 273 | 275 | 277 | 279 | 281 | 283 | 285 | 530 | 531
        );
        let encode = |d: u32, a: u32, b: u32| {
            if op < 256 {
                0xbe800000 | d << 16 | op << 8 | a
            } else if op < 512 {
                0x80000000 | (op - 256) << 23 | d << 16 | b << 8 | a
            } else {
                0xbf000000 | (op - 512) << 16 | b << 8 | a
            }
        };
        let valid = |n: u32, p: bool| n < 106 && (!p || n < 105 && n.is_multiple_of(2));
        for n in 0..256 {
            assert_eq!(
                decode(Gfx1030, &encode(20, n, 12).to_le_bytes()).is_ok(),
                valid(n, pa)
            );
            if op >= 256 {
                assert_eq!(
                    decode(Gfx1030, &encode(20, 8, n).to_le_bytes()).is_ok(),
                    valid(n, pb)
                );
            }
        }
        if op < 512 {
            for d in 0..128 {
                assert_eq!(
                    decode(Gfx1030, &encode(d, 8, 12).to_le_bytes()).is_ok(),
                    valid(d, pd)
                );
            }
        }
        for cut in 1..4 {
            assert!(decode(Gfx1030, &encode(20, 8, 12).to_le_bytes()[..cut]).is_err());
        }
    }
}
