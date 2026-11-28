// SPDX-License-Identifier: GPL-3.0-or-later
pub const OPS: &[u32] = &[
    397, 416, 421, 423, 426, 430, 435, 468, 469, 470, 471, 472, 479, 260, 261, 263, 306, 307, 308,
    309, 315, 324, 325, 326, 327, 343, 855, 866, 785,
];
pub const NAMES: &[&str] = &[
    "v_cvt_flr_i32_f32",
    "v_fract_f32",
    "v_exp_f32",
    "v_log_f32",
    "v_rcp_f32",
    "v_rsq_f32",
    "v_sqrt_f32",
    "v_rcp_f16",
    "v_sqrt_f16",
    "v_rsq_f16",
    "v_log_f16",
    "v_exp_f16",
    "v_fract_f16",
    "v_sub_f32",
    "v_subrev_f32",
    "v_mul_legacy_f32",
    "v_add_f16",
    "v_sub_f16",
    "v_subrev_f16",
    "v_mul_f16",
    "v_ldexp_f16",
    "v_cubeid_f32",
    "v_cubesc_f32",
    "v_cubetc_f32",
    "v_cubema_f32",
    "v_med3_f32",
    "v_med3_f16",
    "v_ldexp_f32",
    "v_pack_b32_f16",
];
pub const FORMS: &[(u32, bool)] = &[
    (397, false),
    (397, true),
    (416, false),
    (416, true),
    (421, false),
    (421, true),
    (423, false),
    (423, true),
    (426, false),
    (426, true),
    (430, false),
    (430, true),
    (435, false),
    (435, true),
    (468, false),
    (468, true),
    (469, false),
    (469, true),
    (470, false),
    (470, true),
    (471, false),
    (471, true),
    (472, false),
    (472, true),
    (479, false),
    (479, true),
    (260, false),
    (260, true),
    (261, false),
    (261, true),
    (263, false),
    (263, true),
    (306, false),
    (306, true),
    (307, false),
    (307, true),
    (308, false),
    (308, true),
    (309, false),
    (309, true),
    (315, false),
    (315, true),
    (324, true),
    (325, true),
    (326, true),
    (327, true),
    (343, true),
    (855, true),
    (866, true),
    (785, true),
];
pub fn arity(op: u32) -> usize {
    match op {
        397 => 1,
        416 => 1,
        421 => 1,
        423 => 1,
        426 => 1,
        430 => 1,
        435 => 1,
        468 => 1,
        469 => 1,
        470 => 1,
        471 => 1,
        472 => 1,
        479 => 1,
        260 => 2,
        261 => 2,
        263 => 2,
        306 => 2,
        307 => 2,
        308 => 2,
        309 => 2,
        315 => 2,
        324 => 3,
        325 => 3,
        326 => 3,
        327 => 3,
        343 => 3,
        855 => 3,
        866 => 2,
        785 => 2,
        _ => panic!("unknown math opcode"),
    }
}
pub fn retains(op: u32) -> bool {
    match op {
        397 => false,
        416 => false,
        421 => false,
        423 => false,
        426 => false,
        430 => false,
        435 => false,
        468 => true,
        469 => true,
        470 => true,
        471 => true,
        472 => true,
        479 => true,
        260 => false,
        261 => false,
        263 => false,
        306 => true,
        307 => true,
        308 => true,
        309 => true,
        315 => true,
        324 => false,
        325 => false,
        326 => false,
        327 => false,
        343 => false,
        855 => true,
        866 => false,
        785 => false,
        _ => panic!("unknown math opcode"),
    }
}
pub fn paired(op: u32) -> bool {
    match op {
        397 => true,
        416 => true,
        421 => true,
        423 => true,
        426 => true,
        430 => true,
        435 => true,
        468 => true,
        469 => true,
        470 => true,
        471 => true,
        472 => true,
        479 => true,
        260 => true,
        261 => true,
        263 => true,
        306 => true,
        307 => true,
        308 => true,
        309 => true,
        315 => true,
        324 => false,
        325 => false,
        326 => false,
        327 => false,
        343 => false,
        855 => false,
        866 => false,
        785 => false,
        _ => panic!("unknown math opcode"),
    }
}

