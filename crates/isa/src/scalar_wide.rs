// SPDX-License-Identifier: GPL-3.0-or-later
/// Bounded normal-SGPR register-pair operations; no special registers or literals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalarWideOp(u16);
impl ScalarWideOp {
    pub fn from_code(code: u16) -> Option<Self> {
        match code {
            4 | 6 | 8 | 12 | 14 | 16 | 18 | 20 | 22 | 24 | 28 | 30 | 59 | 267 | 271 | 273 | 275
            | 277 | 279 | 281 | 283 | 285 | 287 | 289 | 291 | 293 | 297 | 298 | 526 | 527 | 530
            | 531 => Some(Self(code)),
            _ => None,
        }
    }
    pub const fn code(self) -> u16 {
        self.0
    }
    pub const fn mnemonic(self) -> &'static str {
        match self.0 {
            4 => "s_mov_b64",
            6 => "s_cmov_b64",
            8 => "s_not_b64",
            12 => "s_brev_b64",
            14 => "s_bcnt0_i32_b64",
            16 => "s_bcnt1_i32_b64",
            18 => "s_ff0_i32_b64",
            20 => "s_ff1_i32_b64",
            22 => "s_flbit_i32_b64",
            24 => "s_flbit_i32_i64",
            28 => "s_bitset0_b64",
            30 => "s_bitset1_b64",
            59 => "s_bitreplicate_b64_b32",
            267 => "s_cselect_b64",
            271 => "s_and_b64",
            273 => "s_or_b64",
            275 => "s_xor_b64",
            277 => "s_andn2_b64",
            279 => "s_orn2_b64",
            281 => "s_nand_b64",
            283 => "s_nor_b64",
            285 => "s_xnor_b64",
            287 => "s_lshl_b64",
            289 => "s_lshr_b64",
            291 => "s_ashr_i64",
            293 => "s_bfm_b64",
            297 => "s_bfe_u64",
            298 => "s_bfe_i64",
            526 => "s_bitcmp0_b64",
            527 => "s_bitcmp1_b64",
            530 => "s_cmp_eq_u64",
            531 => "s_cmp_lg_u64",
            _ => unreachable!(),
        }
    }
    pub const fn destination_pair(self) -> bool {
        !matches!(self.0, 14 | 16 | 18 | 20 | 22 | 24 | 526 | 527 | 530 | 531)
    }
    pub const fn first_pair(self) -> bool {
        !matches!(self.0, 28 | 30 | 59 | 293)
    }
    pub const fn second_pair(self) -> bool {
        matches!(
            self.0,
            267 | 271 | 273 | 275 | 277 | 279 | 281 | 283 | 285 | 530 | 531
        )
    }
    pub const fn binary(self) -> bool {
        self.0 >= 256
    }
    pub const fn reads_scc(self) -> bool {
        matches!(self.0, 6 | 267)
    }
    pub const fn compares(self) -> bool {
        self.0 >= 512
    }
    pub const fn reads_destination(self) -> bool {
        matches!(self.0, 28 | 30)
    }
    /// Evaluate captured source pairs. None preserves the incoming condition flag.
    pub fn evaluate(self, a: u64, b: u64, old: u64, scc: bool) -> (u64, Option<bool>) {
        let found = |n: u32| {
            if n == 64 {
                u64::from(u32::MAX)
            } else {
                u64::from(n)
            }
        };
        let v = match self.0 {
            4 | 6 => a,
            8 => !a,
            12 => a.reverse_bits(),
            14 => u64::from(a.count_zeros()),
            16 => u64::from(a.count_ones()),
            18 => found(a.trailing_ones()),
            20 => found(a.trailing_zeros()),
            22 => found(a.leading_zeros()),
            24 => found(if a >> 63 == 0 {
                a.leading_zeros()
            } else {
                a.leading_ones()
            }),
            28 => old & !(1u64 << (a & 63)),
            30 => old | (1u64 << (a & 63)),
            59 => {
                let mut v = 0;
                for bit in 0..32 {
                    v |= (((a >> bit) & 1) * 3) << (2 * bit);
                }
                v
            }
            267 => {
                if scc {
                    a
                } else {
                    b
                }
            }
            271 => a & b,
            273 => a | b,
            275 => a ^ b,
            277 => a & !b,
            279 => a | !b,
            281 => !(a & b),
            283 => !(a | b),
            285 => !(a ^ b),
            287 => a << (b & 63),
            289 => a >> (b & 63),
            291 => ((a as i64) >> (b & 63)) as u64,
            293 => ((1u64 << (a & 63)) - 1) << (b & 63),
            297 | 298 => {
                let shift = (b & 63) as u32;
                let width = ((b >> 16) & 127) as u32;
                if width == 0 {
                    0
                } else if width >= 64 - shift {
                    if self.0 == 298 {
                        ((a as i64) >> shift) as u64
                    } else {
                        a >> shift
                    }
                } else {
                    let bits = (a >> shift) & ((1u64 << width) - 1);
                    if self.0 == 298 {
                        ((bits << (64 - width)) as i64 >> (64 - width)) as u64
                    } else {
                        bits
                    }
                }
            }
            526 | 527 | 530 | 531 => 0,
            _ => unreachable!(),
        };
        let flag = match self.0 {
            8 | 14 | 16 | 271 | 273 | 275 | 277 | 279 | 281 | 283 | 285 | 287 | 289 | 291 | 297
            | 298 => Some(v != 0),
            526 => Some((a >> (b & 63)) & 1 == 0),
            527 => Some((a >> (b & 63)) & 1 != 0),
            530 => Some(a == b),
            531 => Some(a != b),
            _ => None,
        };
        (v, flag)
    }
}
