// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding matrix; tests execute each form with initialized sources.
.text
s_wqm_b32 s10, s8
s_wqm_b64 s[10:11], s[8:9]
s_and_saveexec_b64 s[10:11], s[8:9]
s_or_saveexec_b64 s[10:11], s[8:9]
s_xor_saveexec_b64 s[10:11], s[8:9]
s_andn2_saveexec_b64 s[10:11], s[8:9]
s_orn2_saveexec_b64 s[10:11], s[8:9]
s_nand_saveexec_b64 s[10:11], s[8:9]
s_nor_saveexec_b64 s[10:11], s[8:9]
s_xnor_saveexec_b64 s[10:11], s[8:9]
s_andn1_saveexec_b64 s[10:11], s[8:9]
s_orn1_saveexec_b64 s[10:11], s[8:9]
s_and_saveexec_b32 s10, s8
s_or_saveexec_b32 s10, s8
s_xor_saveexec_b32 s10, s8
s_andn2_saveexec_b32 s10, s8
s_orn2_saveexec_b32 s10, s8
s_nand_saveexec_b32 s10, s8
s_nor_saveexec_b32 s10, s8
s_xnor_saveexec_b32 s10, s8
s_andn1_saveexec_b32 s10, s8
s_orn1_saveexec_b32 s10, s8
s_endpgm