pub const ROWS: &[(u32, u32, u32, [u32; 29])] = &[
    (
        0x00000000,
        0x80000000,
        0x3f800000,
        [
            0x00000000, 0x00000000, 0x3f800000, 0xff800000, 0x7f800000, 0x7f800000, 0x00000000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0x00000000,
            0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x40800000, 0x00000000, 0x00000000, 0x40000000, 0x00000000, 0x00000000, 0x00000000,
            0x00000000,
        ],
    ),
    (
        0x80000000,
        0x00000000,
        0xbf800000,
        [
            0x00000000, 0x00000000, 0x3f800000, 0xff800000, 0xff800000, 0xff800000, 0x80000000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0x80000000,
            0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x40a00000, 0x00000000, 0x80000000, 0xc0000000, 0x00000000, 0x00000000, 0x80000000,
            0x00000000,
        ],
    ),
    (
        0x3f800000,
        0x40000000,
        0x40400000,
        [
            0x00000001, 0x00000000, 0x40000000, 0x00000000, 0x3f800000, 0x3f800000, 0x3f800000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0xbf800000,
            0x3f800000, 0x40000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x40800000, 0x3f800000, 0xc0000000, 0x40c00000, 0x40000000, 0x00000000, 0x7f800000,
            0x00000000,
        ],
    ),
    (
        0xbf800000,
        0xc0000000,
        0xc0400000,
        [
            0xffffffff, 0x00000000, 0x3f000000, 0xffc00000, 0xbf800000, 0xffc00000, 0xffc00000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0x3f800000,
            0xbf800000, 0x40000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x40a00000, 0x3f800000, 0x40000000, 0xc0c00000, 0xc0000000, 0x00000000, 0x80000000,
            0x00000000,
        ],
    ),
    (
        0x3fc00000,
        0x3f000000,
        0x3f800000,
        [
            0x00000001, 0x3f000000, 0x403504f3, 0x3f15c01a, 0x3f2aaaab, 0x3f5105ec, 0x3f9cc471,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0x3f800000,
            0xbf800000, 0x3f400000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x00000000, 0xbf800000, 0xbf000000, 0x40400000, 0x3f800000, 0x00000000, 0x7f800000,
            0x00000000,
        ],
    ),
    (
        0xbfc00000,
        0x3f000000,
        0xbf800000,
        [
            0xfffffffe, 0x3f000000, 0x3eb504f3, 0xffc00000, 0xbf2aaaab, 0xffc00000, 0xffc00000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0xc0000000,
            0x40000000, 0xbf400000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x3f800000, 0xbf800000, 0xbf000000, 0xc0400000, 0xbf800000, 0x00000000, 0xff800000,
            0x00000000,
        ],
    ),
    (
        0x00000001,
        0x80000001,
        0x00800000,
        [
            0x00000000, 0x00000001, 0x3f800000, 0xff800000, 0x7f800000, 0x7f800000, 0x00000000,
            0x00007c00, 0x00000c00, 0x00006c00, 0x0000ce00, 0x00003c00, 0x00000001, 0x00000000,
            0x80000000, 0x00000000, 0x00000002, 0x00000000, 0x00000000, 0x00000000, 0x00000002,
            0x40800000, 0x00000001, 0x00000001, 0x01000000, 0x00000001, 0x00000001, 0x00000000,
            0x00010001,
        ],
    ),
    (
        0x007fffff,
        0x00800000,
        0x807fffff,
        [
            0x00000000, 0x007fffff, 0x3f800000, 0xff800000, 0x7f800000, 0x7f800000, 0x00000000,
            0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x80800000,
            0x00800000, 0x00000000, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00,
            0x40000000, 0x007fffff, 0x807fffff, 0x01000000, 0x007fffff, 0x00000000, 0x7f800000,
            0x0000ffff,
        ],
    ),
    (
        0x7f800000,
        0xff800000,
        0x00000000,
        [
            0x7fffffff, 0xffc00000, 0x7f800000, 0x7f800000, 0x00000000, 0x00000000, 0x7f800000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0x7f800000,
            0xff800000, 0xff800000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x40400000, 0x7f800000, 0x80000000, 0xff800000, 0x00000000, 0x00000000, 0x7f800000,
            0x00000000,
        ],
    ),
    (
        0xff800000,
        0x3f800000,
        0x7f800000,
        [
            0x80000000, 0xffc00000, 0x00000000, 0xffc00000, 0x80000000, 0xffc00000, 0xffc00000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0xff800000,
            0x7f800000, 0xff800000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
            0x40800000, 0xff800000, 0xbf800000, 0x7f800000, 0x3f800000, 0x00000000, 0xff800000,
            0x00000000,
        ],
    ),
    (
        0x7f800001,
        0x40000000,
        0x3f800000,
        [
            0x00000000, 0xffc00000, 0xffc00000, 0xffc00000, 0xffc00000, 0xffc00000, 0xffc00000,
            0x00007c00, 0x00000c00, 0x00006c00, 0x0000ce00, 0x00003c00, 0x00000001, 0xffc00000,
            0xffc00000, 0xffc00000, 0x00000001, 0x00000001, 0x00008001, 0x00000000, 0x00000001,
            0x00000000, 0xbf800000, 0xc0000000, 0x7fc00001, 0x3f800000, 0x00000000, 0xffc00000,
            0x00000001,
        ],
    ),
    (
        0x7fc12345,
        0x7f800001,
        0xbf800000,
        [
            0x00000000, 0xffc00000, 0xffc00000, 0xffc00000, 0xffc00000, 0xffc00000, 0xffc00000,
            0x00005467, 0x00002fa0, 0x00004832, 0x0000c623, 0x00003c0a, 0x00002345, 0xffc00000,
            0xffc00000, 0xffc00000, 0x00002345, 0x00002345, 0x0000a345, 0x00000000, 0x00002745,
            0x00000000, 0x3f800000, 0xff800001, 0x7fc12345, 0xbf800000, 0x00000001, 0xffc00000,
            0x00012345,
        ],
    ),
    (
        0x7f7fffff,
        0x00000001,
        0x3f000000,
        [
            0x7fffffff, 0x00000000, 0x7f800000, 0x43000000, 0x00000000, 0x1f800000, 0x5f7fffff,
            0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x7f7fffff,
            0xff7fffff, 0x00000000, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00,
            0x00000000, 0xbf000000, 0x80000001, 0x7f800000, 0x3f000000, 0x00000000, 0x7f800000,
            0x0001ffff,
        ],
    ),
    (
        0x3f7fffff,
        0xffffffff,
        0x3f800001,
        [
            0x00000000, 0x3f7fffff, 0x3fffffff, 0xb3b8aa3c, 0x3f800001, 0x3f800000, 0x3f7fffff,
            0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0xffc00000,
            0xffc00000, 0xffc00000, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00,
            0x00000000, 0xbf800001, 0x7fffffff, 0x3fffffff, 0x3f7fffff, 0x00000001, 0x3effffff,
            0xffffffff,
        ],
    ),
    (
        0x40200000,
        0x00000002,
        0xc0200000,
        [
            0x00000002, 0x3f000000, 0x40b504f3, 0x3fa934f1, 0x3ecccccd, 0x3f21e89b, 0x3fca62c2,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0x40200000,
            0xc0200000, 0x00000000, 0x00000002, 0x00008002, 0x00000002, 0x00000000, 0x00000000,
            0x40a00000, 0xc0200000, 0x80000002, 0xc0a00000, 0x00000002, 0x00000000, 0x41200000,
            0x00020000,
        ],
    ),
    (
        0x80000001,
        0x7fffffff,
        0x80000000,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xff800000, 0xff800000, 0xff800000, 0x80000000,
            0x00007c00, 0x00000c00, 0x00006c00, 0x0000ce00, 0x00003c00, 0x00000001, 0xffc00000,
            0xffc00000, 0x00000000, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x00000000,
            0x3f800000, 0x80000000, 0xffffffff, 0x80000002, 0x80000001, 0x00000000, 0xff800000,
            0xffff0001,
        ],
    ),
    (
        0xa5a50000,
        0x5a5a8000,
        0x12343c00,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd946980c, 0xffc00000, 0xffc00000,
            0x00007c00, 0x00000000, 0x00007c00, 0x0000fc00, 0x00003c00, 0x00000000, 0xda5a8000,
            0x5a5a8000, 0xc08cd480, 0x00000000, 0x00000000, 0x00008000, 0x00008000, 0x00000000,
            0x40000000, 0xa5a50000, 0x12343c00, 0x5ada8000, 0x12343c00, 0x00000000, 0xff800000,
            0x80000000,
        ],
    ),
    (
        0xa5a58000,
        0x5a5a0000,
        0x1234bc00,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd945fe74, 0xffc00000, 0xffc00000,
            0x0000fc00, 0x00008000, 0x0000fc00, 0x0000fc00, 0x00003c00, 0x00000000, 0xda5a0000,
            0x5a5a0000, 0xc08cef00, 0x00000000, 0x00008000, 0x00000000, 0x00008000, 0x00008000,
            0x40000000, 0xa5a58000, 0x1234bc00, 0x5ada0000, 0x1234bc00, 0x00000000, 0xff800000,
            0x00008000,
        ],
    ),
    (
        0xa5a53c00,
        0x5a5a4000,
        0x12344200,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd9464fef, 0xffc00000, 0xffc00000,
            0x00003c00, 0x00003c00, 0x00003c00, 0x00000000, 0x00004000, 0x00000000, 0xda5a4000,
            0x5a5a4000, 0xc08cde67, 0x00004200, 0x0000bc00, 0x00003c00, 0x00004000, 0x00007c00,
            0x40000000, 0xa5a53c00, 0x12344200, 0x5ada4000, 0x12344200, 0x00004000, 0xff800000,
            0x40003c00,
        ],
    ),
    (
        0xa5a5bc00,
        0x5a5ac000,
        0x1234c200,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd945b6c6, 0xffc00000, 0xffc00000,
            0x0000bc00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x00003800, 0x00000000, 0xda5ac000,
            0x5a5ac000, 0xc08d9e65, 0x0000c200, 0x00003c00, 0x0000bc00, 0x00004000, 0x00008000,
            0x40000000, 0xa5a5bc00, 0x1234c200, 0x5adac000, 0x1234c200, 0x0000c000, 0xff800000,
            0xc000bc00,
        ],
    ),
    (
        0xa5a53e00,
        0x5a5a3800,
        0x12343c00,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd9464d89, 0xffc00000, 0xffc00000,
            0x00003955, 0x00003ce6, 0x00003a88, 0x000038ae, 0x000041a8, 0x00003800, 0xda5a3800,
            0x5a5a3800, 0xc08cdaf2, 0x00004000, 0x00003c00, 0x0000bc00, 0x00003a00, 0x00007c00,
            0x40000000, 0xa5a53e00, 0x12343c00, 0x5ada3800, 0x12343c00, 0x00003c00, 0xff800000,
            0x38003e00,
        ],
    ),
    (
        0xa5a5be00,
        0x5a5a3800,
        0x1234bc00,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd945b463, 0xffc00000, 0xffc00000,
            0x0000b955, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x000035a8, 0x00003800, 0xda5a3800,
            0x5a5a3800, 0xc08d480e, 0x0000bc00, 0x0000c000, 0x00004000, 0x0000ba00, 0x0000fc00,
            0x40000000, 0xa5a5be00, 0x1234bc00, 0x5ada3800, 0x1234bc00, 0x0000bc00, 0xff800000,
            0x3800be00,
        ],
    ),
    (
        0xa5a50001,
        0x5a5a8001,
        0x12340400,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd946980b, 0xffc00000, 0xffc00000,
            0x00007c00, 0x00000c00, 0x00006c00, 0x0000ce00, 0x00003c00, 0x00000001, 0xda5a8001,
            0x5a5a8001, 0xc08cd481, 0x00000000, 0x00000002, 0x00008002, 0x00008000, 0x00000000,
            0x40000000, 0xa5a50001, 0x12340400, 0x5ada8001, 0x12340400, 0x00000001, 0xff800000,
            0x80010001,
        ],
    ),
    (
        0xa5a503ff,
        0x5a5a0400,
        0x123483ff,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd946933d, 0xffc00000, 0xffc00000,
            0x00007401, 0x00001fff, 0x00005801, 0x0000cb00, 0x00003c00, 0x000003ff, 0xda5a0400,
            0x5a5a0400, 0xc08c87fb, 0x000007ff, 0x00008001, 0x00000001, 0x00000000, 0x00007c00,
            0x40000000, 0xa5a503ff, 0x123483ff, 0x5ada0400, 0x123483ff, 0x000003ff, 0xff800000,
            0x040003ff,
        ],
    ),
    (
        0xa5a57c00,
        0x5a5afc00,
        0x12340000,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd946033d, 0xffc00000, 0xffc00000,
            0x00000000, 0x00007c00, 0x00000000, 0x00007c00, 0x00007c00, 0x0000fe00, 0xda5afc00,
            0x5a5afc00, 0xc08d8e7e, 0x0000fe00, 0x00007c00, 0x0000fc00, 0x0000fc00, 0x00007c00,
            0x40000000, 0xa5a57c00, 0x12340000, 0x5adafc00, 0x12340000, 0x00000000, 0xff800000,
            0xfc007c00,
        ],
    ),
    (
        0xa5a5fc00,
        0x5a5a3c00,
        0x12347c00,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd9456a8a, 0xffc00000, 0xffc00000,
            0x00008000, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x00000000, 0x0000fe00, 0xda5a3c00,
            0x5a5a3c00, 0xc08d7f7f, 0x0000fc00, 0x0000fc00, 0x00007c00, 0x0000fc00, 0x0000fc00,
            0x40000000, 0xa5a5fc00, 0x12347c00, 0x5ada3c00, 0x12347c00, 0x00003c00, 0xff800000,
            0x3c00fc00,
        ],
    ),
    (
        0xa5a57c01,
        0x5a5a4000,
        0x12343c00,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd946033c, 0xffc00000, 0xffc00000,
            0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0xda5a4000,
            0x5a5a4000, 0xc08d14f8, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00,
            0x40000000, 0xa5a57c01, 0x12343c00, 0x5ada4000, 0x12343c00, 0x00003c00, 0xff800000,
            0x40007c01,
        ],
    ),
    (
        0xa5a57e45,
        0x5a5a7c01,
        0x1234bc00,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd9460086, 0xffc00000, 0xffc00000,
            0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0xda5a7c01,
            0x5a5a7c01, 0xc08d3db1, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00,
            0x40000000, 0xa5a57e45, 0x1234bc00, 0x5ada7c01, 0x1234bc00, 0x0000bc00, 0xff800000,
            0x7c017e45,
        ],
    ),
    (
        0xa5a57bff,
        0x5a5a0001,
        0x12343800,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd946033e, 0xffc00000, 0xffc00000,
            0x00000100, 0x00005bff, 0x00001c00, 0x00004c00, 0x00007c00, 0x00000000, 0xda5a0001,
            0x5a5a0001, 0xc08ceb98, 0x00007bff, 0x00007bff, 0x0000fbff, 0x00001bff, 0x00007c00,
            0x40000000, 0xa5a57bff, 0x12343800, 0x5ada0001, 0x12343800, 0x00003800, 0xff800000,
            0x00017bff,
        ],
    ),
    (
        0xa5a53bff,
        0x5a5affff,
        0x12343c01,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd9464ff1, 0xffc00000, 0xffc00000,
            0x00003c01, 0x00003bff, 0x00003c00, 0x000091c6, 0x00003fff, 0x00003bff, 0xda5affff,
            0x5a5affff, 0xc08d5a52, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x000037ff,
            0x40000000, 0xa5a53bff, 0x12343c01, 0x5adaffff, 0x12343c01, 0x00003bff, 0xff800000,
            0xffff3bff,
        ],
    ),
    (
        0xa5a54100,
        0x5a5a0002,
        0x1234c100,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd94649ef, 0xffc00000, 0xffc00000,
            0x00003666, 0x00003e53, 0x0000390f, 0x00003d4a, 0x000045a8, 0x00003800, 0xda5a0002,
            0x5a5a0002, 0xc08cb95b, 0x00004100, 0x00004100, 0x0000c100, 0x00000005, 0x00004900,
            0x40000000, 0xa5a54100, 0x1234c100, 0x5ada0002, 0x1234c100, 0x00000002, 0xff800000,
            0x00024100,
        ],
    ),
    (
        0xa5a58001,
        0x5a5a7fff,
        0x12348000,
        [
            0xffffffff, 0x3f800000, 0x3f800000, 0xffc00000, 0xd945fe73, 0xffc00000, 0xffc00000,
            0x0000fc00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x00003c00, 0x00003c00, 0xda5a7fff,
            0x5a5a7fff, 0xc08d41c0, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fe00, 0x0000fc00,
            0x40000000, 0xa5a58001, 0x12348000, 0x5ada7fff, 0x12348000, 0x00008001, 0xff800000,
            0x7fff8001,
        ],
    ),
];
// Reference-word comparison: one FP32 transcendental step, exact FP16 rounding.
// Native readbacks use numerical_match below to enforce mathematical ULP bounds.
pub fn equivalent(op: u32, actual: u32, expected: u32) -> bool {
    if actual == expected {
        return true;
    }
    if op == 397 || op == 785 {
        return false;
    }
    let half = retains(op);
    if half && actual >> 16 != expected >> 16 {
        return false;
    }
    let (a, b) = if half {
        (actual & 65535, expected & 65535)
    } else {
        (actual, expected)
    };
    let (sign, inf) = if half {
        (32768, 31744)
    } else {
        (0x80000000, 0x7f800000)
    };
    let (am, bm) = (a & (sign - 1), b & (sign - 1));
    if am > inf && bm > inf {
        return true;
    }
    if am == 0 || bm == 0 || am >= inf || bm >= inf || (a & sign) != (b & sign) {
        return false;
    }
    !half && matches!(op, 421 | 423 | 426 | 430 | 435) && a.abs_diff(b) <= 1
}

