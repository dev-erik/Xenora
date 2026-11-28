// SPDX-License-Identifier: GPL-3.0-or-later
.text
buffer_load_dword v1, v0, s[0:3], 0 idxen
s_waitcnt vmcnt(0)
v_mov_b32 v2, 0x3f000001
v_mov_b32 v4, 0x13579bdf
v_sin_f32_e32 v4, v1
v_sin_f32_e64 v4, v1
v_cos_f32_e32 v4, v1
v_cos_f32_e64 v4, v1
v_sin_f16_e32 v4, v1
v_sin_f16_e64 v4, v1
v_cos_f16_e32 v4, v1
v_cos_f16_e64 v4, v1
buffer_store_dword v4, v0, s[4:7], 0 idxen
s_waitcnt_vscnt null, 0
s_endpgm
