// SPDX-License-Identifier: GPL-3.0-or-later
// Public AMD RDNA2 guide 70648 sections 13.1 and 13.3; LLVM gfx1030.
.text
v_sub_co_ci_u32_e32 v3, vcc_lo, v1, v2, vcc_lo
v_sub_co_ci_u32_e64 v3, vcc_lo, v1, v2, vcc_lo
v_subrev_co_ci_u32_e32 v3, vcc_lo, v1, v2, vcc_lo
v_subrev_co_ci_u32_e64 v3, vcc_lo, v1, v2, vcc_lo
v_add_co_u32 v3, vcc_lo, v1, v2
v_sub_co_u32 v3, vcc_lo, v1, v2
v_subrev_co_u32 v3, vcc_lo, v1, v2
