// SPDX-License-Identifier: GPL-3.0-or-later
// Public AMD RDNA2 ISA 70648 sections 12.3/13.1; LLVM gfx1030 encoding matrix.
.text
s_quadmask_b32 s20, s16
s_quadmask_b64 s[20:21], s[16:17]
s_andn1_wrexec_b64 s[20:21], s[16:17]
s_andn2_wrexec_b64 s[20:21], s[16:17]
s_andn1_wrexec_b32 s20, s16
s_andn2_wrexec_b32 s20, s16
v_cndmask_b32_e32 v3, v1, v2, vcc_lo
v_cndmask_b32_e64 v3, v1, v2, vcc_lo
v_add_co_ci_u32_e32 v3, vcc_lo, v1, v2, vcc_lo
v_add_co_ci_u32_e64 v3, vcc_lo, v1, v2, vcc_lo
