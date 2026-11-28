// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded comparison identities from the pinned gfx1030 metadata.

use crate::VectorCompareOp;

/// Integer 16/32-bit or floating 16/32-bit comparison writing a VCC mask.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TypedVectorCompareOp(u8);

impl TypedVectorCompareOp {
    /// Recognized comparison opcode; operand admission remains decoder-specific.
    pub fn from_opcode(opcode: u8) -> Option<Self> {
        matches!(opcode, 0..=15 | 128..=135 | 137..=142 | 169..=174 | 192..=207 | 232..=239)
            .then_some(Self(opcode))
    }

    /// The pinned VOPC/VOP3 opcode.
    pub fn opcode(self) -> u8 {
        self.0
    }

    /// Assembly spelling for the selected encoding.
    pub fn mnemonic(self, wide: bool) -> &'static str {
        match (self.0, wide) {
            (0, false) => "v_cmp_f_f32_e32",
            (0, true) => "v_cmp_f_f32_e64",
            (7, false) => "v_cmp_o_f32_e32",
            (7, true) => "v_cmp_o_f32_e64",
            (8, false) => "v_cmp_u_f32_e32",
            (8, true) => "v_cmp_u_f32_e64",
            (9, false) => "v_cmp_nge_f32_e32",
            (9, true) => "v_cmp_nge_f32_e64",
            (10, false) => "v_cmp_nlg_f32_e32",
            (10, true) => "v_cmp_nlg_f32_e64",
            (11, false) => "v_cmp_ngt_f32_e32",
            (11, true) => "v_cmp_ngt_f32_e64",
            (12, false) => "v_cmp_nle_f32_e32",
            (12, true) => "v_cmp_nle_f32_e64",
            (13, false) => "v_cmp_neq_f32_e32",
            (13, true) => "v_cmp_neq_f32_e64",
            (14, false) => "v_cmp_nlt_f32_e32",
            (14, true) => "v_cmp_nlt_f32_e64",
            (15, false) => "v_cmp_tru_f32_e32",
            (15, true) => "v_cmp_tru_f32_e64",
            (200, false) => "v_cmp_f_f16_e32",
            (200, true) => "v_cmp_f_f16_e64",
            (201, false) => "v_cmp_lt_f16_e32",
            (201, true) => "v_cmp_lt_f16_e64",
            (202, false) => "v_cmp_eq_f16_e32",
            (202, true) => "v_cmp_eq_f16_e64",
            (203, false) => "v_cmp_le_f16_e32",
            (203, true) => "v_cmp_le_f16_e64",
            (204, false) => "v_cmp_gt_f16_e32",
            (204, true) => "v_cmp_gt_f16_e64",
            (205, false) => "v_cmp_lg_f16_e32",
            (205, true) => "v_cmp_lg_f16_e64",
            (206, false) => "v_cmp_ge_f16_e32",
            (206, true) => "v_cmp_ge_f16_e64",
            (207, false) => "v_cmp_o_f16_e32",
            (207, true) => "v_cmp_o_f16_e64",
            (232, false) => "v_cmp_u_f16_e32",
            (232, true) => "v_cmp_u_f16_e64",
            (233, false) => "v_cmp_nge_f16_e32",
            (233, true) => "v_cmp_nge_f16_e64",
            (234, false) => "v_cmp_nlg_f16_e32",
            (234, true) => "v_cmp_nlg_f16_e64",
            (235, false) => "v_cmp_ngt_f16_e32",
            (235, true) => "v_cmp_ngt_f16_e64",
            (236, false) => "v_cmp_nle_f16_e32",
            (236, true) => "v_cmp_nle_f16_e64",
            (237, false) => "v_cmp_neq_f16_e32",
            (237, true) => "v_cmp_neq_f16_e64",
            (238, false) => "v_cmp_nlt_f16_e32",
            (238, true) => "v_cmp_nlt_f16_e64",
            (239, false) => "v_cmp_tru_f16_e32",
            (239, true) => "v_cmp_tru_f16_e64",

            (1, false) => "v_cmp_lt_f32_e32",
            (1, true) => "v_cmp_lt_f32_e64",
            (2, false) => "v_cmp_eq_f32_e32",
            (2, true) => "v_cmp_eq_f32_e64",
            (3, false) => "v_cmp_le_f32_e32",
            (3, true) => "v_cmp_le_f32_e64",
            (4, false) => "v_cmp_gt_f32_e32",
            (4, true) => "v_cmp_gt_f32_e64",
            (5, false) => "v_cmp_lg_f32_e32",
            (5, true) => "v_cmp_lg_f32_e64",
            (6, false) => "v_cmp_ge_f32_e32",
            (6, true) => "v_cmp_ge_f32_e64",
            (128, false) => "v_cmp_f_i32_e32",
            (128, true) => "v_cmp_f_i32_e64",
            (129, false) => "v_cmp_lt_i32_e32",
            (129, true) => "v_cmp_lt_i32_e64",
            (130, false) => "v_cmp_eq_i32_e32",
            (130, true) => "v_cmp_eq_i32_e64",
            (131, false) => "v_cmp_le_i32_e32",
            (131, true) => "v_cmp_le_i32_e64",
            (132, false) => "v_cmp_gt_i32_e32",
            (132, true) => "v_cmp_gt_i32_e64",
            (133, false) => "v_cmp_ne_i32_e32",
            (133, true) => "v_cmp_ne_i32_e64",
            (134, false) => "v_cmp_ge_i32_e32",
            (134, true) => "v_cmp_ge_i32_e64",
            (135, false) => "v_cmp_t_i32_e32",
            (135, true) => "v_cmp_t_i32_e64",
            (137, false) => "v_cmp_lt_i16_e32",
            (137, true) => "v_cmp_lt_i16_e64",
            (138, false) => "v_cmp_eq_i16_e32",
            (138, true) => "v_cmp_eq_i16_e64",
            (139, false) => "v_cmp_le_i16_e32",
            (139, true) => "v_cmp_le_i16_e64",
            (140, false) => "v_cmp_gt_i16_e32",
            (140, true) => "v_cmp_gt_i16_e64",
            (141, false) => "v_cmp_ne_i16_e32",
            (141, true) => "v_cmp_ne_i16_e64",
            (142, false) => "v_cmp_ge_i16_e32",
            (142, true) => "v_cmp_ge_i16_e64",
            (169, false) => "v_cmp_lt_u16_e32",
            (169, true) => "v_cmp_lt_u16_e64",
            (170, false) => "v_cmp_eq_u16_e32",
            (170, true) => "v_cmp_eq_u16_e64",
            (171, false) => "v_cmp_le_u16_e32",
            (171, true) => "v_cmp_le_u16_e64",
            (172, false) => "v_cmp_gt_u16_e32",
            (172, true) => "v_cmp_gt_u16_e64",
            (173, false) => "v_cmp_ne_u16_e32",
            (173, true) => "v_cmp_ne_u16_e64",
            (174, false) => "v_cmp_ge_u16_e32",
            (174, true) => "v_cmp_ge_u16_e64",
            (192, false) => "v_cmp_f_u32_e32",
            (192, true) => "v_cmp_f_u32_e64",
            (193, false) => "v_cmp_lt_u32_e32",
            (193, true) => "v_cmp_lt_u32_e64",
            (194, false) => "v_cmp_eq_u32_e32",
            (194, true) => "v_cmp_eq_u32_e64",
            (195, false) => "v_cmp_le_u32_e32",
            (195, true) => "v_cmp_le_u32_e64",
            (196, false) => "v_cmp_gt_u32_e32",
            (196, true) => "v_cmp_gt_u32_e64",
            (197, false) => "v_cmp_ne_u32_e32",
            (197, true) => "v_cmp_ne_u32_e64",
            (198, false) => "v_cmp_ge_u32_e32",
            (198, true) => "v_cmp_ge_u32_e64",
            (199, false) => "v_cmp_t_u32_e32",
            (199, true) => "v_cmp_t_u32_e64",
            _ => unreachable!("validated comparison opcode"),
        }
    }
}

impl From<VectorCompareOp> for TypedVectorCompareOp {
    fn from(op: VectorCompareOp) -> Self {
        Self((if op.signed { 128 } else { 192 }) + op.relation as u8 + 1)
    }
}
