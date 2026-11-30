// SPDX-License-Identifier: GPL-3.0-or-later
// Dedicated 1152-word wave ABI: read first plane and copy to base plane.
.text
global_load_dword_addtid v8, s[0:1] offset:-2048
s_waitcnt vmcnt(0)
global_store_dword_addtid v8, s[0:1]
s_waitcnt_vscnt null, 0
v_mov_b32_e32 v3, v8
s_endpgm
