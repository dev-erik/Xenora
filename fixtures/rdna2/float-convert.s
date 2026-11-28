// SPDX-License-Identifier: GPL-3.0-or-later
// Original fixed-mode conversion and decomposition fixture.
.text
buffer_load_dword v1, v0, s[0:3], 0 idxen
s_waitcnt vmcnt(0)
v_mov_b32 v3, 0x13579bdf
v_cvt_f32_i32_e32 v3, v1
v_cvt_f32_i32_e64 v3, v1
v_cvt_f32_u32_e32 v3, v1
v_cvt_f32_u32_e64 v3, v1
v_cvt_u32_f32_e32 v3, v1
v_cvt_u32_f32_e64 v3, v1
v_cvt_i32_f32_e32 v3, v1
v_cvt_i32_f32_e64 v3, v1
v_cvt_f16_f32_e32 v3, v1
v_cvt_f16_f32_e64 v3, v1
v_cvt_f32_f16_e32 v3, v1
v_cvt_f32_f16_e64 v3, v1
v_frexp_exp_i32_f32_e32 v3, v1
v_frexp_exp_i32_f32_e64 v3, v1
v_frexp_mant_f32_e32 v3, v1
v_frexp_mant_f32_e64 v3, v1
v_cvt_f16_u16_e32 v3, v1
v_cvt_f16_u16_e64 v3, v1
v_cvt_f16_i16_e32 v3, v1
v_cvt_f16_i16_e64 v3, v1
buffer_store_dword v3, v0, s[4:7], 0 idxen
s_waitcnt_vscnt null, 0
s_endpgm
