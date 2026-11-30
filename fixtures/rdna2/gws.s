// SPDX-License-Identifier: GPL-3.0-or-later
.text
// Canonical encoding fixture; execution uses three independent bounded streams.
ds_gws_sema_release_all gds
ds_gws_init v255 gds
ds_gws_sema_v gds
ds_gws_sema_br v3 gds
ds_gws_sema_p gds
ds_gws_barrier v2 offset:1 gds
s_waitcnt lgkmcnt(0)
s_endpgm
