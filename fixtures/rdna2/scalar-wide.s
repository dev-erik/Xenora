// SPDX-License-Identifier: GPL-3.0-or-later
.text
s_mov_b32 s8, 0x12345678
s_mov_b32 s9, 0xfedcba98
s_mov_b32 s12, 0x00400001
s_mov_b32 s13, 0xabcdef01
s_mov_b32 s20, 0x13579bdf
s_mov_b32 s21, 0x76543210
s_cmp_eq_u32 s8, s8
s_mov_b64 s[20:21], s[8:9]
s_cmov_b64 s[20:21], s[8:9]
s_not_b64 s[20:21], s[8:9]
s_brev_b64 s[20:21], s[8:9]
s_bcnt0_i32_b64 s20, s[8:9]
s_bcnt1_i32_b64 s20, s[8:9]
s_ff0_i32_b64 s20, s[8:9]
s_ff1_i32_b64 s20, s[8:9]
s_flbit_i32_b64 s20, s[8:9]
s_flbit_i32_i64 s20, s[8:9]
s_bitset0_b64 s[20:21], s8
s_bitset1_b64 s[20:21], s8
s_bitreplicate_b64_b32 s[20:21], s8
s_cselect_b64 s[20:21], s[8:9], s[12:13]
s_and_b64 s[20:21], s[8:9], s[12:13]
s_or_b64 s[20:21], s[8:9], s[12:13]
s_xor_b64 s[20:21], s[8:9], s[12:13]
s_andn2_b64 s[20:21], s[8:9], s[12:13]
s_orn2_b64 s[20:21], s[8:9], s[12:13]
s_nand_b64 s[20:21], s[8:9], s[12:13]
s_nor_b64 s[20:21], s[8:9], s[12:13]
s_xnor_b64 s[20:21], s[8:9], s[12:13]
s_lshl_b64 s[20:21], s[8:9], s12
s_lshr_b64 s[20:21], s[8:9], s12
s_ashr_i64 s[20:21], s[8:9], s12
s_bfm_b64 s[20:21], s8, s12
s_bfe_u64 s[20:21], s[8:9], s12
s_bfe_i64 s[20:21], s[8:9], s12
s_cmp_eq_u64 s[8:9], s[12:13]
s_cmp_lg_u64 s[8:9], s[12:13]
v_mov_b32 v1, s20
buffer_store_dword v1, v0, s[4:7], 0 idxen
s_waitcnt_vscnt null, 0
s_endpgm
