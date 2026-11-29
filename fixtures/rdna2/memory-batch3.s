// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding oracle only; not an executable mixed-memory program.
.text
global_atomic_smin_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_umin_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_smax_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_umax_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_and_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_or_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_xor_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_inc_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_dec_x2 v[9:10], v[0:1], v[3:4], off glc
flat_atomic_smin_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_umin_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_smax_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_umax_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_and_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_or_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_xor_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_inc_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_dec_x2 v[9:10], v[0:1], v[3:4] glc
ds_add_u32 v2, v3
ds_sub_u32 v2, v3
ds_rsub_u32 v2, v3
ds_inc_u32 v2, v3
ds_dec_u32 v2, v3
ds_min_i32 v2, v3
ds_max_i32 v2, v3
ds_min_u32 v2, v3
ds_max_u32 v2, v3
ds_and_b32 v2, v3
ds_or_b32 v2, v3
ds_xor_b32 v2, v3
ds_mskor_b32 v2, v3, v4
ds_write_b32 v2, v3
ds_add_rtn_u32 v9, v2, v3
ds_sub_rtn_u32 v9, v2, v3
ds_rsub_rtn_u32 v9, v2, v3
ds_inc_rtn_u32 v9, v2, v3
ds_dec_rtn_u32 v9, v2, v3
ds_min_rtn_i32 v9, v2, v3
ds_max_rtn_i32 v9, v2, v3
ds_min_rtn_u32 v9, v2, v3
ds_max_rtn_u32 v9, v2, v3
ds_and_rtn_b32 v9, v2, v3
ds_or_rtn_b32 v9, v2, v3
ds_xor_rtn_b32 v9, v2, v3
ds_mskor_rtn_b32 v9, v2, v3, v4
ds_read_b32 v9, v2
ds_read_i8 v9, v2
ds_read_u8 v9, v2
ds_read_i16 v9, v2
ds_read_u16 v9, v2
