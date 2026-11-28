// SPDX-License-Identifier: GPL-3.0-or-later
// Original fixed-mode math fixture.
.text
buffer_load_dword v1, v0, s[0:3], 0 idxen
s_waitcnt vmcnt(0)
v_mov_b32 v2, 0x3f000001
v_mov_b32 v3, 0x40000001
v_mov_b32 v4, 0x13579bdf
v_cvt_flr_i32_f32_e32 v4, v1
v_cvt_flr_i32_f32_e64 v4, v1
v_fract_f32_e32 v4, v1
v_fract_f32_e64 v4, v1
v_exp_f32_e32 v4, v1
v_exp_f32_e64 v4, v1
v_log_f32_e32 v4, v1
v_log_f32_e64 v4, v1
v_rcp_f32_e32 v4, v1
v_rcp_f32_e64 v4, v1
v_rsq_f32_e32 v4, v1
v_rsq_f32_e64 v4, v1
v_sqrt_f32_e32 v4, v1
v_sqrt_f32_e64 v4, v1
v_rcp_f16_e32 v4, v1
v_rcp_f16_e64 v4, v1
v_sqrt_f16_e32 v4, v1
v_sqrt_f16_e64 v4, v1
v_rsq_f16_e32 v4, v1
v_rsq_f16_e64 v4, v1
v_log_f16_e32 v4, v1
v_log_f16_e64 v4, v1
v_exp_f16_e32 v4, v1
v_exp_f16_e64 v4, v1
v_fract_f16_e32 v4, v1
v_fract_f16_e64 v4, v1
v_sub_f32_e32 v4, v1, v2
v_sub_f32_e64 v4, v1, v2
v_subrev_f32_e32 v4, v1, v2
v_subrev_f32_e64 v4, v1, v2
v_mul_legacy_f32_e32 v4, v1, v2
v_mul_legacy_f32_e64 v4, v1, v2
v_add_f16_e32 v4, v1, v2
v_add_f16_e64 v4, v1, v2
v_sub_f16_e32 v4, v1, v2
v_sub_f16_e64 v4, v1, v2
v_subrev_f16_e32 v4, v1, v2
v_subrev_f16_e64 v4, v1, v2
v_mul_f16_e32 v4, v1, v2
v_mul_f16_e64 v4, v1, v2
v_ldexp_f16_e32 v4, v1, v2
v_ldexp_f16_e64 v4, v1, v2
v_cubeid_f32 v4, v1, v2, v3
v_cubesc_f32 v4, v1, v2, v3
v_cubetc_f32 v4, v1, v2, v3
v_cubema_f32 v4, v1, v2, v3
v_med3_f32 v4, v1, v2, v3
v_med3_f16 v4, v1, v2, v3
v_ldexp_f32 v4, v1, v2
v_pack_b32_f16 v4, v1, v2
buffer_store_dword v4, v0, s[0:3], 0 idxen
s_waitcnt_vscnt null, 0
s_endpgm
