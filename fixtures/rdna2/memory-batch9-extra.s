// SPDX-License-Identifier: GPL-3.0-or-later
// Original canonical encodings for three image floats, two ADDTID and eleven controls.
image_atomic_fcmpswap v[4:5], v2, s[0:7] dmask:3 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_fmin v4, v2, s[0:7] dmask:1 dim:SQ_RSRC_IMG_1D unorm glc
image_atomic_fmax v4, v2, s[0:7] dmask:1 dim:SQ_RSRC_IMG_1D unorm glc
ds_write_addtid_b32 v4 offset:260
ds_read_addtid_b32 v4 offset:260
buffer_gl0_inv
buffer_gl1_inv
s_gl1_inv
s_dcache_inv
s_icache_inv
s_inst_prefetch 1
s_waitcnt_expcnt null, 0
s_waitcnt_lgkmcnt null, 0
s_waitcnt_depctr 0
v_pipeflush_e32
v_pipeflush_e64
