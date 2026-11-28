// SPDX-License-Identifier: GPL-3.0-or-later
// Original fixed IEEE-mode conversion and selection fixture.
.text
buffer_load_dword v1, v0, s[0:3], 0 idxen
s_waitcnt vmcnt(0)
v_mov_b32 v2, 0x80000000
v_mov_b32 v3, 0x7fc12345
v_mov_b32 v4, 0x13579bdf
v_cvt_rpi_i32_f32_e32 v4, v1
v_cvt_rpi_i32_f32_e64 v4, v1
v_cvt_u16_f16_e32 v4, v1
v_cvt_u16_f16_e64 v4, v1
v_cvt_i16_f16_e32 v4, v1
v_cvt_i16_f16_e64 v4, v1
v_frexp_mant_f16_e32 v4, v1
v_frexp_mant_f16_e64 v4, v1
v_min_f32_e32 v4, v1, v2
v_min_f32_e64 v4, v1, v2
v_max_f32_e32 v4, v1, v2
v_max_f32_e64 v4, v1, v2
v_max_f16_e32 v4, v1, v2
v_max_f16_e64 v4, v1, v2
v_min_f16_e32 v4, v1, v2
v_min_f16_e64 v4, v1, v2
v_min3_f32 v4, v1, v2, v3
v_max3_f32 v4, v1, v2, v3
v_min3_f16 v4, v1, v2, v3
v_max3_f16 v4, v1, v2, v3
buffer_store_dword v4, v0, s[4:7], 0 idxen
s_waitcnt_vscnt null, 0
s_endpgm
