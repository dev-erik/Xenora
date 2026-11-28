// SPDX-License-Identifier: GPL-3.0-or-later
// Original fixed-mode binary16 rounding and exponent fixture.
.text
buffer_load_dword v1, v0, s[0:3], 0 idxen
s_waitcnt vmcnt(0)
v_mov_b32 v3, 0x13579bdf
v_frexp_exp_i16_f16_e32 v3, v1
v_frexp_exp_i16_f16_e64 v3, v1
v_floor_f16_e32 v3, v1
v_floor_f16_e64 v3, v1
v_ceil_f16_e32 v3, v1
v_ceil_f16_e64 v3, v1
v_trunc_f16_e32 v3, v1
v_trunc_f16_e64 v3, v1
v_rndne_f16_e32 v3, v1
v_rndne_f16_e64 v3, v1
buffer_store_dword v3, v0, s[4:7], 0 idxen
s_waitcnt_vscnt null, 0
s_endpgm
