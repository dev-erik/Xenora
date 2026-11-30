// SPDX-License-Identifier: GPL-3.0-or-later
.text
v_interp_p1_f32_e64 v2, v0, attr0.x
v_interp_p2_f32_e64 v2, v1, attr0.x
v_interp_p1_f32_e64 v3, v0, attr0.y
v_interp_p2_f32_e64 v3, v1, attr0.y
v_interp_p1_f32_e64 v4, v0, attr0.z
v_interp_p2_f32_e64 v4, v1, attr0.z
v_interp_p1_f32_e64 v5, v0, attr0.w
v_interp_p2_f32_e64 v5, v1, attr0.w
exp mrt0, v2, v3, v4, v5 done vm
s_endpgm
