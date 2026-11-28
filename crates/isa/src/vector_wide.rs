// SPDX-License-Identifier: GPL-3.0-or-later
pub const fn wide_input_pair(op: u16) -> bool {
    !matches!(op, 388 | 400 | 406 | 767 | 768 | 769)
}
pub const fn wide_output_pair(op: u16) -> bool {
    !matches!(op, 387 | 399 | 405 | 444)
}
pub const fn wide_opcode(op: u16) -> bool {
    matches!(
        op,
        360 | 372
            | 431
            | 433
            | 436
            | 387
            | 388
            | 399
            | 400
            | 405
            | 406
            | 407
            | 408
            | 409
            | 410
            | 444
            | 445
            | 446
            | 767
            | 768
            | 769
    )
}
pub const fn wide_mnemonic(op: u16, wide: bool) -> &'static str {
    match (op, wide) {
        (431, false) => "v_rcp_f64_e32",
        (431, true) => "v_rcp_f64_e64",
        (433, false) => "v_rsq_f64_e32",
        (433, true) => "v_rsq_f64_e64",
        (436, false) => "v_sqrt_f64_e32",
        (436, true) => "v_sqrt_f64_e64",
        (365, true) => "v_div_scale_f32",
        (366, true) => "v_div_scale_f64",
        (367, true) => "v_div_fmas_f32",
        (368, true) => "v_div_fmas_f64",
        (352, true) => "v_div_fixup_f64",
        (332, true) => "v_fma_f64",
        (356, true) => "v_add_f64",
        (357, true) => "v_mul_f64",
        (358, true) => "v_min_f64",
        (359, true) => "v_max_f64",
        (360, true) => "v_ldexp_f64",
        (372, true) => "v_trig_preop_f64",
        (387, false) => "v_cvt_i32_f64_e32",
        (387, true) => "v_cvt_i32_f64_e64",
        (388, false) => "v_cvt_f64_i32_e32",
        (388, true) => "v_cvt_f64_i32_e64",
        (399, false) => "v_cvt_f32_f64_e32",
        (399, true) => "v_cvt_f32_f64_e64",
        (400, false) => "v_cvt_f64_f32_e32",
        (400, true) => "v_cvt_f64_f32_e64",
        (405, false) => "v_cvt_u32_f64_e32",
        (405, true) => "v_cvt_u32_f64_e64",
        (406, false) => "v_cvt_f64_u32_e32",
        (406, true) => "v_cvt_f64_u32_e64",
        (407, false) => "v_trunc_f64_e32",
        (407, true) => "v_trunc_f64_e64",
        (408, false) => "v_ceil_f64_e32",
        (408, true) => "v_ceil_f64_e64",
        (409, false) => "v_rndne_f64_e32",
        (409, true) => "v_rndne_f64_e64",
        (410, false) => "v_floor_f64_e32",
        (410, true) => "v_floor_f64_e64",
        (444, false) => "v_frexp_exp_i32_f64_e32",
        (444, true) => "v_frexp_exp_i32_f64_e64",
        (445, false) => "v_frexp_mant_f64_e32",
        (445, true) => "v_frexp_mant_f64_e64",
        (446, false) => "v_fract_f64_e32",
        (446, true) => "v_fract_f64_e64",
        (767, false) => "v_lshlrev_b64",
        (767, true) => "v_lshlrev_b64",
        (768, false) => "v_lshrrev_b64",
        (768, true) => "v_lshrrev_b64",
        (769, false) => "v_ashrrev_i64",
        (769, true) => "v_ashrrev_i64",
        _ => "unsupported vector pair",
    }
}
