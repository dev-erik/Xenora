// SPDX-License-Identifier: GPL-3.0-or-later
// One final request, count1 in lane0, synthetic M0 launch binding supplied externally.
.text
ds_ordered_count v8, v2 offset:768 gds
s_waitcnt_lgkmcnt null, 0
s_waitcnt_expcnt null, 0
s_endpgm
