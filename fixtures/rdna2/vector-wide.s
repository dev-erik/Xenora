// SPDX-License-Identifier: GPL-3.0-or-later
.text
v_cvt_i32_f64_e32 v8, v[2:3]
v_cvt_i32_f64_e64 v8, v[2:3]
v_cvt_f64_i32_e32 v[8:9], v2
v_cvt_f64_i32_e64 v[8:9], v2
v_cvt_f32_f64_e32 v8, v[2:3]
v_cvt_f32_f64_e64 v8, v[2:3]
v_cvt_f64_f32_e32 v[8:9], v2
v_cvt_f64_f32_e64 v[8:9], v2
v_cvt_u32_f64_e32 v8, v[2:3]
v_cvt_u32_f64_e64 v8, v[2:3]
v_cvt_f64_u32_e32 v[8:9], v2
v_cvt_f64_u32_e64 v[8:9], v2
v_trunc_f64_e32 v[8:9], v[2:3]
v_trunc_f64_e64 v[8:9], v[2:3]
v_ceil_f64_e32 v[8:9], v[2:3]
v_ceil_f64_e64 v[8:9], v[2:3]
v_rndne_f64_e32 v[8:9], v[2:3]
v_rndne_f64_e64 v[8:9], v[2:3]
v_floor_f64_e32 v[8:9], v[2:3]
v_floor_f64_e64 v[8:9], v[2:3]
v_frexp_exp_i32_f64_e32 v8, v[2:3]
v_frexp_exp_i32_f64_e64 v8, v[2:3]
v_frexp_mant_f64_e32 v[8:9], v[2:3]
v_frexp_mant_f64_e64 v[8:9], v[2:3]
v_fract_f64_e32 v[8:9], v[2:3]
v_fract_f64_e64 v[8:9], v[2:3]
v_lshlrev_b64 v[8:9], v2, v[4:5]
v_lshrrev_b64 v[8:9], v2, v[4:5]
v_ashrrev_i64 v[8:9], v2, v[4:5]