// Public AMD error limits, measured against host binary64 mathematical values.
// This applies only to the transcendental operations; register retention and
// special values remain exact. No tolerance is applied to integer/packing paths.
pub fn numerical_match(op: u32, input: u32, actual: u32, expected: u32) -> bool {
    if equivalent(op, actual, expected)
        && (actual == expected || !matches!(op, 421 | 423 | 426 | 430 | 435))
    {
        return true;
    }
    let half = retains(op);
    if !matches!(op, 421 | 423 | 426 | 430 | 435 | 468..=472) {
        return equivalent(op, actual, expected);
    }
    if half && actual >> 16 != expected >> 16 {
        return false;
    }
    let decode = |word: u32| -> f64 {
        if !half {
            return f64::from(f32::from_bits(word));
        }
        let h = word & 65535;
        let exponent = (h >> 10) & 31;
        let fraction = h & 1023;
        let magnitude = if exponent == 31 {
            if fraction == 0 {
                f64::INFINITY
            } else {
                f64::NAN
            }
        } else {
            f64::from(fraction + if exponent == 0 { 0 } else { 1024 })
                * 2f64.powi(if exponent == 0 {
                    -24
                } else {
                    exponent as i32 - 25
                })
        };
        if h & 32768 != 0 {
            -magnitude
        } else {
            magnitude
        }
    };
    let mut x = decode(input);
    if !half && x.abs() < f64::from(f32::MIN_POSITIVE) {
        x = 0.0f64.copysign(x);
    }
    let exact = match op {
        421 | 472 => x.exp2(),
        423 | 471 => x.log2(),
        426 | 468 => x.recip(),
        430 | 470 => x.sqrt().recip(),
        435 | 469 => x.sqrt(),
        _ => unreachable!(),
    };
    let got = decode(actual);
    if !exact.is_finite() || !got.is_finite() || exact == 0.0 || got == 0.0 {
        return equivalent(op, actual, expected);
    }
    if got.is_sign_negative() != exact.is_sign_negative() {
        return false;
    }
    let step = 2f64.powi(
        (exact.abs().log2().floor() as i32 - if half { 10 } else { 23 }).max(if half {
            -24
        } else {
            -149
        }),
    );
    (got - exact).abs() <= step * if half { 0.51 } else { 1.0 }
}
