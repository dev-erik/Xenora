// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding fixture; bank-specific stages are exercised in separate executable tests.
.text
v_interp_mov_f32_e32 v2, p10, attr0.x
v_interp_mov_f32_e64 v255, p0, attr0.w
v_interp_p1ll_f16 v4, v0, attr0.x high
v_interp_p1lv_f16 v3, v1, attr0.z, v2 high
v_interp_p2_f16 v255, v1, attr0.y, v4
s_endpgm
