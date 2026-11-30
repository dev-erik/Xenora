// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding-only corpus; entries are not one executable program.
global_atomic_fcmpswap v12, v[0:1], v[4:5], off offset:16 glc
global_atomic_fmin v12, v[0:1], v4, off offset:16 glc
global_atomic_fmax v12, v[0:1], v4, off offset:16 glc
global_atomic_fcmpswap_x2 v[12:13], v[0:1], v[4:7], off offset:16 glc
global_atomic_fmin_x2 v[12:13], v[0:1], v[4:5], off offset:16 glc
global_atomic_fmax_x2 v[12:13], v[0:1], v[4:5], off offset:16 glc
flat_atomic_fcmpswap v12, v[0:1], v[4:5] offset:16 glc
flat_atomic_fmin v12, v[0:1], v4 offset:16 glc
flat_atomic_fmax v12, v[0:1], v4 offset:16 glc
flat_atomic_fcmpswap_x2 v[12:13], v[0:1], v[4:7] offset:16 glc
flat_atomic_fmin_x2 v[12:13], v[0:1], v[4:5] offset:16 glc
flat_atomic_fmax_x2 v[12:13], v[0:1], v[4:5] offset:16 glc
buffer_atomic_fcmpswap v[4:5], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_fmin v4, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_fmax v4, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_fcmpswap_x2 v[4:7], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_fmin_x2 v[4:5], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_fmax_x2 v[4:5], v2, s[0:3], 0 offen offset:16 glc
ds_cmpst_f32 v2, v4, v8 offset:16
ds_min_f32 v2, v4 offset:16
ds_max_f32 v2, v4 offset:16
ds_add_f32 v2, v4 offset:16
ds_cmpst_rtn_f32 v12, v2, v4, v8 offset:16
ds_min_rtn_f32 v12, v2, v4 offset:16
ds_max_rtn_f32 v12, v2, v4 offset:16
ds_cmpst_f64 v2, v[4:5], v[8:9] offset:16
ds_min_f64 v2, v[4:5] offset:16
ds_max_f64 v2, v[4:5] offset:16
ds_add_rtn_f32 v12, v2, v4 offset:16
ds_cmpst_rtn_f64 v[12:13], v2, v[4:5], v[8:9] offset:16
ds_min_rtn_f64 v[12:13], v2, v[4:5] offset:16
ds_max_rtn_f64 v[12:13], v2, v[4:5] offset:16
image_load v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm
image_load_mip v4, v[2:3], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm
image_load_pck v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm
image_store_mip v4, v[2:3], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm
image_get_resinfo v[4:7], v2, s[0:7] dmask:0xf dim:SQ_RSRC_IMG_1D
image_atomic_swap v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_cmpswap v[4:5], v2, s[0:7] dmask:0x3 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_add v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_sub v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_smin v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_umin v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_smax v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_umax v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_and v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_or v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_xor v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_inc v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_dec v4, v2, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D unorm glc
