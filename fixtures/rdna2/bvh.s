// SPDX-License-Identifier: GPL-3.0-or-later
// Encoding fixture: executable subsets contain one query per program.
.text
image_bvh_intersect_ray v[16:19], v[2:12], s[0:3]
s_waitcnt vmcnt(0)
image_bvh64_intersect_ray v[252:255], v[2:13], s[0:3]
s_waitcnt vmcnt(0)
s_endpgm
