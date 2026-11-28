// SPDX-License-Identifier: GPL-3.0-or-later
.text
v_fmac_legacy_f32_e32 v8, v1, v2
v_fmac_legacy_f32_e64 v8, v1, v2
v_dot4c_i32_i8 v8, v1, v2
v_fmac_f32_e32 v8, v1, v2
v_fmac_f32_e64 v8, v1, v2
v_fmamk_f32 v8, v1, 0x3f800001, v2
v_fmaak_f32 v8, v1, v2, 0x3f800001
v_fmac_f16_e32 v8, v1, v2
v_fmac_f16_e64 v8, v1, v2
v_fmamk_f16 v8, v1, 0x3c01, v2
v_fmaak_f16 v8, v1, v2, 0x3c01
v_pk_fmac_f16 v8, v1, v2
v_fma_legacy_f32 v8, v1, v2, v3
v_fma_f32 v8, v1, v2, v3
v_fma_f16 v8, v1, v2, v3
v_pk_add_f16 v8, v1, v2
v_pk_mul_f16 v8, v1, v2
v_pk_min_f16 v8, v1, v2
v_pk_max_f16 v8, v1, v2
