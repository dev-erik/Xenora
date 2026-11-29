// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding corpus only; not an executable shader.
.text
ds_write2_b32 v2, v3, v5 offset0:1 offset1:7
ds_cmpst_b32 v2, v3, v5 offset:4
ds_write_b8 v2, v3 offset:4
ds_write_b16 v2, v3 offset:4
ds_wrxchg_rtn_b32 v9, v2, v3 offset:4
ds_wrxchg2_rtn_b32 v[9:10], v2, v3, v5 offset0:1 offset1:7
ds_cmpst_rtn_b32 v9, v2, v3, v5 offset:4
ds_read2_b32 v[9:10], v2 offset0:1 offset1:7
ds_add_u64 v2, v[3:4] offset:4
ds_sub_u64 v2, v[3:4] offset:4
ds_rsub_u64 v2, v[3:4] offset:4
ds_inc_u64 v2, v[3:4] offset:4
ds_dec_u64 v2, v[3:4] offset:4
ds_min_i64 v2, v[3:4] offset:4
ds_max_i64 v2, v[3:4] offset:4
ds_min_u64 v2, v[3:4] offset:4
ds_max_u64 v2, v[3:4] offset:4
ds_and_b64 v2, v[3:4] offset:4
ds_or_b64 v2, v[3:4] offset:4
ds_xor_b64 v2, v[3:4] offset:4
ds_mskor_b64 v2, v[3:4], v[5:6] offset:4
ds_write_b64 v2, v[3:4] offset:4
ds_write2_b64 v2, v[3:4], v[5:6] offset0:1 offset1:7
ds_cmpst_b64 v2, v[3:4], v[5:6] offset:4
ds_add_rtn_u64 v[9:10], v2, v[3:4] offset:4
ds_sub_rtn_u64 v[9:10], v2, v[3:4] offset:4
ds_rsub_rtn_u64 v[9:10], v2, v[3:4] offset:4
ds_inc_rtn_u64 v[9:10], v2, v[3:4] offset:4
ds_dec_rtn_u64 v[9:10], v2, v[3:4] offset:4
ds_min_rtn_i64 v[9:10], v2, v[3:4] offset:4
ds_max_rtn_i64 v[9:10], v2, v[3:4] offset:4
ds_min_rtn_u64 v[9:10], v2, v[3:4] offset:4
ds_max_rtn_u64 v[9:10], v2, v[3:4] offset:4
ds_and_rtn_b64 v[9:10], v2, v[3:4] offset:4
ds_or_rtn_b64 v[9:10], v2, v[3:4] offset:4
ds_xor_rtn_b64 v[9:10], v2, v[3:4] offset:4
ds_mskor_rtn_b64 v[9:10], v2, v[3:4], v[5:6] offset:4
ds_wrxchg_rtn_b64 v[9:10], v2, v[3:4] offset:4
ds_wrxchg2_rtn_b64 v[9:12], v2, v[3:4], v[5:6] offset0:1 offset1:7
ds_cmpst_rtn_b64 v[9:10], v2, v[3:4], v[5:6] offset:4
ds_read_b64 v[9:10], v2 offset:4
ds_read2_b64 v[9:12], v2 offset0:1 offset1:7
ds_write_b8_d16_hi v2, v3 offset:4
ds_write_b16_d16_hi v2, v3 offset:4
ds_read_u8_d16 v9, v2 offset:4
ds_read_u8_d16_hi v9, v2 offset:4
ds_read_i8_d16 v9, v2 offset:4
ds_read_i8_d16_hi v9, v2 offset:4
ds_read_u16_d16 v9, v2 offset:4
ds_read_u16_d16_hi v9, v2 offset:4
