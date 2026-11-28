// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding matrix for the first 50-form comparison batch.
// Each form executes in its own bounded program in the native comparison tests.
.text
v_cmp_f_i32_e32 vcc_lo, v1, v2
v_cmp_t_i32_e32 vcc_lo, v1, v2
v_cmp_f_u32_e32 vcc_lo, v1, v2
v_cmp_t_u32_e32 vcc_lo, v1, v2
v_cmp_lt_i16_e32 vcc_lo, v1, v2
v_cmp_eq_i16_e32 vcc_lo, v1, v2
v_cmp_le_i16_e32 vcc_lo, v1, v2
v_cmp_gt_i16_e32 vcc_lo, v1, v2
v_cmp_ne_i16_e32 vcc_lo, v1, v2
v_cmp_ge_i16_e32 vcc_lo, v1, v2
v_cmp_lt_u16_e32 vcc_lo, v1, v2
v_cmp_eq_u16_e32 vcc_lo, v1, v2
v_cmp_le_u16_e32 vcc_lo, v1, v2
v_cmp_gt_u16_e32 vcc_lo, v1, v2
v_cmp_ne_u16_e32 vcc_lo, v1, v2
v_cmp_ge_u16_e32 vcc_lo, v1, v2
v_cmp_lt_f32_e32 vcc_lo, v1, v2
v_cmp_eq_f32_e32 vcc_lo, v1, v2
v_cmp_le_f32_e32 vcc_lo, v1, v2
v_cmp_gt_f32_e32 vcc_lo, v1, v2
v_cmp_lg_f32_e32 vcc_lo, v1, v2
v_cmp_ge_f32_e32 vcc_lo, v1, v2
v_cmp_f_i32_e64 vcc_lo, v1, v2
v_cmp_lt_i32_e64 vcc_lo, v1, v2
v_cmp_eq_i32_e64 vcc_lo, v1, v2
v_cmp_le_i32_e64 vcc_lo, v1, v2
v_cmp_gt_i32_e64 vcc_lo, v1, v2
v_cmp_ne_i32_e64 vcc_lo, v1, v2
v_cmp_ge_i32_e64 vcc_lo, v1, v2
v_cmp_t_i32_e64 vcc_lo, v1, v2
v_cmp_f_u32_e64 vcc_lo, v1, v2
v_cmp_lt_u32_e64 vcc_lo, v1, v2
v_cmp_eq_u32_e64 vcc_lo, v1, v2
v_cmp_le_u32_e64 vcc_lo, v1, v2
v_cmp_gt_u32_e64 vcc_lo, v1, v2
v_cmp_ne_u32_e64 vcc_lo, v1, v2
v_cmp_ge_u32_e64 vcc_lo, v1, v2
v_cmp_t_u32_e64 vcc_lo, v1, v2
v_cmp_lt_i16_e64 vcc_lo, v1, v2
v_cmp_eq_i16_e64 vcc_lo, v1, v2
v_cmp_le_i16_e64 vcc_lo, v1, v2
v_cmp_gt_i16_e64 vcc_lo, v1, v2
v_cmp_ne_i16_e64 vcc_lo, v1, v2
v_cmp_ge_i16_e64 vcc_lo, v1, v2
v_cmp_lt_u16_e64 vcc_lo, v1, v2
v_cmp_eq_u16_e64 vcc_lo, v1, v2
v_cmp_le_u16_e64 vcc_lo, v1, v2
v_cmp_gt_u16_e64 vcc_lo, v1, v2
v_cmp_ne_u16_e64 vcc_lo, v1, v2
v_cmp_ge_u16_e64 vcc_lo, v1, v2
s_endpgm
