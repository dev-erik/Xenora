// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure RDNA2 SOP1 mask operations (AMD ISA guide, sections 3.1 and 12.3).
//! Operand admission, SGPR writes, wave mode and native lowering belong to callers.

/// A validated WQM, QUADMASK, SAVEEXEC or WREXEC SOP1 opcode; the field is private deliberately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalarMaskOp(u8);

impl ScalarMaskOp {
    pub const fn from_opcode(opcode: u8) -> Option<Self> {
        match opcode {
            9 | 10 | 36..=45 | 55..=58 | 60..=71 => Some(Self(opcode)),
            _ => None,
        }
    }

    pub const fn opcode(self) -> u8 {
        self.0
    }

    /// Operand width, independent of the caller's wave mode.
    pub const fn is_64(self) -> bool {
        matches!(self.0, 10 | 36..=43 | 45 | 55..=58)
    }

    pub const fn mnemonic(self) -> &'static str {
        match self.0 {
            9 => "s_wqm_b32",
            10 => "s_wqm_b64",
            36 => "s_and_saveexec_b64",
            37 => "s_or_saveexec_b64",
            38 => "s_xor_saveexec_b64",
            39 => "s_andn2_saveexec_b64",
            40 => "s_orn2_saveexec_b64",
            41 => "s_nand_saveexec_b64",
            42 => "s_nor_saveexec_b64",
            43 => "s_xnor_saveexec_b64",
            44 => "s_quadmask_b32",
            45 => "s_quadmask_b64",
            57 => "s_andn1_wrexec_b64",
            58 => "s_andn2_wrexec_b64",
            70 => "s_andn1_wrexec_b32",
            71 => "s_andn2_wrexec_b32",
            55 => "s_andn1_saveexec_b64",
            56 => "s_orn1_saveexec_b64",
            60 => "s_and_saveexec_b32",
            61 => "s_or_saveexec_b32",
            62 => "s_xor_saveexec_b32",
            63 => "s_andn2_saveexec_b32",
            64 => "s_orn2_saveexec_b32",
            65 => "s_nand_saveexec_b32",
            66 => "s_nor_saveexec_b32",
            67 => "s_xnor_saveexec_b32",
            68 => "s_andn1_saveexec_b32",
            69 => "s_orn1_saveexec_b32",
            _ => unreachable!(),
        }
    }

    /// Return (destination, new EXEC, SCC) from pre-instruction source and EXEC.
    ///
    /// B32 ignores source[63:32], zero-extends the destination value, preserves
    /// EXEC[63:32], and tests only its 32-bit result for SCC. This does not clear
    /// a neighboring destination SGPR. SAVEEXEC saves old EXEC (low half for
    /// B32); WREXEC instead saves the new EXEC. QUADMASK compresses each
    /// nonzero source nibble to one bit; WQM expands source nibbles. Both leave
    /// EXEC unchanged. WQM writes
    /// to special destinations such as EXEC must be handled by the caller.
    /// N1 complements source; N2 complements EXEC. Wave-mode normalization and
    /// static normal-SGPR subset checks are caller responsibilities.
    pub fn evaluate(self, source: u64, exec: u64) -> (u64, u64, bool) {
        let mask = if self.is_64() {
            u64::MAX
        } else {
            u32::MAX as u64
        };
        let source = source & mask;
        if matches!(self.0, 9 | 10 | 44 | 45) {
            let mut destination = 0;
            for shift in (0..if self.is_64() { 64 } else { 32 }).step_by(4) {
                if (source >> shift) & 0xf != 0 {
                    destination |= if matches!(self.0, 44 | 45) {
                        1 << (shift / 4)
                    } else {
                        0xf_u64 << shift
                    };
                }
            }
            return (destination, exec, destination != 0);
        }
        let old = exec & mask;
        let result = match self.0 {
            36 | 60 => source & old,
            37 | 61 => source | old,
            38 | 62 => source ^ old,
            39 | 63 | 58 | 71 => source & !old,
            40 | 64 => source | !old,
            41 | 65 => !(source & old),
            42 | 66 => !(source | old),
            43 | 67 => !(source ^ old),
            55 | 68 | 57 | 70 => !source & old,
            56 | 69 => !source | old,
            _ => unreachable!(),
        } & mask;
        (
            if matches!(self.0, 57 | 58 | 70 | 71) {
                result
            } else {
                old
            },
            (exec & !mask) | result,
            result != 0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ScalarMaskOp;

    fn op(opcode: u8) -> ScalarMaskOp {
        ScalarMaskOp::from_opcode(opcode).unwrap()
    }

    #[test]
    fn validates_exactly_28_opcodes_and_metadata() {
        let expected = [
            (9, "s_wqm_b32", false),
            (10, "s_wqm_b64", true),
            (36, "s_and_saveexec_b64", true),
            (37, "s_or_saveexec_b64", true),
            (38, "s_xor_saveexec_b64", true),
            (39, "s_andn2_saveexec_b64", true),
            (40, "s_orn2_saveexec_b64", true),
            (41, "s_nand_saveexec_b64", true),
            (42, "s_nor_saveexec_b64", true),
            (43, "s_xnor_saveexec_b64", true),
            (44, "s_quadmask_b32", false),
            (45, "s_quadmask_b64", true),
            (57, "s_andn1_wrexec_b64", true),
            (58, "s_andn2_wrexec_b64", true),
            (70, "s_andn1_wrexec_b32", false),
            (71, "s_andn2_wrexec_b32", false),
            (55, "s_andn1_saveexec_b64", true),
            (56, "s_orn1_saveexec_b64", true),
            (60, "s_and_saveexec_b32", false),
            (61, "s_or_saveexec_b32", false),
            (62, "s_xor_saveexec_b32", false),
            (63, "s_andn2_saveexec_b32", false),
            (64, "s_orn2_saveexec_b32", false),
            (65, "s_nand_saveexec_b32", false),
            (66, "s_nor_saveexec_b32", false),
            (67, "s_xnor_saveexec_b32", false),
            (68, "s_andn1_saveexec_b32", false),
            (69, "s_orn1_saveexec_b32", false),
        ];
        for opcode in 0..=u8::MAX {
            match expected.iter().find(|row| row.0 == opcode) {
                Some(&(_, name, wide)) => {
                    let operation = op(opcode);
                    assert_eq!(operation.opcode(), opcode);
                    assert_eq!(operation.mnemonic(), name);
                    assert_eq!(operation.is_64(), wide);
                }
                None => assert_eq!(ScalarMaskOp::from_opcode(opcode), None),
            }
        }
    }

    #[test]
    fn quadmask_packs_each_nibble_and_clears_upper_destination_bits() {
        for bit in 0..64 {
            assert_eq!(
                op(45).evaluate(1u64 << bit, 0x1234),
                (1u64 << (bit / 4), 0x1234, true)
            );
            let narrow = if bit < 32 { 1u64 << (bit / 4) } else { 0 };
            assert_eq!(
                op(44).evaluate(1u64 << bit, 0x1234),
                (narrow, 0x1234, narrow != 0)
            );
        }
        assert_eq!(op(45).evaluate(u64::MAX, 0), (0xffff, 0, true));
        assert_eq!(op(44).evaluate(u64::MAX, 0), (0xff, 0, true));
        assert_eq!(op(45).evaluate(0, u64::MAX), (0, u64::MAX, false));
    }

    #[test]
    fn wrexec_saves_new_mask_and_b32_preserves_exec_high() {
        for (wide, narrow, expected) in [
            (57, 70, 0x44444444_44444444u64),
            (58, 71, 0x22222222_22222222),
        ] {
            assert_eq!(
                op(wide).evaluate(0xaaaaaaaa_aaaaaaaa, 0xcccccccc_cccccccc),
                (expected, expected, true)
            );
            assert_eq!(
                op(narrow).evaluate(0xaaaaaaaa_aaaaaaaa, 0xdeadbeef_cccccccc),
                (
                    expected & 0xffffffff,
                    0xdeadbeef00000000 | (expected & 0xffffffff),
                    true
                )
            );
            assert_eq!(op(wide).evaluate(u64::MAX, u64::MAX), (0, 0, false));
        }
    }

    #[test]
    fn all_saveexec_relations_save_old_exec_and_use_correct_operand_order() {
        // Each nibble compares source=1010 against EXEC=1100, covering all
        // four input bit pairs. Expected values are literal truth-table results.
        for (wide, narrow, result64, result32) in [
            (36, 60, 0x8888_8888_8888_8888, 0x8888_8888),
            (37, 61, 0xeeee_eeee_eeee_eeee, 0xeeee_eeee),
            (38, 62, 0x6666_6666_6666_6666, 0x6666_6666),
            (39, 63, 0x2222_2222_2222_2222, 0x2222_2222),
            (40, 64, 0xbbbb_bbbb_bbbb_bbbb, 0xbbbb_bbbb),
            (41, 65, 0x7777_7777_7777_7777, 0x7777_7777),
            (42, 66, 0x1111_1111_1111_1111, 0x1111_1111),
            (43, 67, 0x9999_9999_9999_9999, 0x9999_9999),
            (55, 68, 0x4444_4444_4444_4444, 0x4444_4444),
            (56, 69, 0xdddd_dddd_dddd_dddd, 0xdddd_dddd),
        ] {
            assert_eq!(
                op(wide).evaluate(0xaaaa_aaaa_aaaa_aaaa, 0xcccc_cccc_cccc_cccc),
                (0xcccc_cccc_cccc_cccc, result64, true),
                "opcode {wide}",
            );
            assert_eq!(
                op(narrow).evaluate(0x1234_5678_aaaa_aaaa, 0xdead_beef_cccc_cccc),
                (0xcccc_cccc, 0xdead_beef_0000_0000 | result32, true),
                "opcode {narrow}",
            );
        }
    }

    #[test]
    fn every_saveexec_can_clear_scc_even_with_preserved_exec_hi() {
        for (wide, narrow, source, exec) in [
            (36, 60, 0, u64::MAX),
            (37, 61, 0, 0),
            (38, 62, u64::MAX, u64::MAX),
            (39, 63, u64::MAX, u64::MAX),
            (40, 64, 0, u64::MAX),
            (41, 65, u64::MAX, u64::MAX),
            (42, 66, u64::MAX, 0),
            (43, 67, u64::MAX, 0),
            (55, 68, u64::MAX, u64::MAX),
            (56, 69, u64::MAX, 0),
        ] {
            assert_eq!(op(wide).evaluate(source, exec), (exec, 0, false));
            let low = exec & 0xffff_ffff;
            assert_eq!(
                op(narrow).evaluate(source, 0xdead_beef_0000_0000 | low),
                (low, 0xdead_beef_0000_0000, false),
            );
        }
    }

    #[test]
    fn b64_scc_includes_high_half_and_empty_exec_does_not_gate_salu() {
        assert_eq!(op(36).evaluate(1 << 63, 1 << 63), (1 << 63, 1 << 63, true));
        assert_eq!(op(37).evaluate(1 << 63, 0), (0, 1 << 63, true));
        assert_eq!(op(61).evaluate(1 << 63, 0), (0, 0, false));
        assert_eq!(op(65).evaluate(0, 0), (0, 0xffff_ffff, true));
    }

    #[test]
    fn wqm_expands_quads_without_changing_exec() {
        for (opcode, source, expected) in [
            (9, 0, 0),
            (10, 0, 0),
            (9, 0xffff_ffff_0000_0000, 0),
            (9, 0x8000_0018, 0xf000_00ff),
            (10, 0x8000_0001_8000_0018, 0xf000_000f_f000_00ff),
            (9, u64::MAX, 0xffff_ffff),
            (10, u64::MAX, u64::MAX),
        ] {
            for exec in [0, 0x1234_5678_9abc_def0, u64::MAX] {
                assert_eq!(
                    op(opcode).evaluate(source, exec),
                    (expected, exec, expected != 0)
                );
            }
        }
    }

    #[test]
    fn wqm_each_single_bit_stays_in_its_quad() {
        let quads = [
            0x0000_0000_0000_000f,
            0x0000_0000_0000_00f0,
            0x0000_0000_0000_0f00,
            0x0000_0000_0000_f000,
            0x0000_0000_000f_0000,
            0x0000_0000_00f0_0000,
            0x0000_0000_0f00_0000,
            0x0000_0000_f000_0000,
            0x0000_000f_0000_0000,
            0x0000_00f0_0000_0000,
            0x0000_0f00_0000_0000,
            0x0000_f000_0000_0000,
            0x000f_0000_0000_0000,
            0x00f0_0000_0000_0000,
            0x0f00_0000_0000_0000,
            0xf000_0000_0000_0000,
        ];
        for (quad, expected) in quads.into_iter().enumerate() {
            for offset in 0..4 {
                let source = 1 << (quad * 4 + offset);
                assert_eq!(op(10).evaluate(source, 0), (expected, 0, true));
                let narrow = if quad < 8 { expected } else { 0 };
                assert_eq!(op(9).evaluate(source, 0), (narrow, 0, quad < 8));
            }
        }
    }
}
