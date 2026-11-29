// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding oracle; not an executable shader.
.text
buffer_load_format_x v3, v2, s[0:3], 0 offen offset:16
buffer_load_format_xy v[3:4], v2, s[4:7], 0 offen offset:16
buffer_load_format_xyz v[3:5], v2, s[8:11], 0 offen offset:16
buffer_load_format_xyzw v[3:6], v2, s[12:15], 0 offen offset:16
buffer_store_format_x v3, v2, s[0:3], 0 offen offset:16
buffer_store_format_xy v[3:4], v2, s[4:7], 0 offen offset:16
buffer_store_format_xyz v[3:5], v2, s[8:11], 0 offen offset:16
buffer_store_format_xyzw v[3:6], v2, s[12:15], 0 offen offset:16
buffer_load_dwordx2 v[3:4], v2, s[0:3], 0 offen offset:16
buffer_load_dwordx4 v[3:6], v2, s[0:3], 0 offen offset:16
buffer_load_dwordx3 v[3:5], v2, s[0:3], 0 offen offset:16
buffer_store_byte v3, v2, s[0:3], 0 offen offset:16
buffer_store_byte_d16_hi v3, v2, s[0:3], 0 offen offset:16
buffer_store_short v3, v2, s[0:3], 0 offen offset:16
buffer_store_short_d16_hi v3, v2, s[0:3], 0 offen offset:16
buffer_store_dwordx2 v[3:4], v2, s[0:3], 0 offen offset:16
buffer_store_dwordx4 v[3:6], v2, s[0:3], 0 offen offset:16
buffer_store_dwordx3 v[3:5], v2, s[0:3], 0 offen offset:16
buffer_load_ubyte_d16 v3, v2, s[0:3], 0 offen offset:16
buffer_load_ubyte_d16_hi v3, v2, s[0:3], 0 offen offset:16
buffer_load_sbyte_d16 v3, v2, s[0:3], 0 offen offset:16
buffer_load_sbyte_d16_hi v3, v2, s[0:3], 0 offen offset:16
buffer_load_short_d16 v3, v2, s[0:3], 0 offen offset:16
buffer_load_short_d16_hi v3, v2, s[0:3], 0 offen offset:16
buffer_atomic_swap v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_cmpswap v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_add v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_sub v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_smin v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_umin v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_smax v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_umax v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_and v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_or v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_xor v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_inc v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_dec v3, v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_swap_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_cmpswap_x2 v[3:6], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_add_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_sub_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_smin_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_umin_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_smax_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_umax_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_and_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_or_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_xor_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_inc_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
buffer_atomic_dec_x2 v[3:4], v2, s[0:3], 0 offen offset:16 glc
