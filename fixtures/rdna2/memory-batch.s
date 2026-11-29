// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding matrix from public AMD RDNA2 ISA and native LLVM gfx1030.
.text
global_load_ubyte v3, v[0:1], off
global_load_sbyte v3, v[0:1], off
global_load_ushort v3, v[0:1], off
global_load_sshort v3, v[0:1], off
global_load_dword v3, v[0:1], off
global_load_dwordx2 v[3:4], v[0:1], off
global_load_dwordx4 v[3:6], v[0:1], off
global_load_dwordx3 v[3:5], v[0:1], off
global_store_byte v[0:1], v3, off
global_store_byte_d16_hi v[0:1], v3, off
global_store_short v[0:1], v3, off
global_store_short_d16_hi v[0:1], v3, off
global_store_dword v[0:1], v3, off
global_store_dwordx2 v[0:1], v[3:4], off
global_store_dwordx4 v[0:1], v[3:6], off
global_store_dwordx3 v[0:1], v[3:5], off
global_load_ubyte_d16 v3, v[0:1], off
global_load_ubyte_d16_hi v3, v[0:1], off
global_load_sbyte_d16 v3, v[0:1], off
global_load_sbyte_d16_hi v3, v[0:1], off
global_load_short_d16 v3, v[0:1], off
global_load_short_d16_hi v3, v[0:1], off
flat_load_ubyte v3, v[0:1]
flat_load_sbyte v3, v[0:1]
flat_load_ushort v3, v[0:1]
flat_load_sshort v3, v[0:1]
flat_load_dword v3, v[0:1]
flat_load_dwordx2 v[3:4], v[0:1]
flat_load_dwordx4 v[3:6], v[0:1]
flat_load_dwordx3 v[3:5], v[0:1]
flat_store_byte v[0:1], v3
flat_store_byte_d16_hi v[0:1], v3
flat_store_short v[0:1], v3
flat_store_short_d16_hi v[0:1], v3
flat_store_dword v[0:1], v3
flat_store_dwordx2 v[0:1], v[3:4]
flat_store_dwordx4 v[0:1], v[3:6]
flat_store_dwordx3 v[0:1], v[3:5]
flat_load_ubyte_d16 v3, v[0:1]
flat_load_ubyte_d16_hi v3, v[0:1]
flat_load_sbyte_d16 v3, v[0:1]
flat_load_sbyte_d16_hi v3, v[0:1]
flat_load_short_d16 v3, v[0:1]
flat_load_short_d16_hi v3, v[0:1]
scratch_load_ubyte v3, v2, off
scratch_load_sbyte v3, v2, off
scratch_load_ushort v3, v2, off
scratch_load_sshort v3, v2, off
scratch_load_dword v3, v2, off
scratch_load_dwordx2 v[3:4], v2, off
