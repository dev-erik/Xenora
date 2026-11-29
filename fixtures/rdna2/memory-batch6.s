// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding-only corpus; entries are not one executable program.
tbuffer_load_format_x v4, v2, s[0:3], 0 format:20 offen offset:16
tbuffer_load_format_xy v[4:5], v2, s[0:3], 0 format:62 offen offset:16
tbuffer_load_format_xyz v[4:6], v2, s[0:3], 0 format:72 offen offset:16
tbuffer_load_format_xyzw v[4:7], v2, s[0:3], 0 format:75 offen offset:16
tbuffer_store_format_x v4, v2, s[0:3], 0 format:20 offen offset:16
tbuffer_store_format_xy v[4:5], v2, s[0:3], 0 format:62 offen offset:16
tbuffer_store_format_xyz v[4:6], v2, s[0:3], 0 format:72 offen offset:16
tbuffer_store_format_xyzw v[4:7], v2, s[0:3], 0 format:75 offen offset:16
tbuffer_load_format_d16_x v4, v2, s[0:3], 0 format:20 offen offset:16
tbuffer_load_format_d16_xy v4, v2, s[0:3], 0 format:62 offen offset:16
tbuffer_load_format_d16_xyz v[4:5], v2, s[0:3], 0 format:72 offen offset:16
tbuffer_load_format_d16_xyzw v[4:5], v2, s[0:3], 0 format:75 offen offset:16
tbuffer_store_format_d16_x v4, v2, s[0:3], 0 format:20 offen offset:16
tbuffer_store_format_d16_xy v4, v2, s[0:3], 0 format:62 offen offset:16
tbuffer_store_format_d16_xyz v[4:5], v2, s[0:3], 0 format:72 offen offset:16
tbuffer_store_format_d16_xyzw v[4:5], v2, s[0:3], 0 format:75 offen offset:16
buffer_load_format_d16_hi_x v4, v2, s[0:3], 0 offen offset:16
buffer_store_format_d16_hi_x v4, v2, s[0:3], 0 offen offset:16
buffer_load_format_d16_x v4, v2, s[0:3], 0 offen offset:16
buffer_load_format_d16_xy v4, v2, s[0:3], 0 offen offset:16
buffer_load_format_d16_xyz v[4:5], v2, s[0:3], 0 offen offset:16
buffer_load_format_d16_xyzw v[4:5], v2, s[0:3], 0 offen offset:16
buffer_store_format_d16_x v4, v2, s[0:3], 0 offen offset:16
buffer_store_format_d16_xy v4, v2, s[0:3], 0 offen offset:16
buffer_store_format_d16_xyz v[4:5], v2, s[0:3], 0 offen offset:16
buffer_store_format_d16_xyzw v[4:5], v2, s[0:3], 0 offen offset:16
buffer_atomic_csub v4, v2, s[0:3], 0 offen offset:16 glc
s_load_dword s16, s[0:1], 0x0
s_load_dwordx2 s[16:17], s[0:1], 0x0
s_load_dwordx4 s[16:19], s[0:1], 0x0
s_load_dwordx8 s[16:23], s[0:1], 0x0
s_load_dwordx16 s[16:31], s[0:1], 0x0
s_buffer_load_dword s16, s[0:3], 0x0
s_buffer_load_dwordx2 s[16:17], s[0:3], 0x0
s_buffer_load_dwordx4 s[16:19], s[0:3], 0x0
s_buffer_load_dwordx8 s[16:23], s[0:3], 0x0
s_buffer_load_dwordx16 s[16:31], s[0:3], 0x0
ds_write2st64_b32 v2, v4, v8 offset0:0 offset1:1
ds_wrxchg2st64_rtn_b32 v[12:13], v2, v4, v8 offset0:0 offset1:1
ds_read2st64_b32 v[12:13], v2 offset0:0 offset1:1
ds_write2st64_b64 v2, v[4:5], v[8:9] offset0:0 offset1:1
ds_wrxchg2st64_rtn_b64 v[12:15], v2, v[4:5], v[8:9] offset0:0 offset1:1
ds_read2st64_b64 v[12:15], v2 offset0:0 offset1:1
ds_write_b96 v2, v[4:6] offset:16
ds_write_b128 v2, v[4:7] offset:16
ds_read_b96 v[12:14], v2 offset:16
ds_read_b128 v[12:15], v2 offset:16
ds_wrap_rtn_b32 v12, v2, v4, v8 offset:16
global_atomic_csub v12, v[0:1], v4, off offset:16 glc
ds_nop
