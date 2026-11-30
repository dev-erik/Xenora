// SPDX-License-Identifier: GPL-3.0-or-later
// Original bounded fragment fixture: resource0, sampler8, affine coordinates v2/v3.
.text
image_get_lod v[16:17], v[2:3], s[0:7], s[8:11] dmask:0x3 dim:SQ_RSRC_IMG_2D
s_waitcnt vmcnt(0)
s_endpgm
