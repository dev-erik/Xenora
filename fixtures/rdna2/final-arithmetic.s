// SPDX-License-Identifier: GPL-3.0-or-later
.text
s_movrels_b32 s20, s10
s_movrels_b64 s[20:21], s[10:11]
s_movreld_b32 s20, s10
s_movreld_b64 s[20:21], s[10:11]
s_movrelsd_2_b32 s20, s10
v_movreld_b32_e32 v8, v1
v_movreld_b32_e64 v8, v1
v_movrels_b32_e32 v8, v1
v_movrels_b32_e64 v8, v1
v_movrelsd_b32_e32 v8, v1
v_movrelsd_b32_e64 v8, v1
v_movrelsd_2_b32_e32 v8, v1
v_movrelsd_2_b32_e64 v8, v1
v_swap_b32 v8, v1
v_swaprel_b32 v8, v1
v_rcp_iflag_f32_e32 v8, v1
v_rcp_iflag_f32_e64 v8, v1
v_rcp_f64_e32 v[8:9], v[1:2]
v_rcp_f64_e64 v[8:9], v[1:2]
v_rsq_f64_e32 v[8:9], v[1:2]
v_rsq_f64_e64 v[8:9], v[1:2]
v_sqrt_f64_e32 v[8:9], v[1:2]
v_sqrt_f64_e64 v[8:9], v[1:2]
v_dot2c_f32_f16 v8, v1, v2
v_pk_fma_f16 v8, v1, v2, v3
v_dot2_f32_f16 v8, v1, v2, v3
v_fma_mix_f32 v8, v1, v2, v3
v_fma_mixlo_f16 v8, v1, v2, v3
v_fma_mixhi_f16 v8, v1, v2, v3
v_div_fixup_f32 v8, v1, v2, v3
v_div_fixup_f16 v8, v1, v2, v3
v_fma_f64 v[8:9], v[1:2], v[3:4], v[5:6]
v_div_fixup_f64 v[8:9], v[1:2], v[3:4], v[5:6]
v_add_f64 v[8:9], v[1:2], v[3:4]
v_mul_f64 v[8:9], v[1:2], v[3:4]
v_min_f64 v[8:9], v[1:2], v[3:4]
v_max_f64 v[8:9], v[1:2], v[3:4]
v_ldexp_f64 v[8:9], v[1:2], v3
v_qsad_pk_u16_u8 v[8:9], v[1:2], v3, v[4:5]
v_mqsad_pk_u16_u8 v[8:9], v[1:2], v3, v[4:5]
v_mqsad_u32_u8 v[8:11], v[1:2], v3, v[4:7]
v_mad_u64_u32 v[8:9], vcc_lo, v1, v2, v[3:4]
v_mad_i64_i32 v[8:9], vcc_lo, v1, v2, v[3:4]
v_div_scale_f32 v8, vcc_lo, v1, v1, v3
v_div_scale_f64 v[8:9], vcc_lo, v[1:2], v[1:2], v[3:4]
v_div_fmas_f32 v8, v1, v2, v3
v_div_fmas_f64 v[8:9], v[1:2], v[3:4], v[5:6]

v_trig_preop_f64 v[8:9], v[1:2], v3
v_mullit_f32 v8, v1, v2, v3
v_cvt_pk_u8_f32 v8, v1, v2, v3
