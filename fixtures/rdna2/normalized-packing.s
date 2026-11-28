// SPDX-License-Identifier: GPL-3.0-or-later
.text
buffer_load_dword v1, v0, s[0:3], 0 idxen
s_waitcnt vmcnt(0)
v_mov_b32 v2, 0x3f000001
v_mov_b32 v4, 0x13579bdf
v_sat_pk_u8_i16_e32 v4, v1
v_sat_pk_u8_i16_e64 v4, v1
v_cvt_norm_i16_f16_e32 v4, v1
v_cvt_norm_i16_f16_e64 v4, v1
v_cvt_norm_u16_f16_e32 v4, v1
v_cvt_norm_u16_f16_e64 v4, v1
v_cvt_pknorm_i16_f16 v4, v1, v2
v_cvt_pknorm_u16_f16 v4, v1, v2
v_cvt_pknorm_i16_f32 v4, v1, v2
v_cvt_pknorm_u16_f32 v4, v1, v2
v_cvt_pkrtz_f16_f32_e32 v4, v1, v2
v_cvt_pkrtz_f16_f32_e64 v4, v1, v2
buffer_store_dword v4, v0, s[4:7], 0 idxen
s_waitcnt_vscnt null, 0
s_endpgm
