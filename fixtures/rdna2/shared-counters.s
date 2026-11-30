// SPDX-License-Identifier: GPL-3.0-or-later
.text
ds_append v3 offset:60
s_waitcnt lgkmcnt(0)
s_barrier
ds_consume v3 offset:60
s_waitcnt lgkmcnt(0)
s_endpgm
