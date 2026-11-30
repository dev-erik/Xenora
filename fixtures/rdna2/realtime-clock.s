// SPDX-License-Identifier: GPL-3.0-or-later
// Original scalar fixture: retain the first sample, then XOR both clock halves.
.text
s_memrealtime s[0:1]
s_waitcnt lgkmcnt(0)
s_mov_b32 s2, s0
s_mov_b32 s3, s1
s_memrealtime s[0:1]
s_waitcnt lgkmcnt(0)
s_xor_b32 s2, s2, s0
s_xor_b32 s3, s3, s1
s_endpgm
