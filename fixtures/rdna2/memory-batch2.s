// SPDX-License-Identifier: GPL-3.0-or-later
.text
scratch_load_dwordx4 v[3:6], v2, off
scratch_load_dwordx3 v[3:5], v2, off
scratch_store_byte v2, v3, off
scratch_store_byte_d16_hi v2, v3, off
scratch_store_short v2, v3, off
scratch_store_short_d16_hi v2, v3, off
scratch_store_dword v2, v3, off
scratch_store_dwordx2 v2, v[3:4], off
scratch_store_dwordx4 v2, v[3:6], off
scratch_store_dwordx3 v2, v[3:5], off
scratch_load_ubyte_d16 v3, v2, off
scratch_load_ubyte_d16_hi v3, v2, off
scratch_load_sbyte_d16 v3, v2, off
scratch_load_sbyte_d16_hi v3, v2, off
scratch_load_short_d16 v3, v2, off
scratch_load_short_d16_hi v3, v2, off
global_atomic_swap v9, v[0:1], v3, off glc
global_atomic_cmpswap v9, v[0:1], v[3:4], off glc
global_atomic_add v9, v[0:1], v3, off glc
global_atomic_sub v9, v[0:1], v3, off glc
global_atomic_smin v9, v[0:1], v3, off glc
global_atomic_umin v9, v[0:1], v3, off glc
global_atomic_smax v9, v[0:1], v3, off glc
global_atomic_umax v9, v[0:1], v3, off glc
global_atomic_and v9, v[0:1], v3, off glc
global_atomic_or v9, v[0:1], v3, off glc
global_atomic_xor v9, v[0:1], v3, off glc
global_atomic_inc v9, v[0:1], v3, off glc
global_atomic_dec v9, v[0:1], v3, off glc
global_atomic_swap_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_cmpswap_x2 v[9:10], v[0:1], v[3:6], off glc
global_atomic_add_x2 v[9:10], v[0:1], v[3:4], off glc
global_atomic_sub_x2 v[9:10], v[0:1], v[3:4], off glc
flat_atomic_swap v9, v[0:1], v3 glc
flat_atomic_cmpswap v9, v[0:1], v[3:4] glc
flat_atomic_add v9, v[0:1], v3 glc
flat_atomic_sub v9, v[0:1], v3 glc
flat_atomic_smin v9, v[0:1], v3 glc
flat_atomic_umin v9, v[0:1], v3 glc
flat_atomic_smax v9, v[0:1], v3 glc
flat_atomic_umax v9, v[0:1], v3 glc
flat_atomic_and v9, v[0:1], v3 glc
flat_atomic_or v9, v[0:1], v3 glc
flat_atomic_xor v9, v[0:1], v3 glc
flat_atomic_inc v9, v[0:1], v3 glc
flat_atomic_dec v9, v[0:1], v3 glc
flat_atomic_swap_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_cmpswap_x2 v[9:10], v[0:1], v[3:6] glc
flat_atomic_add_x2 v[9:10], v[0:1], v[3:4] glc
flat_atomic_sub_x2 v[9:10], v[0:1], v[3:4] glc
