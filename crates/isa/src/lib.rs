//! Typed operands and instruction forms for the bounded gfx1030 compute and graphics subsets.

mod scalar_wide;
mod vector_compare;
pub use vector_compare::TypedVectorCompareOp;
mod vector_wide;
pub use scalar_wide::ScalarWideOp;
pub use vector_wide::{wide_input_pair, wide_mnemonic, wide_opcode, wide_output_pair};

use std::fmt;

mod image_sample;
pub use image_sample::ImageSampleMemoryOp;
mod memory_control;
pub use memory_control::MemoryControlOp;
mod memory;
pub mod meta;
pub mod primitive;
pub use memory::{
    AtomicMemoryOp, BufferMemoryOp, ImageMemoryOp, LocalMemoryOp, MemoryOp, MemorySpace,
    ScalarMemoryOp, TypedBufferMemoryOp,
};
mod scalar_mask;
pub use scalar_mask::ScalarMaskOp;
mod rdna2;
pub mod semantics;
#[rustfmt::skip]
mod rdna2_meta;
#[rustfmt::skip]
mod semantics_gen;
pub use rdna2::{
    BUFFER_LOAD_DWORD, BUFFER_LOAD_SBYTE, BUFFER_LOAD_SSHORT, BUFFER_LOAD_UBYTE,
    BUFFER_LOAD_USHORT, BUFFER_STORE_DWORD, EXP, IMAGE_SAMPLE_LZ, IMAGE_STORE, S_BRANCH,
    S_CBRANCH_EXECNZ, S_CBRANCH_EXECZ, S_CBRANCH_SCC0, S_CBRANCH_SCC1, S_CBRANCH_VCCNZ,
    S_CBRANCH_VCCZ, S_ENDPGM, S_MOV_B32, S_WAITCNT, S_WAITCNT_VMCNT, S_WAITCNT_VSCNT, V_ADD_F32,
    V_ADD_NC_U32, V_AND_B32, V_ASHRREV_I32, V_CMP_EQ_I32, V_CMP_EQ_U32, V_CMP_GE_I32, V_CMP_GE_U32,
    V_CMP_GT_I32, V_CMP_GT_U32, V_CMP_LE_I32, V_CMP_LE_U32, V_CMP_LT_I32, V_CMP_LT_U32,
    V_CMP_NE_I32, V_CMP_NE_U32, V_INTERP_P1_F32, V_INTERP_P2_F32, V_LSHLREV_B32, V_LSHRREV_B32,
    V_MOV_B32, V_MUL_F32, V_OR_B32, V_XOR_B32,
};
pub use semantics_gen::{ScalarAluOp, ScalarCompareOp, ScalarUnaryOp, VectorAluOp, VectorUnaryOp};

/// SGPR index of `vcc_lo`, the Wave32 vector condition code.
pub const VCC_LO: u8 = 106;

/// Selects the instruction encoding independently of the container and execution ABI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Architecture {
    /// LLVM's gfx1030 target for AMD RDNA 2.
    Gfx1030,
}

/// A generated first-word opcode pattern and its base length, before literal extensions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Opcode {
    mask: u32,
    bits: u32,
    bytes: u8,
}

impl Opcode {
    /// Checks the format and opcode bits. The decoder must still validate operands.
    pub fn matches(self, word: u32) -> bool {
        word & self.mask == self.bits
    }

    /// Returns the base instruction size in bytes.
    pub fn byte_len(self) -> u8 {
        self.bytes
    }
}

/// A 32-bit source for an unmodified vector move.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VectorSource {
    /// VGPR index.
    Register(u8),
    /// Normal SGPR index (s0-s105) or VCC/EXEC half (106/107/126/127).
    Scalar(u8),
    /// Inline integer or literal word, represented by its bits.
    Immediate(u32),
}

impl fmt::Display for VectorSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Register(register) => write!(formatter, "v{register}"),
            Self::Scalar(VCC_LO) => formatter.write_str("vcc_lo"),
            Self::Scalar(107) => formatter.write_str("vcc_hi"),
            Self::Scalar(126) => formatter.write_str("exec_lo"),
            Self::Scalar(127) => formatter.write_str("exec_hi"),
            Self::Scalar(register) => write!(formatter, "s{register}"),
            Self::Immediate(value) => write!(formatter, "0x{value:x}"),
        }
    }
}

/// Unmodified packed integer arithmetic on two independent 16-bit halves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum PackedBinaryOp {
    /// `v_pk_mul_lo_u16`.
    MulU16 = 1,
    /// `v_pk_add_i16`.
    AddI16 = 2,
    /// `v_pk_sub_i16`.
    SubI16 = 3,
    /// `v_pk_lshlrev_b16`.
    LshlB16 = 4,
    /// `v_pk_lshrrev_b16`.
    LshrB16 = 5,
    /// `v_pk_ashrrev_i16`.
    AshrI16 = 6,
    /// `v_pk_max_i16`.
    MaxI16 = 7,
    /// `v_pk_min_i16`.
    MinI16 = 8,
    /// `v_pk_add_u16`.
    AddU16 = 10,
    /// `v_pk_sub_u16`.
    SubU16 = 11,
    /// `v_pk_max_u16`.
    MaxU16 = 12,
    /// `v_pk_min_u16`.
    MinU16 = 13,
}
impl PackedBinaryOp {
    /// Select a supported packed binary opcode.
    pub const fn from_opcode(op: u8) -> Option<Self> {
        Some(match op {
            1 => Self::MulU16,
            2 => Self::AddI16,
            3 => Self::SubI16,
            4 => Self::LshlB16,
            5 => Self::LshrB16,
            6 => Self::AshrI16,
            7 => Self::MaxI16,
            8 => Self::MinI16,
            10 => Self::AddU16,
            11 => Self::SubU16,
            12 => Self::MaxU16,
            13 => Self::MinU16,
            _ => return None,
        })
    }
    /// Assembly mnemonic.
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::MulU16 => "v_pk_mul_lo_u16",
            Self::AddI16 => "v_pk_add_i16",
            Self::SubI16 => "v_pk_sub_i16",
            Self::LshlB16 => "v_pk_lshlrev_b16",
            Self::LshrB16 => "v_pk_lshrrev_b16",
            Self::AshrI16 => "v_pk_ashrrev_i16",
            Self::MaxI16 => "v_pk_max_i16",
            Self::MinI16 => "v_pk_min_i16",
            Self::AddU16 => "v_pk_add_u16",
            Self::SubU16 => "v_pk_sub_u16",
            Self::MaxU16 => "v_pk_max_u16",
            Self::MinU16 => "v_pk_min_u16",
        }
    }
}

/// Value-only integer binary operation with two full VOP3 source operands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VectorBinaryOp {
    /// Packed, unmodified low/high halfword arithmetic.
    Packed(PackedBinaryOp),
    /// Existing registry arithmetic semantics.
    Alu(VectorAluOp),
    /// Unclamped signed subtraction; wrapping bits, no carry-in or carry-out.
    SubNcI32,
    /// Unclamped signed addition; wrapping bits without condition-code writes.
    AddNcI32,
    /// `v_and_b32`.
    AndB32,
    /// `v_or_b32`.
    OrB32,
    /// `v_xor_b32`.
    XorB32,
    /// `v_lshlrev_b32`.
    LshlrevB32,
    /// `v_lshrrev_b32`.
    LshrrevB32,
    /// `v_ashrrev_i32`.
    AshrrevI32,
}
impl VectorBinaryOp {
    /// Canonical e64 assembly mnemonic.
    pub const fn assembly_name(self) -> &'static str {
        match self {
            Self::Packed(op) => op.mnemonic(),
            Self::Alu(VectorAluOp::MulI32I24) => "v_mul_i32_i24_e64",
            Self::Alu(VectorAluOp::MulHiI32I24) => "v_mul_hi_i32_i24_e64",
            Self::Alu(VectorAluOp::MulU32U24) => "v_mul_u32_u24_e64",
            Self::Alu(VectorAluOp::MulHiU32U24) => "v_mul_hi_u32_u24_e64",
            Self::Alu(VectorAluOp::MinI32) => "v_min_i32_e64",
            Self::Alu(VectorAluOp::MaxI32) => "v_max_i32_e64",
            Self::Alu(VectorAluOp::MinU32) => "v_min_u32_e64",
            Self::Alu(VectorAluOp::MaxU32) => "v_max_u32_e64",
            Self::Alu(VectorAluOp::XnorB32) => "v_xnor_b32_e64",
            Self::Alu(VectorAluOp::AddNcU32) => "v_add_nc_u32_e64",
            Self::Alu(VectorAluOp::SubNcU32) => "v_sub_nc_u32_e64",
            Self::Alu(VectorAluOp::SubrevNcU32) => "v_subrev_nc_u32_e64",
            Self::AddNcI32 => "v_add_nc_i32",
            Self::SubNcI32 => "v_sub_nc_i32",
            Self::AndB32 => "v_and_b32_e64",
            Self::OrB32 => "v_or_b32_e64",
            Self::XorB32 => "v_xor_b32_e64",
            Self::LshlrevB32 => "v_lshlrev_b32_e64",
            Self::LshrrevB32 => "v_lshrrev_b32_e64",
            Self::AshrrevI32 => "v_ashrrev_i32_e64",
        }
    }
}

/// Integer saturation to the signed or unsigned 32-bit destination range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VectorClampOp {
    /// Saturating `v_mul_i32_i24`.
    MulI24,
    /// Saturating `v_mul_u32_u24`.
    MulU24,
    /// Saturating `v_add_nc_u32`.
    AddU32,
    /// Saturating `v_sub_nc_u32`.
    SubU32,
    /// Saturating signed `v_sub_nc_i32`.
    SubI32,
    /// Saturating signed `v_add_nc_i32`.
    AddI32,
    /// Saturating `v_subrev_nc_u32`.
    SubrevU32,
}
impl VectorClampOp {
    /// Canonical e64 mnemonic (the clamp suffix belongs to the instruction).
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::MulI24 => "v_mul_i32_i24_e64",
            Self::MulU24 => "v_mul_u32_u24_e64",
            Self::AddU32 => "v_add_nc_u32_e64",
            Self::SubU32 => "v_sub_nc_u32_e64",
            Self::AddI32 => "v_add_nc_i32",
            Self::SubI32 => "v_sub_nc_i32",
            Self::SubrevU32 => "v_subrev_nc_u32_e64",
        }
    }
}

/// Three-source 32-bit multiply-add or sum-of-absolute-differences operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VectorMadSadOp {
    /// `v_mad_i32_i24`.
    MadI32I24,
    /// `v_mad_u32_u24`.
    MadU32U24,
    /// `v_sad_u8`.
    SadU8,
    /// `v_sad_hi_u8`.
    SadHiU8,
    /// `v_sad_u16`.
    SadU16,
    /// `v_sad_u32`.
    SadU32,
}
impl VectorMadSadOp {
    /// Canonical mnemonic; the instruction carries the optional clamp suffix.
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::MadI32I24 => "v_mad_i32_i24",
            Self::MadU32U24 => "v_mad_u32_u24",
            Self::SadU8 => "v_sad_u8",
            Self::SadHiU8 => "v_sad_hi_u8",
            Self::SadU16 => "v_sad_u16",
            Self::SadU32 => "v_sad_u32",
        }
    }
}

/// Full-width, value-only 32-bit vector product.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VectorProductOp {
    /// `v_mul_lo_u32`.
    MulLoU32,
    /// `v_mul_hi_u32`.
    MulHiU32,
    /// `v_mul_hi_i32`.
    MulHiI32,
}

impl VectorProductOp {
    /// Returns the unmodified VOP3 mnemonic.
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::MulLoU32 => "v_mul_lo_u32",
            Self::MulHiU32 => "v_mul_hi_u32",
            Self::MulHiI32 => "v_mul_hi_i32",
        }
    }
}

/// Two-source vector bit operation, including Wave32 lane counts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VectorBitBinaryOp {
    /// `v_bfm_b32`.
    BfmB32,
    /// `v_bcnt_u32_b32`.
    BcntU32B32,
    /// Masked bit count below the guest lane in the low word.
    MbcntLoU32B32,
    /// High-word masked bit count (accumulator passthrough in Wave32).
    MbcntHiU32B32,
}
impl VectorBitBinaryOp {
    /// Returns the unmodified VOP3 mnemonic.
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::BfmB32 => "v_bfm_b32",
            Self::BcntU32B32 => "v_bcnt_u32_b32",
            Self::MbcntLoU32B32 => "v_mbcnt_lo_u32_b32",
            Self::MbcntHiU32B32 => "v_mbcnt_hi_u32_b32",
        }
    }
}

/// Fixed-mode floating-point operations with default VGPR operands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloatMathOp {
    CvtFlrI32F32,
    FractF32,
    ExpF32,
    LogF32,
    RcpF32,
    RcpIflagF32,
    RsqF32,
    SqrtF32,
    RcpF16,
    SqrtF16,
    RsqF16,
    LogF16,
    ExpF16,
    FractF16,
    SubF32,
    SubrevF32,
    MulLegacyF32,
    AddF16,
    SubF16,
    SubrevF16,
    MulF16,
    LdexpF16,
    CubeidF32,
    CubescF32,
    CubetcF32,
    CubemaF32,
    Med3F32,
    Med3F16,
    LdexpF32,
    PackB32F16,
    SinF32,
    CosF32,
    SinF16,
    CosF16,

    SatPkU8I16,
    CvtNormI16F16,
    CvtNormU16F16,
    CvtPkNormI16F16,
    CvtPkNormU16F16,
    CvtPkNormI16F32,
    CvtPkNormU16F32,
    CvtPkRtzF16F32,
}
impl FloatMathOp {
    pub const fn opcode(self) -> u16 {
        match self {
            Self::CvtFlrI32F32 => 397,
            Self::FractF32 => 416,
            Self::ExpF32 => 421,
            Self::LogF32 => 423,
            Self::RcpF32 => 426,
            Self::RcpIflagF32 => 427,
            Self::RsqF32 => 430,
            Self::SqrtF32 => 435,
            Self::RcpF16 => 468,
            Self::SqrtF16 => 469,
            Self::RsqF16 => 470,
            Self::LogF16 => 471,
            Self::ExpF16 => 472,
            Self::FractF16 => 479,
            Self::SubF32 => 260,
            Self::SubrevF32 => 261,
            Self::MulLegacyF32 => 263,
            Self::AddF16 => 306,
            Self::SubF16 => 307,
            Self::SubrevF16 => 308,
            Self::MulF16 => 309,
            Self::LdexpF16 => 315,
            Self::CubeidF32 => 324,
            Self::CubescF32 => 325,
            Self::CubetcF32 => 326,
            Self::CubemaF32 => 327,
            Self::Med3F32 => 343,
            Self::Med3F16 => 855,
            Self::LdexpF32 => 866,
            Self::PackB32F16 => 785,
            Self::SinF32 => 437,
            Self::CosF32 => 438,
            Self::SinF16 => 480,
            Self::CosF16 => 481,

            Self::SatPkU8I16 => 482,
            Self::CvtNormI16F16 => 483,
            Self::CvtNormU16F16 => 484,
            Self::CvtPkNormI16F16 => 786,
            Self::CvtPkNormU16F16 => 787,
            Self::CvtPkNormI16F32 => 872,
            Self::CvtPkNormU16F32 => 873,
            Self::CvtPkRtzF16F32 => 303,
        }
    }
    pub const fn arity(self) -> usize {
        match self {
            Self::CvtFlrI32F32 => 1,
            Self::FractF32 => 1,
            Self::ExpF32 => 1,
            Self::LogF32 => 1,
            Self::RcpF32 => 1,
            Self::RcpIflagF32 => 1,
            Self::RsqF32 => 1,
            Self::SqrtF32 => 1,
            Self::RcpF16 => 1,
            Self::SqrtF16 => 1,
            Self::RsqF16 => 1,
            Self::LogF16 => 1,
            Self::ExpF16 => 1,
            Self::FractF16 => 1,
            Self::SubF32 => 2,
            Self::SubrevF32 => 2,
            Self::MulLegacyF32 => 2,
            Self::AddF16 => 2,
            Self::SubF16 => 2,
            Self::SubrevF16 => 2,
            Self::MulF16 => 2,
            Self::LdexpF16 => 2,
            Self::CubeidF32 => 3,
            Self::CubescF32 => 3,
            Self::CubetcF32 => 3,
            Self::CubemaF32 => 3,
            Self::Med3F32 => 3,
            Self::Med3F16 => 3,
            Self::LdexpF32 => 2,
            Self::PackB32F16 => 2,
            Self::SinF32 => 1,
            Self::CosF32 => 1,
            Self::SinF16 => 1,
            Self::CosF16 => 1,

            Self::SatPkU8I16 => 1,
            Self::CvtNormI16F16 => 1,
            Self::CvtNormU16F16 => 1,
            Self::CvtPkNormI16F16 => 2,
            Self::CvtPkNormU16F16 => 2,
            Self::CvtPkNormI16F32 => 2,
            Self::CvtPkNormU16F32 => 2,
            Self::CvtPkRtzF16F32 => 2,
        }
    }
    pub const fn retains_high_half(self) -> bool {
        match self {
            Self::CvtFlrI32F32 => false,
            Self::FractF32 => false,
            Self::ExpF32 => false,
            Self::LogF32 => false,
            Self::RcpF32 => false,
            Self::RcpIflagF32 => false,
            Self::RsqF32 => false,
            Self::SqrtF32 => false,
            Self::RcpF16 => true,
            Self::SqrtF16 => true,
            Self::RsqF16 => true,
            Self::LogF16 => true,
            Self::ExpF16 => true,
            Self::FractF16 => true,
            Self::SubF32 => false,
            Self::SubrevF32 => false,
            Self::MulLegacyF32 => false,
            Self::AddF16 => true,
            Self::SubF16 => true,
            Self::SubrevF16 => true,
            Self::MulF16 => true,
            Self::LdexpF16 => true,
            Self::CubeidF32 => false,
            Self::CubescF32 => false,
            Self::CubetcF32 => false,
            Self::CubemaF32 => false,
            Self::Med3F32 => false,
            Self::Med3F16 => true,
            Self::LdexpF32 => false,
            Self::PackB32F16 => false,
            Self::SinF32 => false,
            Self::CosF32 => false,
            Self::SinF16 => true,
            Self::CosF16 => true,

            Self::SatPkU8I16 => false,
            Self::CvtNormI16F16 => true,
            Self::CvtNormU16F16 => true,
            Self::CvtPkNormI16F16 => false,
            Self::CvtPkNormU16F16 => false,
            Self::CvtPkNormI16F32 => false,
            Self::CvtPkNormU16F32 => false,
            Self::CvtPkRtzF16F32 => false,
        }
    }
    pub fn from_opcode(op: u16) -> Option<Self> {
        match op {
            397 => Some(Self::CvtFlrI32F32),
            416 => Some(Self::FractF32),
            421 => Some(Self::ExpF32),
            423 => Some(Self::LogF32),
            426 => Some(Self::RcpF32),
            427 => Some(Self::RcpIflagF32),
            430 => Some(Self::RsqF32),
            435 => Some(Self::SqrtF32),
            468 => Some(Self::RcpF16),
            469 => Some(Self::SqrtF16),
            470 => Some(Self::RsqF16),
            471 => Some(Self::LogF16),
            472 => Some(Self::ExpF16),
            479 => Some(Self::FractF16),
            260 => Some(Self::SubF32),
            261 => Some(Self::SubrevF32),
            263 => Some(Self::MulLegacyF32),
            306 => Some(Self::AddF16),
            307 => Some(Self::SubF16),
            308 => Some(Self::SubrevF16),
            309 => Some(Self::MulF16),
            315 => Some(Self::LdexpF16),
            324 => Some(Self::CubeidF32),
            325 => Some(Self::CubescF32),
            326 => Some(Self::CubetcF32),
            327 => Some(Self::CubemaF32),
            343 => Some(Self::Med3F32),
            855 => Some(Self::Med3F16),
            866 => Some(Self::LdexpF32),
            785 => Some(Self::PackB32F16),
            437 => Some(Self::SinF32),
            438 => Some(Self::CosF32),
            480 => Some(Self::SinF16),
            481 => Some(Self::CosF16),

            482 => Some(Self::SatPkU8I16),
            483 => Some(Self::CvtNormI16F16),
            484 => Some(Self::CvtNormU16F16),
            786 => Some(Self::CvtPkNormI16F16),
            787 => Some(Self::CvtPkNormU16F16),
            872 => Some(Self::CvtPkNormI16F32),
            873 => Some(Self::CvtPkNormU16F32),
            303 => Some(Self::CvtPkRtzF16F32),

            _ => None,
        }
    }
    pub const fn mnemonic(self, wide: bool) -> &'static str {
        match (self, wide) {
            (Self::CvtFlrI32F32, false) => "v_cvt_flr_i32_f32_e32",
            (Self::CvtFlrI32F32, true) => "v_cvt_flr_i32_f32_e64",
            (Self::FractF32, false) => "v_fract_f32_e32",
            (Self::FractF32, true) => "v_fract_f32_e64",
            (Self::ExpF32, false) => "v_exp_f32_e32",
            (Self::ExpF32, true) => "v_exp_f32_e64",
            (Self::LogF32, false) => "v_log_f32_e32",
            (Self::LogF32, true) => "v_log_f32_e64",
            (Self::RcpF32, false) => "v_rcp_f32_e32",
            (Self::RcpIflagF32, false) => "v_rcp_iflag_f32_e32",
            (Self::RcpF32, true) => "v_rcp_f32_e64",
            (Self::RcpIflagF32, true) => "v_rcp_iflag_f32_e64",
            (Self::RsqF32, false) => "v_rsq_f32_e32",
            (Self::RsqF32, true) => "v_rsq_f32_e64",
            (Self::SqrtF32, false) => "v_sqrt_f32_e32",
            (Self::SqrtF32, true) => "v_sqrt_f32_e64",
            (Self::RcpF16, false) => "v_rcp_f16_e32",
            (Self::RcpF16, true) => "v_rcp_f16_e64",
            (Self::SqrtF16, false) => "v_sqrt_f16_e32",
            (Self::SqrtF16, true) => "v_sqrt_f16_e64",
            (Self::RsqF16, false) => "v_rsq_f16_e32",
            (Self::RsqF16, true) => "v_rsq_f16_e64",
            (Self::LogF16, false) => "v_log_f16_e32",
            (Self::LogF16, true) => "v_log_f16_e64",
            (Self::ExpF16, false) => "v_exp_f16_e32",
            (Self::ExpF16, true) => "v_exp_f16_e64",
            (Self::FractF16, false) => "v_fract_f16_e32",
            (Self::FractF16, true) => "v_fract_f16_e64",
            (Self::SubF32, false) => "v_sub_f32_e32",
            (Self::SubF32, true) => "v_sub_f32_e64",
            (Self::SubrevF32, false) => "v_subrev_f32_e32",
            (Self::SubrevF32, true) => "v_subrev_f32_e64",
            (Self::MulLegacyF32, false) => "v_mul_legacy_f32_e32",
            (Self::MulLegacyF32, true) => "v_mul_legacy_f32_e64",
            (Self::AddF16, false) => "v_add_f16_e32",
            (Self::AddF16, true) => "v_add_f16_e64",
            (Self::SubF16, false) => "v_sub_f16_e32",
            (Self::SubF16, true) => "v_sub_f16_e64",
            (Self::SubrevF16, false) => "v_subrev_f16_e32",
            (Self::SubrevF16, true) => "v_subrev_f16_e64",
            (Self::MulF16, false) => "v_mul_f16_e32",
            (Self::MulF16, true) => "v_mul_f16_e64",
            (Self::LdexpF16, false) => "v_ldexp_f16_e32",
            (Self::LdexpF16, true) => "v_ldexp_f16_e64",
            (Self::CubeidF32, false) => "v_cubeid_f32",
            (Self::CubeidF32, true) => "v_cubeid_f32",
            (Self::CubescF32, false) => "v_cubesc_f32",
            (Self::CubescF32, true) => "v_cubesc_f32",
            (Self::CubetcF32, false) => "v_cubetc_f32",
            (Self::CubetcF32, true) => "v_cubetc_f32",
            (Self::CubemaF32, false) => "v_cubema_f32",
            (Self::CubemaF32, true) => "v_cubema_f32",
            (Self::Med3F32, false) => "v_med3_f32",
            (Self::Med3F32, true) => "v_med3_f32",
            (Self::Med3F16, false) => "v_med3_f16",
            (Self::Med3F16, true) => "v_med3_f16",
            (Self::LdexpF32, false) => "v_ldexp_f32",
            (Self::LdexpF32, true) => "v_ldexp_f32",
            (Self::PackB32F16, false) => "v_pack_b32_f16",
            (Self::PackB32F16, true) => "v_pack_b32_f16",
            (Self::SinF32, false) => "v_sin_f32_e32",
            (Self::SinF32, true) => "v_sin_f32_e64",
            (Self::CosF32, false) => "v_cos_f32_e32",
            (Self::CosF32, true) => "v_cos_f32_e64",
            (Self::SinF16, false) => "v_sin_f16_e32",
            (Self::SinF16, true) => "v_sin_f16_e64",
            (Self::CosF16, false) => "v_cos_f16_e32",
            (Self::CosF16, true) => "v_cos_f16_e64",

            (Self::SatPkU8I16, false) => "v_sat_pk_u8_i16_e32",
            (Self::SatPkU8I16, true) => "v_sat_pk_u8_i16_e64",
            (Self::CvtNormI16F16, false) => "v_cvt_norm_i16_f16_e32",
            (Self::CvtNormI16F16, true) => "v_cvt_norm_i16_f16_e64",
            (Self::CvtNormU16F16, false) => "v_cvt_norm_u16_f16_e32",
            (Self::CvtNormU16F16, true) => "v_cvt_norm_u16_f16_e64",
            (Self::CvtPkNormI16F16, false) => "v_cvt_pknorm_i16_f16",
            (Self::CvtPkNormI16F16, true) => "v_cvt_pknorm_i16_f16",
            (Self::CvtPkNormU16F16, false) => "v_cvt_pknorm_u16_f16",
            (Self::CvtPkNormU16F16, true) => "v_cvt_pknorm_u16_f16",
            (Self::CvtPkNormI16F32, false) => "v_cvt_pknorm_i16_f32",
            (Self::CvtPkNormI16F32, true) => "v_cvt_pknorm_i16_f32",
            (Self::CvtPkNormU16F32, false) => "v_cvt_pknorm_u16_f32",
            (Self::CvtPkNormU16F32, true) => "v_cvt_pknorm_u16_f32",
            (Self::CvtPkRtzF16F32, false) => "v_cvt_pkrtz_f16_f32_e32",
            (Self::CvtPkRtzF16F32, true) => "v_cvt_pkrtz_f16_f32_e64",
        }
    }
}

/// Value-only vector operation using up to three 32-bit source carriers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VectorTernaryOp {
    /// Internal single-word projection of a captured register-pair operation.
    WidePart {
        opcode: u16,
        high: bool,
    },
    /// Fixed-mode fused or packed operation; sources include captured accumulators.
    Fused {
        opcode: u16,
        wide: bool,
    },
    FloatMath {
        op: FloatMathOp,
        wide: bool,
    },
    /// Fixed IEEE-mode minimum/maximum; ternaries evaluate left to right.
    FloatMinMax {
        half: bool,
        maximum: bool,
        three: bool,
        wide: bool,
    },
    /// `v_cvt_rpi_i32_f32`; fixed numerical mode and default VGPR source.
    CvtRpiI32F32 {
        wide: bool,
    },
    /// `v_cvt_u16_f16`; fixed numerical mode and default VGPR source.
    CvtU16F16 {
        wide: bool,
    },
    /// `v_cvt_i16_f16`; fixed numerical mode and default VGPR source.
    CvtI16F16 {
        wide: bool,
    },
    /// `v_frexp_mant_f16`; fixed numerical mode and default VGPR source.
    FrexpMantF16 {
        wide: bool,
    },

    /// `v_cvt_f32_i32`; default VGPR operands and fixed numerical mode.
    CvtF32I32 {
        wide: bool,
    },
    /// `v_cvt_f32_u32`; default VGPR operands and fixed numerical mode.
    CvtF32U32 {
        wide: bool,
    },
    /// `v_cvt_u32_f32`; default VGPR operands and fixed numerical mode.
    CvtU32F32 {
        wide: bool,
    },
    /// `v_cvt_i32_f32`; default VGPR operands and fixed numerical mode.
    CvtI32F32 {
        wide: bool,
    },
    /// `v_cvt_f16_f32`; default VGPR operands and fixed numerical mode.
    CvtF16F32 {
        wide: bool,
    },
    /// `v_cvt_f32_f16`; default VGPR operands and fixed numerical mode.
    CvtF32F16 {
        wide: bool,
    },
    /// `v_frexp_exp_i32_f32`; default VGPR operands and fixed numerical mode.
    FrexpExpI32F32 {
        wide: bool,
    },
    /// `v_frexp_mant_f32`; default VGPR operands and fixed numerical mode.
    FrexpMantF32 {
        wide: bool,
    },
    /// `v_cvt_f16_u16`; default VGPR operands and fixed numerical mode.
    CvtF16U16 {
        wide: bool,
    },
    /// `v_cvt_f16_i16`; default VGPR operands and fixed numerical mode.
    CvtF16I16 {
        wide: bool,
    },

    /// `v_frexp_exp_i16_f16`; fixed numerical mode, retained destination high half.
    FrexpExpI16F16 {
        wide: bool,
    },
    /// `v_floor_f16`; fixed numerical mode, retained destination high half.
    FloorF16 {
        wide: bool,
    },
    /// `v_ceil_f16`; fixed numerical mode, retained destination high half.
    CeilF16 {
        wide: bool,
    },
    /// `v_trunc_f16`; fixed numerical mode, retained destination high half.
    TruncF16 {
        wide: bool,
    },
    /// `v_rndne_f16`; fixed numerical mode, retained destination high half.
    RoundEvenF16 {
        wide: bool,
    },

    /// `v_cvt_off_f32_i4` under the fixed IEEE-preserving numerical contract.
    OffsetF32I4 {
        wide: bool,
    },
    /// `v_trunc_f32` under the fixed IEEE-preserving numerical contract.
    TruncF32 {
        wide: bool,
    },
    /// `v_ceil_f32` under the fixed IEEE-preserving numerical contract.
    CeilF32 {
        wide: bool,
    },
    /// `v_rndne_f32` under the fixed IEEE-preserving numerical contract.
    RoundEvenF32 {
        wide: bool,
    },
    /// `v_floor_f32` under the fixed IEEE-preserving numerical contract.
    FloorF32 {
        wide: bool,
    },

    /// `v_mad_u16`; default VGPR operands.
    MadU16,
    /// `v_min3_i16`; default VGPR operands.
    Min3I16,
    /// `v_min3_u16`; default VGPR operands.
    Min3U16,
    /// `v_max3_i16`; default VGPR operands.
    Max3I16,
    /// `v_max3_u16`; default VGPR operands.
    Max3U16,
    /// `v_med3_i16`; default VGPR operands.
    Med3I16,
    /// `v_med3_u16`; default VGPR operands.
    Med3U16,
    /// `v_mad_i16`; default VGPR operands.
    MadI16,
    /// `v_cvt_pk_u16_u32`; default VGPR operands.
    PackU16,
    /// `v_cvt_pk_i16_i32`; default VGPR operands.
    PackI16,

    /// Exact unsigned-byte conversion; unused IR inputs are immediate zero.
    ByteToFloat {
        byte: u8,
        wide: bool,
    },
    /// Low-half binary arithmetic; the third IR source snapshots the old destination.
    Halfword(PackedBinaryOp),
    /// Packed signed 16-bit dot product with wrapping 32-bit accumulation.
    DotI16,
    /// Packed unsigned 16-bit dot product with wrapping 32-bit accumulation.
    DotU16,
    /// Packed signed 8-bit dot product with wrapping 32-bit accumulation.
    DotI8,
    /// Packed unsigned 8-bit dot product with wrapping 32-bit accumulation.
    DotU8,
    /// Packed signed 4-bit dot product with wrapping 32-bit accumulation.
    DotI4,
    /// Packed unsigned 4-bit dot product with wrapping 32-bit accumulation.
    DotU4,

    /// Packed signed 16-bit multiply-add with wrapping halfword results.
    PackedMadI16,
    /// Packed unsigned 16-bit multiply-add with wrapping halfword results.
    PackedMadU16,
    /// `v_bfi_b32`.
    BfiB32,
    /// `v_add3_u32`.
    Add3U32,
    /// `v_and_or_b32`.
    AndOrB32,
    /// `v_bfe_u32`.
    BfeU32,
    /// `v_alignbit_b32`.
    AlignbitB32,
    /// `v_alignbyte_b32`.
    AlignbyteB32,
    /// `v_or3_b32`.
    Or3B32,
    /// `v_xor3_b32`.
    Xor3B32,
    /// `v_bfe_i32`.
    BfeI32,
    /// `v_lshl_add_u32`.
    LshlAddU32,
    /// `v_add_lshl_u32`.
    AddLshlU32,
    /// `v_lshl_or_b32`.
    LshlOrB32,
    /// `v_min3_i32`.
    Min3I32,
    /// `v_min3_u32`.
    Min3U32,
    /// `v_max3_i32`.
    Max3I32,
    /// `v_max3_u32`.
    Max3U32,
    /// `v_med3_i32`.
    Med3I32,
    /// `v_med3_u32`.
    Med3U32,
    /// Select bytes or sign masks from two 32-bit words.
    PermB32,
    /// XOR then wrapping 32-bit add.
    XadU32,
    /// Four unsigned byte averages with independent rounding bits.
    LerpU8,
    /// Byte SAD excluding components with zero SRC1 bytes.
    MsadU8,
    /// Low unsigned 16-bit product plus a full 32-bit accumulator.
    MadU32U16,
    /// Low signed 16-bit product plus a full 32-bit accumulator.
    MadI32I16,
}

impl VectorTernaryOp {
    /// These low16 writes retain the destination's upper half.
    #[must_use]
    pub const fn retains_high_half(self) -> bool {
        if let Self::Fused { opcode, .. } = self {
            return matches!(opcode, 310 | 311 | 312 | 843 | 863 | 1033);
        }
        if let Self::FloatMath { op, .. } = self {
            return op.retains_high_half();
        }
        matches!(
            self,
            Self::MadU16
                | Self::FloatMinMax { half: true, .. }
                | Self::CvtU16F16 { .. }
                | Self::CvtI16F16 { .. }
                | Self::FrexpMantF16 { .. }
                | Self::CvtF16F32 { .. }
                | Self::CvtF16U16 { .. }
                | Self::CvtF16I16 { .. }
                | Self::FrexpExpI16F16 { .. }
                | Self::FloorF16 { .. }
                | Self::CeilF16 { .. }
                | Self::TruncF16 { .. }
                | Self::RoundEvenF16 { .. }
                | Self::Min3I16
                | Self::Min3U16
                | Self::Max3I16
                | Self::Max3U16
                | Self::Med3I16
                | Self::Med3U16
                | Self::MadI16
        )
    }

    /// A MIXHI result replaces only the high half of an initialized destination.
    #[must_use]
    pub const fn retains_low_half(self) -> bool {
        matches!(self, Self::Fused { opcode: 1034, .. })
    }

    /// Returns the unmodified VOP3 mnemonic.
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::WidePart { opcode, .. } => wide_mnemonic(opcode, true),
            Self::Fused { opcode, wide } => match opcode {
                262 => {
                    if wide {
                        "v_fmac_legacy_f32_e64"
                    } else {
                        "v_fmac_legacy_f32_e32"
                    }
                }
                258 => "v_dot2c_f32_f16",
                336 => "v_mullit_f32",
                350 => "v_cvt_pk_u8_f32",
                351 => "v_div_fixup_f32",
                863 => "v_div_fixup_f16",
                1014 => "v_pk_fma_f16",
                1019 => "v_dot2_f32_f16",
                1032 => "v_fma_mix_f32",
                1033 => "v_fma_mixlo_f16",
                1034 => "v_fma_mixhi_f16",
                269 => "v_dot4c_i32_i8",
                299 => {
                    if wide {
                        "v_fmac_f32_e64"
                    } else {
                        "v_fmac_f32_e32"
                    }
                }
                300 => "v_fmamk_f32",
                301 => "v_fmaak_f32",
                310 => {
                    if wide {
                        "v_fmac_f16_e64"
                    } else {
                        "v_fmac_f16_e32"
                    }
                }
                311 => "v_fmamk_f16",
                312 => "v_fmaak_f16",
                316 => "v_pk_fmac_f16",
                320 => "v_fma_legacy_f32",
                331 => "v_fma_f32",
                843 => "v_fma_f16",
                1015 => "v_pk_add_f16",
                1016 => "v_pk_mul_f16",
                1017 => "v_pk_min_f16",
                1018 => "v_pk_max_f16",
                _ => "unsupported fused",
            },
            Self::FloatMath { op, wide } => op.mnemonic(wide),
            Self::FloatMinMax {
                half,
                maximum,
                three,
                wide,
            } => match (half, maximum, three, wide) {
                (false, false, false, false) => "v_min_f32_e32",
                (false, false, false, true) => "v_min_f32_e64",
                (false, true, false, false) => "v_max_f32_e32",
                (false, true, false, true) => "v_max_f32_e64",
                (true, true, false, false) => "v_max_f16_e32",
                (true, true, false, true) => "v_max_f16_e64",
                (true, false, false, false) => "v_min_f16_e32",
                (true, false, false, true) => "v_min_f16_e64",
                (false, false, true, true) => "v_min3_f32",
                (false, true, true, true) => "v_max3_f32",
                (true, false, true, true) => "v_min3_f16",
                (true, true, true, true) => "v_max3_f16",
                _ => panic!("ternary min/max requires VOP3"),
            },
            Self::CvtRpiI32F32 { wide: false } => "v_cvt_rpi_i32_f32_e32",
            Self::CvtRpiI32F32 { wide: true } => "v_cvt_rpi_i32_f32_e64",
            Self::CvtU16F16 { wide: false } => "v_cvt_u16_f16_e32",
            Self::CvtU16F16 { wide: true } => "v_cvt_u16_f16_e64",
            Self::CvtI16F16 { wide: false } => "v_cvt_i16_f16_e32",
            Self::CvtI16F16 { wide: true } => "v_cvt_i16_f16_e64",
            Self::FrexpMantF16 { wide: false } => "v_frexp_mant_f16_e32",
            Self::FrexpMantF16 { wide: true } => "v_frexp_mant_f16_e64",
            Self::ByteToFloat { byte, wide } => match (byte, wide) {
                (0, false) => "v_cvt_f32_ubyte0_e32",
                (0, true) => "v_cvt_f32_ubyte0_e64",
                (1, false) => "v_cvt_f32_ubyte1_e32",
                (1, true) => "v_cvt_f32_ubyte1_e64",
                (2, false) => "v_cvt_f32_ubyte2_e32",
                (2, true) => "v_cvt_f32_ubyte2_e64",
                (3, false) => "v_cvt_f32_ubyte3_e32",
                (3, true) => "v_cvt_f32_ubyte3_e64",
                _ => panic!("decoder validates byte position"),
            },
            Self::FrexpExpI16F16 { wide: false } => "v_frexp_exp_i16_f16_e32",
            Self::FrexpExpI16F16 { wide: true } => "v_frexp_exp_i16_f16_e64",
            Self::FloorF16 { wide: false } => "v_floor_f16_e32",
            Self::FloorF16 { wide: true } => "v_floor_f16_e64",
            Self::CeilF16 { wide: false } => "v_ceil_f16_e32",
            Self::CeilF16 { wide: true } => "v_ceil_f16_e64",
            Self::TruncF16 { wide: false } => "v_trunc_f16_e32",
            Self::TruncF16 { wide: true } => "v_trunc_f16_e64",
            Self::RoundEvenF16 { wide: false } => "v_rndne_f16_e32",
            Self::RoundEvenF16 { wide: true } => "v_rndne_f16_e64",
            Self::CvtF32I32 { wide: false } => "v_cvt_f32_i32_e32",
            Self::CvtF32I32 { wide: true } => "v_cvt_f32_i32_e64",
            Self::CvtF32U32 { wide: false } => "v_cvt_f32_u32_e32",
            Self::CvtF32U32 { wide: true } => "v_cvt_f32_u32_e64",
            Self::CvtU32F32 { wide: false } => "v_cvt_u32_f32_e32",
            Self::CvtU32F32 { wide: true } => "v_cvt_u32_f32_e64",
            Self::CvtI32F32 { wide: false } => "v_cvt_i32_f32_e32",
            Self::CvtI32F32 { wide: true } => "v_cvt_i32_f32_e64",
            Self::CvtF16F32 { wide: false } => "v_cvt_f16_f32_e32",
            Self::CvtF16F32 { wide: true } => "v_cvt_f16_f32_e64",
            Self::CvtF32F16 { wide: false } => "v_cvt_f32_f16_e32",
            Self::CvtF32F16 { wide: true } => "v_cvt_f32_f16_e64",
            Self::FrexpExpI32F32 { wide: false } => "v_frexp_exp_i32_f32_e32",
            Self::FrexpExpI32F32 { wide: true } => "v_frexp_exp_i32_f32_e64",
            Self::FrexpMantF32 { wide: false } => "v_frexp_mant_f32_e32",
            Self::FrexpMantF32 { wide: true } => "v_frexp_mant_f32_e64",
            Self::CvtF16U16 { wide: false } => "v_cvt_f16_u16_e32",
            Self::CvtF16U16 { wide: true } => "v_cvt_f16_u16_e64",
            Self::CvtF16I16 { wide: false } => "v_cvt_f16_i16_e32",
            Self::CvtF16I16 { wide: true } => "v_cvt_f16_i16_e64",
            Self::MadU16 => "v_mad_u16",
            Self::Min3I16 => "v_min3_i16",
            Self::Min3U16 => "v_min3_u16",
            Self::Max3I16 => "v_max3_i16",
            Self::Max3U16 => "v_max3_u16",
            Self::Med3I16 => "v_med3_i16",
            Self::Med3U16 => "v_med3_u16",
            Self::MadI16 => "v_mad_i16",
            Self::PackU16 => "v_cvt_pk_u16_u32",
            Self::PackI16 => "v_cvt_pk_i16_i32",
            Self::OffsetF32I4 { wide: false } => "v_cvt_off_f32_i4_e32",
            Self::OffsetF32I4 { wide: true } => "v_cvt_off_f32_i4_e64",
            Self::TruncF32 { wide: false } => "v_trunc_f32_e32",
            Self::TruncF32 { wide: true } => "v_trunc_f32_e64",
            Self::CeilF32 { wide: false } => "v_ceil_f32_e32",
            Self::CeilF32 { wide: true } => "v_ceil_f32_e64",
            Self::RoundEvenF32 { wide: false } => "v_rndne_f32_e32",
            Self::RoundEvenF32 { wide: true } => "v_rndne_f32_e64",
            Self::FloorF32 { wide: false } => "v_floor_f32_e32",
            Self::FloorF32 { wide: true } => "v_floor_f32_e64",
            Self::Halfword(op) => match op {
                PackedBinaryOp::AddU16 => "v_add_nc_u16",
                PackedBinaryOp::SubU16 => "v_sub_nc_u16",
                PackedBinaryOp::MulU16 => "v_mul_lo_u16",
                PackedBinaryOp::LshrB16 => "v_lshrrev_b16",
                PackedBinaryOp::AshrI16 => "v_ashrrev_i16",
                PackedBinaryOp::MaxU16 => "v_max_u16",
                PackedBinaryOp::MaxI16 => "v_max_i16",
                PackedBinaryOp::MinU16 => "v_min_u16",
                PackedBinaryOp::MinI16 => "v_min_i16",
                PackedBinaryOp::LshlB16 => "v_lshlrev_b16",
                PackedBinaryOp::AddI16 => "v_add_nc_i16",
                PackedBinaryOp::SubI16 => "v_sub_nc_i16",
            },
            Self::DotI16 => "v_dot2_i32_i16",
            Self::DotU16 => "v_dot2_u32_u16",
            Self::DotI8 => "v_dot4_i32_i8",
            Self::DotU8 => "v_dot4_u32_u8",
            Self::DotI4 => "v_dot8_i32_i4",
            Self::DotU4 => "v_dot8_u32_u4",
            Self::PackedMadI16 => "v_pk_mad_i16",
            Self::PackedMadU16 => "v_pk_mad_u16",
            Self::BfiB32 => "v_bfi_b32",
            Self::Add3U32 => "v_add3_u32",
            Self::AndOrB32 => "v_and_or_b32",
            Self::BfeU32 => "v_bfe_u32",
            Self::AlignbitB32 => "v_alignbit_b32",
            Self::AlignbyteB32 => "v_alignbyte_b32",
            Self::Or3B32 => "v_or3_b32",
            Self::Xor3B32 => "v_xor3_b32",
            Self::BfeI32 => "v_bfe_i32",
            Self::LshlAddU32 => "v_lshl_add_u32",
            Self::AddLshlU32 => "v_add_lshl_u32",
            Self::LshlOrB32 => "v_lshl_or_b32",
            Self::Min3I32 => "v_min3_i32",
            Self::Min3U32 => "v_min3_u32",
            Self::Max3I32 => "v_max3_i32",
            Self::Max3U32 => "v_max3_u32",
            Self::Med3I32 => "v_med3_i32",
            Self::Med3U32 => "v_med3_u32",
            Self::PermB32 => "v_perm_b32",
            Self::XadU32 => "v_xad_u32",
            Self::LerpU8 => "v_lerp_u8",
            Self::MsadU8 => "v_msad_u8",
            Self::MadU32U16 => "v_mad_u32_u16",
            Self::MadI32I16 => "v_mad_i32_i16",
        }
    }
}

/// A scalar 32-bit source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScalarSource {
    /// A normal SGPR index or VCC/EXEC half (106/107/126/127).
    Register(u8),
    /// Inline integer or literal word, represented by its bits.
    Immediate(u32),
}

impl fmt::Display for ScalarSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Register(106) => formatter.write_str("vcc_lo"),
            Self::Register(107) => formatter.write_str("vcc_hi"),
            Self::Register(126) => formatter.write_str("exec_lo"),
            Self::Register(127) => formatter.write_str("exec_hi"),
            Self::Register(register) => write!(formatter, "s{register}"),
            Self::Immediate(value) => match value as i32 {
                integer @ -16..=64 => write!(formatter, "{integer}"),
                _ => write!(formatter, "0x{value:x}"),
            },
        }
    }
}

/// Relation tested by a VOPC integer compare; S0 is SRC0 and S1 is VSRC1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompareRelation {
    /// S0 < S1 (opcode offset 1).
    Less,
    /// S0 == S1 (offset 2).
    Equal,
    /// S0 <= S1 (offset 3).
    LessOrEqual,
    /// S0 > S1 (offset 4).
    Greater,
    /// S0 != S1 (offset 5).
    NotEqual,
    /// S0 >= S1 (offset 6).
    GreaterOrEqual,
}

/// A 32-bit VOPC integer compare: one relation over signed or unsigned operands.
///
/// The per-lane test follows the RDNA 2 ISA guide, section 12.9 (Table 59) and
/// the pinned XML descriptions. VCC and EXEC rules are in
/// docs/shaders/vector-compare.md.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VectorCompareOp {
    /// The tested relation.
    pub relation: CompareRelation,
    /// `_i32` (two's complement) when true, `_u32` when false.
    pub signed: bool,
}

impl VectorCompareOp {
    /// Lower-case mnemonic of the 32-bit VOPC encoding.
    pub fn mnemonic(self) -> &'static str {
        const SIGNED: [&str; 6] = [
            "v_cmp_lt_i32_e32",
            "v_cmp_eq_i32_e32",
            "v_cmp_le_i32_e32",
            "v_cmp_gt_i32_e32",
            "v_cmp_ne_i32_e32",
            "v_cmp_ge_i32_e32",
        ];
        const UNSIGNED: [&str; 6] = [
            "v_cmp_lt_u32_e32",
            "v_cmp_eq_u32_e32",
            "v_cmp_le_u32_e32",
            "v_cmp_gt_u32_e32",
            "v_cmp_ne_u32_e32",
            "v_cmp_ge_u32_e32",
        ];
        let index = self.relation as usize;
        if self.signed {
            SIGNED[index]
        } else {
            UNSIGNED[index]
        }
    }

    /// The per-lane test result for operand bits S0 and S1.
    pub fn test(self, src0: u32, src1: u32) -> bool {
        let ordering = if self.signed {
            (src0 as i32).cmp(&(src1 as i32))
        } else {
            src0.cmp(&src1)
        };
        match self.relation {
            CompareRelation::Less => ordering.is_lt(),
            CompareRelation::Equal => ordering.is_eq(),
            CompareRelation::LessOrEqual => ordering.is_le(),
            CompareRelation::Greater => ordering.is_gt(),
            CompareRelation::NotEqual => ordering.is_ne(),
            CompareRelation::GreaterOrEqual => ordering.is_ge(),
        }
    }
}

/// Output targeted by a supported uncompressed four-component export.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportTarget {
    /// Vertex clip position.
    Position0,
    /// Vertex parameter slot zero.
    Parameter0,
    /// Pixel color attachment index (the supported decoder bounds this to 0..=7).
    RenderTarget(u8),
}

/// Phase of a pixel parameter interpolation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterpolationPhase {
    /// Initialize the destination with the base and I-coordinate terms.
    First,
    /// Add the J-coordinate term to the destination.
    Second,
}

/// Byte or halfword buffer load extending its result to one 32-bit VGPR.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BufferLoadKind {
    /// Zero-extend an unsigned byte.
    Ubyte,
    /// Sign-extend a signed byte.
    Sbyte,
    /// Zero-extend an unsigned halfword.
    Ushort,
    /// Sign-extend a signed halfword.
    Sshort,
}

impl BufferLoadKind {
    /// Returns the unmodified MUBUF mnemonic.
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::Ubyte => "buffer_load_ubyte",
            Self::Sbyte => "buffer_load_sbyte",
            Self::Ushort => "buffer_load_ushort",
            Self::Sshort => "buffer_load_sshort",
        }
    }
}

/// Bounded fixed-VCC selection and unsigned carry/borrow operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorMaskOp {
    Select,
    AddCarry,
    SubBorrow,
    SubRevBorrow,
    Add,
    Sub,
    SubRev,
}
impl VectorMaskOp {
    pub const fn reads_vcc(self) -> bool {
        matches!(
            self,
            Self::Select | Self::AddCarry | Self::SubBorrow | Self::SubRevBorrow
        )
    }
    pub const fn writes_vcc(self) -> bool {
        !matches!(self, Self::Select)
    }
    pub const fn subtracts(self) -> bool {
        matches!(
            self,
            Self::SubBorrow | Self::SubRevBorrow | Self::Sub | Self::SubRev
        )
    }
    pub const fn reverses(self) -> bool {
        matches!(self, Self::SubRevBorrow | Self::SubRev)
    }
    pub const fn mnemonic(self, wide: bool) -> &'static str {
        match (self, wide) {
            (Self::Select, false) => "v_cndmask_b32_e32",
            (Self::Select, true) => "v_cndmask_b32_e64",
            (Self::AddCarry, false) => "v_add_co_ci_u32_e32",
            (Self::AddCarry, true) => "v_add_co_ci_u32_e64",
            (Self::SubBorrow, false) => "v_sub_co_ci_u32_e32",
            (Self::SubBorrow, true) => "v_sub_co_ci_u32_e64",
            (Self::SubRevBorrow, false) => "v_subrev_co_ci_u32_e32",
            (Self::SubRevBorrow, true) => "v_subrev_co_ci_u32_e64",
            (Self::Add, _) => "v_add_co_u32",
            (Self::Sub, _) => "v_sub_co_u32",
            (Self::SubRev, _) => "v_subrev_co_u32",
        }
    }
}

/// Instruction forms accepted by the gfx1030 decoder.
///
/// Vector operations use VGPR indices and scalar operations use SGPR indices.
/// The buffer `resource` is the first SGPR of its four-word descriptor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(missing_docs)]
pub enum Instruction {
    /// VOP3B integer multiply-add with a VGPR pair result and VCC bit-64 mask.
    /// Signed flags follow literal `{vcc_out,D.i64}` concatenation of the exact
    /// sign-extended sum, not signed-overflow status. Independent acceptance pending.
    Mad64 {
        signed: bool,
        dst: u8,
        src0: u8,
        src1: u8,
        src2: u8,
    },
    /// Four sliding byte SAD windows, with bounded VGPR pair/quad operands.
    MultiwordSad {
        opcode: u16,
        dst: u8,
        src0: u8,
        src1: u8,
        src2: u8,
    },
    /// Default VGPR division preparation; SCALE writes VCC, FMAS reads it.
    VectorDivision {
        opcode: u16,
        dst: u8,
        sources: [u8; 3],
    },
    /// Binary64 arithmetic, with two or three captured VGPR pairs.
    VectorFp64 {
        opcode: u16,
        dst: u8,
        sources: [u8; 3],
    },
    /// Default VGPR-only operation with one or two output words.
    VectorWide {
        opcode: u16,
        wide: bool,
        dst: u8,
        src0: u8,
        src1: u8,
    },
    /// Scatter VGPR data through byte addresses; result requires an LGKM wait.
    DsPermuteB32 {
        dst: u8,
        addr: u8,
        data: u8,
        offset: u16,
    },
    /// Gather a VGPR lane through a byte address; result requires an LGKM wait.
    DsBpermuteB32 {
        dst: u8,
        addr: u8,
        data: u8,
        offset: u16,
    },
    /// Swizzle VGPR lanes using the DS immediate; result requires an LGKM wait.
    DsSwizzleB32 {
        dst: u8,
        src: u8,
        offset: u16,
    },
    /// Gather within or across 16-lane rows using two normal SGPR selectors.
    Permlane16B32 {
        dst: u8,
        src: u8,
        select_lo: u8,
        select_hi: u8,
        cross_row: bool,
        fetch_inactive: bool,
        bound_control: bool,
    },
    /// Write normal SGPR or constant data to one VGPR lane, independently of EXEC.
    WriteLaneB32 {
        dst: u8,
        src: ScalarSource,
        lane: u8,
    },
    /// Copy the first active VGPR lane (lane zero for empty EXEC) to an SGPR.
    ReadFirstLaneB32 {
        dst: u8,
        src: u8,
    },
    /// Read a VGPR lane selected by the low five bits of a normal SGPR.
    ReadLaneB32 {
        dst: u8,
        src: u8,
        lane: u8,
    },
    /// Contiguous 1D sample or 2D gather operands; values and bindings are checked at lowering.
    ImageSampleMemory {
        op: ImageSampleMemoryOp,
        address: u8,
        data: u8,
        resource: u8,
        sampler: u8,
    },
    /// Normalized DIM2D query: two FP32 coordinates and clamped/raw LOD results.
    ImageGetLod {
        address: u8,
        data: u8,
        resource: u8,
        sampler: u8,
    },
    /// Clock read writes the low/high words of the normal SGPR pair dst,dst+1.
    /// The decoder currently admits realtime only; units belong to its dedicated ABI.
    ScalarClock {
        realtime: bool,
        dst: u8,
    },
    /// Full precision BVH query: four-word resource, 11/12 input and four output VGPRs.
    /// Address operands are captured before an overlapping result write.
    ImageBvh {
        wide: bool,
        address: u8,
        data: u8,
        resource: u8,
    },
    /// Canonical 1D image operands; resource is an eight-aligned SGPR base.
    ImageMemory {
        op: ImageMemoryOp,
        address: u8,
        data: u8,
        resource: u8,
        dmask: u8,
        returning: bool,
    },
    /// Typed buffer operands; FORMAT interpretation is runtime admission policy.
    TypedBufferMemory {
        op: TypedBufferMemoryOp,
        address: u8,
        data: u8,
        resource: u8,
        offset: u16,
        format: u8,
    },
    /// Actual SGPR base and destination; unsigned, dword-aligned byte displacement.
    ScalarMemory {
        op: ScalarMemoryOp,
        address: u8,
        data: u8,
        offset: u32,
    },
    /// Bounded control; the compiler proves private allocation and immutable code contracts.
    MemoryControl {
        op: MemoryControlOp,
        immediate: u16,
    },
    /// LDS_BASE is the private slice; fixed synthetic M0=0, address adds guest lane ID.
    /// Workgroup-shared LDS counter operation, admitted only by the shared compiler.
    SharedCounter {
        consume: bool,
        dst: u8,
        offset: u16,
    },
    /// Workgroup rendezvous; never a memory-counter completion.
    WorkgroupBarrier,
    /// GDS-only wave synchronization; source occupies the DS ADDR byte.
    Gws {
        op: GwsOp,
        resource: u8,
        source: Option<u8>,
    },
    /// Dedicated EXEC=1 ordered GDS counter request.
    OrderedCount {
        dst: u8,
        src: u8,
        offset: u16,
    },
    GlobalAddTid {
        store: bool,
        data: u8,
        saddr: u8,
        offset: i16,
    },
    LocalAddTid {
        store: bool,
        data: u8,
        offset: u16,
    },
    /// Canonical LDS operands. Pure reads leave both data fields zero; forms
    /// without DATA1 or a returned value leave those encoded fields zero.
    LocalMemory {
        op: LocalMemoryOp,
        address: u8,
        data: u8,
        data1: u8,
        dst: Option<u8>,
        /// Paired byte offsets for dual forms; full byte displacement for wide transfers.
        /// Other nondual forms admit only the low eight bits.
        offset: u16,
    },
    AtomicMemory {
        op: AtomicMemoryOp,
        address: u8,
        data: u8,
        dst: Option<u8>,
        offset: i16,
    },
    /// Canonical FLAT/GLOBAL address pair or SCRATCH vector byte offset.
    /// Loads use `data` as VDST, stores as VDATA. D16 loads retain the other
    /// half of that VGPR. Runtime memory admission is checked by the compiler.
    Memory {
        op: MemoryOp,
        address: u8,
        data: u8,
        offset: i16,
    },
    /// OFFEN-only MUBUF. `resource` is the four-aligned SGPR start; `offset`
    /// is unsigned 12-bit. Atomic GLC returns the old value into VDATA itself.
    BufferMemory {
        op: BufferMemoryOp,
        address: u8,
        data: u8,
        resource: u8,
        offset: u16,
        returning: bool,
    },
    /// Indexed 32-bit buffer read into a VGPR.
    BufferLoadDword {
        data: u8,
        index: u8,
        resource: u8,
    },
    /// Indexed byte or halfword buffer read extending to a full VGPR.
    BufferLoadNarrow {
        kind: BufferLoadKind,
        data: u8,
        index: u8,
        resource: u8,
    },
    /// Indexed 32-bit buffer write from a VGPR.
    BufferStoreDword {
        data: u8,
        index: u8,
        resource: u8,
    },
    /// `s_waitcnt vmcnt(0)`.
    WaitLoad,
    /// `s_waitcnt lgkmcnt(0)`.
    WaitLgkm,
    /// `s_waitcnt_vmcnt null, 0`.
    WaitVmcnt,
    /// `s_waitcnt_vscnt null, 0`.
    WaitStore,
    /// Register-relative scalar move; opcode is the SOP1 identity.
    ScalarRelative {
        opcode: u8,
        dst: u8,
        src: u8,
    },
    /// Register-relative vector move or swap; opcode is the VOP1 identity.
    VectorRelative {
        opcode: u8,
        wide: bool,
        dst: u8,
        src: u8,
    },
    /// VOP1 unmodified 32-bit vector move.
    MoveB32 {
        dst: u8,
        src: VectorSource,
    },
    /// VOP3 unsigned 32-bit addition with no carry or input/output modifiers.
    AddNoCarryU32 {
        dst: u8,
        src0: u8,
        src1: u8,
    },
    /// Unmodified full-width product; preserves SCC, VCC and EXEC.
    VectorProduct {
        op: VectorProductOp,
        dst: u8,
        src0: VectorSource,
        src1: VectorSource,
    },
    /// Saturating e64 integer operation; preserves SCC, VCC and EXEC.
    VectorClampedE64 {
        op: VectorClampOp,
        dst: u8,
        src0: VectorSource,
        src1: VectorSource,
    },
    /// Canonical e64 integer binary alias; preserves SCC, VCC and EXEC.
    VectorBinaryE64 {
        op: VectorBinaryOp,
        dst: u8,
        src0: VectorSource,
        src1: VectorSource,
    },
    /// Canonical e64 integer unary alias; preserves SCC, VCC and EXEC.
    VectorUnaryE64 {
        op: VectorUnaryOp,
        dst: u8,
        src: VectorSource,
    },
    /// Unmodified mask/count operation; preserves SCC, VCC and EXEC.
    VectorBitBinary {
        op: VectorBitBinaryOp,
        dst: u8,
        src0: VectorSource,
        src1: VectorSource,
    },
    /// MAD24/SAD with optional final destination saturation; preserves flags.
    VectorMadSad {
        op: VectorMadSadOp,
        clamp: bool,
        dst: u8,
        src0: VectorSource,
        src1: VectorSource,
        src2: VectorSource,
    },
    /// Unmodified three-source integer operation; preserves SCC, VCC and EXEC.
    VectorTernary {
        op: VectorTernaryOp,
        dst: u8,
        src0: VectorSource,
        src1: VectorSource,
        src2: VectorSource,
    },
    /// SOP1 32-bit move to a normal SGPR or an EXEC/VCC half.
    ScalarWide {
        op: ScalarWideOp,
        dst: u8,
        src0: u8,
        src1: u8,
    },
    ScalarMoveB32 {
        dst: u8,
        src: ScalarSource,
    },
    /// SOP1 read/modify/write of one old-destination bit; preserves SCC.
    ScalarBitSetB32 {
        dst: u8,
        index: ScalarSource,
        value: bool,
    },
    /// SOPC tests a source bit against `value`, replacing SCC only.
    ScalarBitCompareB32 {
        src: ScalarSource,
        index: ScalarSource,
        value: bool,
    },
    /// SOP1 writes a normal SGPR only when incoming SCC is true; preserves SCC.
    ScalarConditionalMoveB32 {
        dst: u8,
        src: ScalarSource,
    },
    /// SOPK conditionally writes a sign-extended immediate; preserves SCC.
    ScalarConditionalMoveImmediateI32 {
        dst: u8,
        immediate: i16,
    },
    /// Fixed VCC, plain VGPR mask selection or carry arithmetic.
    /// Compute admission requires static EXEC; carry-in/select also require static VCC.
    /// Carry/borrow output is runtime; consuming it in another carry-in VectorMask
    /// requires an explicit static VCC reset. SCC and EXEC are preserved.
    /// Wave32 carry/borrow output leaves VCC_HI unknown; CNDMASK preserves both halves.
    VectorMask {
        op: VectorMaskOp,
        wide: bool,
        dst: u8,
        src0: u8,
        src1: u8,
    },
    /// Static normal-SGPR WQM, QUADMASK, SAVEEXEC and WREXEC subset.
    ScalarMask {
        op: ScalarMaskOp,
        dst: u8,
        src: u8,
    },
    ScalarUnary {
        op: ScalarUnaryOp,
        dst: u8,
        src: ScalarSource,
    },
    /// SOP2 32-bit integer operation writing a normal SGPR (s0-s105) and, for
    /// most operations, SCC; `s_cselect_b32` also reads SCC.
    ScalarAlu {
        op: ScalarAluOp,
        dst: u8,
        src0: ScalarSource,
        src1: ScalarSource,
    },
    /// SOPC 32-bit integer compare writing only SCC.
    ScalarCompare {
        op: ScalarCompareOp,
        src0: ScalarSource,
        src1: ScalarSource,
    },
    /// VOPC 32-bit integer compare writing a Wave32 mask to `vcc_lo`.
    /// `src0` is a VGPR, `s0-s105`, `vcc_lo`, an inline integer, inline float bits
    /// (selectors 240..248), or a literal.
    VectorCompare {
        op: VectorCompareOp,
        src0: VectorSource,
        src1: u8,
    },
    /// Additional bounded comparisons; VOP3 admits only VCC and plain VGPR inputs.
    VectorCompareTyped {
        op: TypedVectorCompareOp,
        src0: VectorSource,
        src1: u8,
        wide: bool,
    },
    /// VOP1 32-bit per-lane integer operation. Sources use the VOP2 domain.
    /// Inactive lanes keep `dst`; SCC, VCC and EXEC are unchanged.
    VectorUnary {
        op: VectorUnaryOp,
        dst: u8,
        src: VectorSource,
    },
    /// VOP2 32-bit per-lane integer operation from the semantic registry.
    /// `src0` is a VGPR, `s0-s105`, `vcc_lo`, an inline integer, inline float bits
    /// (selectors 240..248), or a literal;
    /// `src1` is a VGPR. Inactive lanes keep `dst`.
    VectorAlu {
        op: VectorAluOp,
        dst: u8,
        src0: VectorSource,
        src1: u8,
    },
    /// SOPP jump to a stream byte offset when SCC is clear.
    BranchSccZero {
        target: usize,
    },
    BranchSccOne {
        target: usize,
    },
    /// SOPP jump when the Wave32 execution mask is empty.
    BranchExecZero {
        target: usize,
    },
    /// SOPP jump when the Wave32 execution mask is nonzero.
    BranchExecNonZero {
        target: usize,
    },
    /// SOPP jump when the Wave32 vector condition mask is empty.
    BranchVccZero {
        target: usize,
    },
    /// SOPP jump when the Wave32 vector condition mask is nonzero.
    BranchVccNonZero {
        target: usize,
    },
    /// SOPP unconditional jump to a stream byte offset.
    Branch {
        target: usize,
    },
    /// VOP2 logical left shift with the count in src0.
    VectorLshlrevB32 {
        dst: u8,
        src0: VectorSource,
        src1: u8,
    },
    /// VOP2 logical right shift with the count in src0.
    VectorLshrrevB32 {
        dst: u8,
        src0: VectorSource,
        src1: u8,
    },
    /// VOP2 arithmetic right shift with the count in src0.
    VectorAshrrevI32 {
        dst: u8,
        src0: VectorSource,
        src1: u8,
    },
    /// VOP2 bitwise AND.
    VectorAndB32 {
        dst: u8,
        src0: VectorSource,
        src1: u8,
    },
    /// VOP2 bitwise OR.
    VectorOrB32 {
        dst: u8,
        src0: VectorSource,
        src1: u8,
    },
    /// VOP2 bitwise XOR.
    VectorXorB32 {
        dst: u8,
        src0: VectorSource,
        src1: u8,
    },
    /// VOP2 single-precision addition. Execution requires an explicit FP mode.
    VectorAddF32 {
        dst: u8,
        src0: u8,
        src1: u8,
    },
    /// VOP2 single-precision multiplication. Execution requires an explicit FP mode.
    VectorMulF32 {
        dst: u8,
        src0: u8,
        src1: u8,
    },
    /// Full, uncompressed four-component graphics export.
    Export {
        target: ExportTarget,
        sources: [u8; 4],
        /// Explicit DONE flag. Pixel export sequences terminate only at DONE.
        done: bool,
    },
    /// Raw parameter-word load for the dedicated synthetic parameter ABI.
    ParameterLoad {
        e64: bool,
        dst: u8,
        selector: u8,
        attribute: u8,
        component: u8,
    },
    /// Bounded half-parameter arithmetic; source high is distinct from destination selection.
    /// Sources are captured before any aliased destination write; P2 preserves upper16.
    InterpolateHalf {
        op: HalfInterpolationOp,
        dst: u8,
        coordinate: u8,
        source: Option<u8>,
        attribute: u8,
        component: u8,
        high: bool,
    },
    /// Parameter interpolation with a source barycentric coordinate and an attribute component.
    Interpolate {
        /// Preserve the instruction encoding while sharing pair semantics.
        e64: bool,
        phase: InterpolationPhase,
        dst: u8,
        coordinate: u8,
        attribute: u8,
        component: u8,
    },
    /// MIMG image_sample_lz 2D RGBA8 texture sample with level of detail zero.
    ImageSampleLz {
        /// Four contiguous destination VGPRs [dst..dst+3] receiving RGBA.
        dst: u8,
        /// Two contiguous coordinate VGPRs [coord..coord+1] containing (u, v).
        coord: u8,
        /// First SGPR of the eight-word resource descriptor s[resource..resource+7].
        resource: u8,
        /// First SGPR of the four-word sampler descriptor s[sampler..sampler+3].
        sampler: u8,
    },
    /// MIMG image_sample_lz 2D-array RGBA texture sample with level of detail zero.
    ImageSampleLzArray {
        /// Four contiguous destination VGPRs [dst..dst+3] receiving RGBA.
        dst: u8,
        /// Three contiguous coordinate VGPRs [coord..coord+2] containing float (u, v, layer).
        coord: u8,
        /// First SGPR of the eight-word resource descriptor s[resource..resource+7].
        resource: u8,
        /// First SGPR of the four-word sampler descriptor s[sampler..sampler+3].
        sampler: u8,
    },
    /// Plain DIM1 image store; coordinates and integer data retain their uint bits.
    ImageStore2D {
        /// First data source VGPR; four words for mask15, one for mask1.
        data: u8,
        /// Two contiguous uint coordinate VGPRs, x then y.
        coord: u8,
        /// Eight-word resource descriptor base SGPR.
        resource: u8,
        /// Supported component masks: 15 (RGBA) or 1 (R).
        dmask: u8,
    },
    /// Terminates the wave and waits for outstanding memory operations.
    EndProgram,
}

/// Formats an SGPR destination with LLVM's names for the EXEC and VCC halves.
struct ScalarDestination(u8);

impl fmt::Display for ScalarDestination {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            106 => formatter.write_str("vcc_lo"),
            107 => formatter.write_str("vcc_hi"),
            126 => formatter.write_str("exec_lo"),
            127 => formatter.write_str("exec_hi"),
            register => write!(formatter, "s{register}"),
        }
    }
}

impl Instruction {
    /// Returns the mnemonic for the exact encoding family represented.
    pub fn mnemonic(self) -> &'static str {
        match self {
            Self::DsPermuteB32 { .. } => "ds_permute_b32",
            Self::DsBpermuteB32 { .. } => "ds_bpermute_b32",
            Self::DsSwizzleB32 { .. } => "ds_swizzle_b32",
            Self::Permlane16B32 {
                cross_row: false, ..
            } => "v_permlane16_b32",
            Self::Permlane16B32 {
                cross_row: true, ..
            } => "v_permlanex16_b32",
            Self::MemoryControl { op, .. } => op.mnemonic(),
            Self::SharedCounter { consume, .. } => {
                if consume {
                    "ds_consume"
                } else {
                    "ds_append"
                }
            }
            Self::WorkgroupBarrier => "s_barrier",
            Self::Gws { op, .. } => op.mnemonic(),
            Self::OrderedCount { .. } => "ds_ordered_count",
            Self::GlobalAddTid { store, .. } => {
                if store {
                    "global_store_dword_addtid"
                } else {
                    "global_load_dword_addtid"
                }
            }
            Self::LocalAddTid { store, .. } => {
                if store {
                    "ds_write_addtid_b32"
                } else {
                    "ds_read_addtid_b32"
                }
            }
            Self::WaitLgkm => "s_waitcnt",
            Self::WriteLaneB32 { .. } => "v_writelane_b32",
            Self::ReadFirstLaneB32 { .. } => "v_readfirstlane_b32",
            Self::ReadLaneB32 { .. } => "v_readlane_b32",
            Self::BufferMemory { op, .. } => op.mnemonic(),
            Self::ImageSampleMemory { op, .. } => op.mnemonic(),
            Self::ImageGetLod { .. } => "image_get_lod",
            Self::ScalarClock { realtime, .. } => {
                if realtime {
                    "s_memrealtime"
                } else {
                    "s_memtime"
                }
            }
            Self::ImageBvh { wide, .. } => {
                if wide {
                    "image_bvh64_intersect_ray"
                } else {
                    "image_bvh_intersect_ray"
                }
            }
            Self::ImageMemory { op, .. } => op.mnemonic(),
            Self::LocalMemory { op, .. } => op.mnemonic(),
            Self::TypedBufferMemory { op, .. } => op.mnemonic(),
            Self::ScalarMemory { op, .. } => op.mnemonic(),
            Self::AtomicMemory { op, .. } => op.mnemonic(),
            Self::Memory { op, .. } => op.mnemonic(),
            Self::BufferLoadDword { .. } => "buffer_load_dword",
            Self::BufferLoadNarrow { kind, .. } => kind.mnemonic(),
            Self::BufferStoreDword { .. } => "buffer_store_dword",
            Self::WaitLoad => "s_waitcnt",
            Self::WaitVmcnt => "s_waitcnt_vmcnt",
            Self::WaitStore => "s_waitcnt_vscnt",
            Self::ScalarRelative { opcode, .. } => match opcode {
                46 => "s_movrels_b32",
                47 => "s_movrels_b64",
                48 => "s_movreld_b32",
                49 => "s_movreld_b64",
                _ => "s_movrelsd_2_b32",
            },
            Self::VectorRelative { opcode, wide, .. } => match (opcode, wide) {
                (66, false) => "v_movreld_b32_e32",
                (66, true) => "v_movreld_b32_e64",
                (67, false) => "v_movrels_b32_e32",
                (67, true) => "v_movrels_b32_e64",
                (68, false) => "v_movrelsd_b32_e32",
                (68, true) => "v_movrelsd_b32_e64",
                (72, false) => "v_movrelsd_2_b32_e32",
                (72, true) => "v_movrelsd_2_b32_e64",
                (101, _) => "v_swap_b32",
                _ => "v_swaprel_b32",
            },
            Self::MoveB32 { .. } => "v_mov_b32_e32",
            Self::AddNoCarryU32 { .. } => "v_add_nc_u32_e64",
            Self::VectorProduct { op, .. } => op.mnemonic(),
            Self::VectorClampedE64 { op, .. } => op.mnemonic(),
            Self::VectorBinaryE64 { op, .. } => op.assembly_name(),
            Self::VectorUnaryE64 { op, .. } => match op {
                VectorUnaryOp::NotB32 => "v_not_b32_e64",
                VectorUnaryOp::BfrevB32 => "v_bfrev_b32_e64",
                VectorUnaryOp::FfbhU32 => "v_ffbh_u32_e64",
                VectorUnaryOp::FfblB32 => "v_ffbl_b32_e64",
                VectorUnaryOp::FfbhI32 => "v_ffbh_i32_e64",
            },
            Self::VectorBitBinary { op, .. } => op.mnemonic(),
            Self::VectorMadSad { op, .. } => op.mnemonic(),
            Self::VectorTernary { op, .. } => op.mnemonic(),
            Self::Mad64 { signed, .. } => {
                if signed {
                    "v_mad_i64_i32"
                } else {
                    "v_mad_u64_u32"
                }
            }
            Self::MultiwordSad { opcode, .. } => match opcode {
                370 => "v_qsad_pk_u16_u8",
                371 => "v_mqsad_pk_u16_u8",
                _ => "v_mqsad_u32_u8",
            },
            Self::VectorDivision { opcode, .. } => wide_mnemonic(opcode, true),
            Self::VectorFp64 { opcode, .. } => wide_mnemonic(opcode, true),
            Self::VectorWide { opcode, wide, .. } => wide_mnemonic(opcode, wide),
            Self::ScalarWide { op, .. } => op.mnemonic(),
            Self::ScalarMoveB32 { .. } => "s_mov_b32",
            Self::ScalarBitSetB32 { value: false, .. } => "s_bitset0_b32",
            Self::ScalarBitSetB32 { value: true, .. } => "s_bitset1_b32",
            Self::ScalarBitCompareB32 { value: false, .. } => "s_bitcmp0_b32",
            Self::ScalarBitCompareB32 { value: true, .. } => "s_bitcmp1_b32",
            Self::ScalarConditionalMoveB32 { .. } => "s_cmov_b32",
            Self::ScalarConditionalMoveImmediateI32 { .. } => "s_cmovk_i32",
            Self::VectorMask { op, wide, .. } => op.mnemonic(wide),
            Self::ScalarMask { op, .. } => op.mnemonic(),
            Self::ScalarUnary { op, .. } => op.mnemonic(),
            Self::ScalarAlu { op, .. } => op.mnemonic(),
            Self::ScalarCompare { op, .. } => op.mnemonic(),
            Self::VectorCompare { op, .. } => op.mnemonic(),
            Self::VectorCompareTyped { op, wide, .. } => op.mnemonic(wide),
            Self::VectorAlu { op, .. } => op.assembly_name(),
            Self::VectorUnary { op, .. } => op.assembly_name(),
            Self::BranchSccZero { .. } => "s_cbranch_scc0",
            Self::BranchSccOne { .. } => "s_cbranch_scc1",
            Self::BranchExecZero { .. } => "s_cbranch_execz",
            Self::BranchExecNonZero { .. } => "s_cbranch_execnz",
            Self::BranchVccZero { .. } => "s_cbranch_vccz",
            Self::BranchVccNonZero { .. } => "s_cbranch_vccnz",
            Self::Branch { .. } => "s_branch",
            Self::VectorLshlrevB32 { .. } => "v_lshlrev_b32_e32",
            Self::VectorLshrrevB32 { .. } => "v_lshrrev_b32_e32",
            Self::VectorAshrrevI32 { .. } => "v_ashrrev_i32_e32",
            Self::VectorAndB32 { .. } => "v_and_b32_e32",
            Self::VectorOrB32 { .. } => "v_or_b32_e32",
            Self::VectorXorB32 { .. } => "v_xor_b32_e32",
            Self::VectorAddF32 { .. } => "v_add_f32_e32",
            Self::VectorMulF32 { .. } => "v_mul_f32_e32",
            Self::Export { .. } => "exp",
            Self::ParameterLoad { e64, .. } => {
                if e64 {
                    "v_interp_mov_f32_e64"
                } else {
                    "v_interp_mov_f32_e32"
                }
            }
            Self::InterpolateHalf { op, .. } => op.mnemonic(),
            Self::Interpolate {
                e64: true,
                phase: InterpolationPhase::First,
                ..
            } => "v_interp_p1_f32_e64",
            Self::Interpolate {
                e64: true,
                phase: InterpolationPhase::Second,
                ..
            } => "v_interp_p2_f32_e64",
            Self::Interpolate {
                phase: InterpolationPhase::First,
                ..
            } => "v_interp_p1_f32_e32",
            Self::Interpolate {
                phase: InterpolationPhase::Second,
                ..
            } => "v_interp_p2_f32_e32",
            Self::ImageSampleLz { .. } | Self::ImageSampleLzArray { .. } => "image_sample_lz",
            Self::ImageStore2D { .. } => "image_store",
            Self::EndProgram => "s_endpgm",
        }
    }
}

impl fmt::Display for Instruction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.mnemonic())?;
        match *self {
            Self::DsBpermuteB32 {
                dst,
                addr,
                data,
                offset,
            }
            | Self::DsPermuteB32 {
                dst,
                addr,
                data,
                offset,
            } => {
                write!(formatter, " v{dst}, v{addr}, v{data}")?;
                if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                Ok(())
            }
            Self::DsSwizzleB32 { dst, src, offset } => {
                write!(formatter, " v{dst}, v{src}")?;
                if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                Ok(())
            }
            Self::Permlane16B32 {
                dst,
                src,
                select_lo,
                select_hi,
                fetch_inactive,
                bound_control,
                ..
            } => {
                write!(formatter, " v{dst}, v{src}, s{select_lo}, s{select_hi}")?;
                if fetch_inactive || bound_control {
                    write!(
                        formatter,
                        " op_sel:[{},{}]",
                        u8::from(fetch_inactive),
                        u8::from(bound_control)
                    )?;
                }
                Ok(())
            }
            Self::MemoryControl { op, immediate } => match op {
                MemoryControlOp::WaitExp | MemoryControlOp::WaitLgkm => {
                    formatter.write_str(" null, 0")
                }
                MemoryControlOp::InstPrefetch | MemoryControlOp::Depctr => {
                    write!(formatter, " {immediate}")
                }
                _ => Ok(()),
            },
            Self::SharedCounter { dst, offset, .. } => {
                write!(formatter, " v{dst}")?;
                if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                Ok(())
            }
            Self::WorkgroupBarrier => Ok(()),
            Self::Gws {
                resource, source, ..
            } => {
                if let Some(src) = source {
                    write!(formatter, " v{src}")?;
                }
                if resource != 0 {
                    write!(formatter, " offset:{resource}")?;
                }
                formatter.write_str(" gds")
            }
            Self::OrderedCount { dst, src, offset } => {
                write!(formatter, " v{dst}, v{src} offset:{offset} gds")
            }
            Self::GlobalAddTid {
                data,
                saddr,
                offset,
                ..
            } => write!(
                formatter,
                " v{data}, s[{}:{}] offset:{offset}",
                saddr,
                u16::from(saddr) + 1
            ),
            Self::LocalAddTid { data, offset, .. } => write!(formatter, " v{data} offset:{offset}"),
            Self::WaitLgkm => formatter.write_str(" lgkmcnt(0)"),
            Self::WriteLaneB32 { dst, src, lane } => write!(formatter, " v{dst}, {src}, s{lane}"),
            Self::ReadFirstLaneB32 { dst, src } => write!(formatter, " s{dst}, v{src}"),
            Self::ReadLaneB32 { dst, src, lane } => write!(formatter, " s{dst}, v{src}, s{lane}"),
            Self::ImageSampleMemory {
                op,
                address,
                data,
                resource,
                sampler,
            } => {
                if op.is_gather() {
                    write!(formatter, " v[{data}:{}], ", u16::from(data) + 3)?;
                } else {
                    write!(formatter, " v{data}, ")?;
                }
                if op.address_words() == 1 {
                    write!(formatter, "v{address}")?;
                } else {
                    write!(
                        formatter,
                        "v[{address}:{}]",
                        u16::from(address) + u16::from(op.address_words()) - 1
                    )?;
                }
                write!(
                    formatter,
                    ", s[{resource}:{}], s[{sampler}:{}] dmask:0x1 dim:SQ_RSRC_IMG_{}",
                    u16::from(resource) + 7,
                    u16::from(sampler) + 3,
                    if op.is_gather() { "2D" } else { "1D" }
                )
            }
            Self::ImageGetLod {
                address,
                data,
                resource,
                sampler,
            } => write!(
                formatter,
                " v[{}:{}], v[{}:{}], s[{}:{}], s[{}:{}] dmask:0x3 dim:SQ_RSRC_IMG_2D",
                data,
                u16::from(data) + 1,
                address,
                u16::from(address) + 1,
                resource,
                u16::from(resource) + 7,
                sampler,
                u16::from(sampler) + 3
            ),
            Self::ScalarClock { dst, .. } => {
                write!(formatter, " s[{}:{}]", dst, u16::from(dst) + 1)
            }
            Self::ImageBvh {
                wide,
                address,
                data,
                resource,
            } => write!(
                formatter,
                " v[{}:{}], v[{}:{}], s[{}:{}]",
                data,
                u16::from(data) + 3,
                address,
                u16::from(address) + if wide { 11 } else { 10 },
                resource,
                u16::from(resource) + 3
            ),
            Self::ImageMemory {
                op,
                address,
                data,
                resource,
                dmask,
                returning,
            } => {
                let words = if op.opcode() == 14 {
                    dmask.count_ones() as u8
                } else {
                    op.data_words()
                };
                if words == 1 {
                    write!(formatter, " v{data}")?;
                } else {
                    write!(
                        formatter,
                        " v[{data}:{}]",
                        u16::from(data) + u16::from(words) - 1
                    )?;
                }
                if op.has_mip() {
                    write!(formatter, ", v[{address}:{}]", u16::from(address) + 1)?;
                } else {
                    write!(formatter, ", v{address}")?;
                }
                write!(
                    formatter,
                    ", s[{resource}:{}] dmask:0x{dmask:x} dim:SQ_RSRC_IMG_1D",
                    u16::from(resource) + 7
                )?;
                if op.opcode() != 14 {
                    write!(formatter, " unorm")?;
                }
                if returning {
                    write!(formatter, " glc")?;
                }
                Ok(())
            }
            Self::BufferMemory {
                op,
                address,
                data,
                resource,
                offset,
                returning,
            } => {
                if op.data_words() == 1 {
                    write!(formatter, " v{data}")?;
                } else {
                    write!(
                        formatter,
                        " v[{data}:{}]",
                        u16::from(data) + u16::from(op.data_words()) - 1
                    )?;
                }
                write!(
                    formatter,
                    ", v{address}, s[{resource}:{}], 0 offen",
                    u16::from(resource) + 3
                )?;
                if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                if returning {
                    write!(formatter, " glc")?;
                }
                Ok(())
            }
            Self::ScalarMemory {
                op,
                address,
                data,
                offset,
            } => {
                if op.words() == 1 {
                    write!(formatter, " s{data}")?;
                } else {
                    write!(
                        formatter,
                        " s[{data}:{}]",
                        u16::from(data) + u16::from(op.words()) - 1
                    )?;
                }
                write!(
                    formatter,
                    ", s[{address}:{}], ",
                    u16::from(address) + if op.is_buffer() { 3 } else { 1 }
                )?;
                if offset == 0 {
                    write!(formatter, "null")
                } else {
                    write!(formatter, "0x{offset:x}")
                }
            }
            Self::TypedBufferMemory {
                op,
                address,
                data,
                resource,
                offset,
                format,
            } => {
                if op.words() == 1 {
                    write!(formatter, " v{data}")?;
                } else {
                    write!(
                        formatter,
                        " v[{data}:{}]",
                        u16::from(data) + u16::from(op.words()) - 1
                    )?;
                }
                write!(
                    formatter,
                    ", v{address}, s[{resource}:{}], 0 format:",
                    u16::from(resource) + 3
                )?;
                let name = match format {
                    20 => Some("BUF_FMT_32_UINT"),
                    62 => Some("BUF_FMT_32_32_UINT"),
                    72 => Some("BUF_FMT_32_32_32_UINT"),
                    75 => Some("BUF_FMT_32_32_32_32_UINT"),
                    _ => None,
                };
                if let Some(name) = name {
                    write!(formatter, "[{name}]")?;
                } else {
                    write!(formatter, "{format}")?;
                }
                write!(formatter, " offen")?;
                if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                Ok(())
            }
            Self::LocalMemory {
                op,
                address,
                data,
                data1,
                dst,
                offset,
            } => {
                if op.is_nop() {
                    return Ok(());
                }
                let regs = |r: u8, words: u8| {
                    if words == 1 {
                        format!("v{r}")
                    } else {
                        format!("v[{r}:{}]", u16::from(r) + u16::from(words) - 1)
                    }
                };
                if let Some(dst) = dst {
                    write!(formatter, " {},", regs(dst, op.result_words()))?;
                }
                write!(formatter, " v{address}")?;
                if op.is_write() {
                    write!(formatter, ", {}", regs(data, op.data_words()))?;
                }
                if op.uses_data1() {
                    write!(formatter, ", {}", regs(data1, op.words()))?;
                }
                if op.is_dual() {
                    if offset & 255 != 0 {
                        write!(formatter, " offset0:{}", offset & 255)?;
                    }
                    if offset >> 8 != 0 {
                        write!(formatter, " offset1:{}", offset >> 8)?;
                    }
                } else if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                Ok(())
            }
            Self::AtomicMemory {
                op,
                address,
                data,
                dst,
                offset,
            } => {
                let regs = |r: u8, w: u8| {
                    if w == 1 {
                        format!("v{r}")
                    } else {
                        format!("v[{r}:{}]", u16::from(r) + u16::from(w) - 1)
                    }
                };
                if let Some(dst) = dst {
                    write!(formatter, " {},", regs(dst, op.words()))?;
                }
                write!(
                    formatter,
                    " {}, {}",
                    regs(address, 2),
                    regs(data, op.data_words())
                )?;
                if op.space() == MemorySpace::Global {
                    write!(formatter, ", off")?;
                }
                if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                if dst.is_some() {
                    write!(formatter, " glc")?;
                }
                Ok(())
            }
            Self::Memory {
                op,
                address,
                data,
                offset,
            } => {
                let addr = if op.space() == MemorySpace::Scratch {
                    format!("v{address}")
                } else {
                    format!("v[{address}:{}]", u16::from(address) + 1)
                };
                let data = if op.words() == 1 {
                    format!("v{data}")
                } else {
                    format!("v[{data}:{}]", u16::from(data) + u16::from(op.words()) - 1)
                };
                if op.is_store() {
                    write!(formatter, " {addr}, {data}")?;
                } else {
                    write!(formatter, " {data}, {addr}")?;
                }
                if op.space() != MemorySpace::Flat {
                    write!(formatter, ", off")?;
                }
                if offset != 0 {
                    write!(formatter, " offset:{offset}")?;
                }
                Ok(())
            }
            Self::BufferLoadDword {
                data,
                index,
                resource,
            }
            | Self::BufferLoadNarrow {
                data,
                index,
                resource,
                ..
            }
            | Self::BufferStoreDword {
                data,
                index,
                resource,
            } => {
                let last = u16::from(resource) + 3;
                write!(
                    formatter,
                    " v{data}, v{index}, s[{resource}:{last}], 0 idxen"
                )
            }
            Self::WaitLoad => formatter.write_str(" vmcnt(0)"),
            Self::WaitStore | Self::WaitVmcnt => formatter.write_str(" null, 0"),
            Self::ScalarRelative { opcode, dst, src } => {
                if matches!(opcode, 47 | 49) {
                    write!(
                        formatter,
                        " s[{dst}:{}], s[{src}:{}]",
                        u16::from(dst) + 1,
                        u16::from(src) + 1
                    )
                } else {
                    write!(formatter, " s{dst}, s{src}")
                }
            }
            Self::VectorRelative { dst, src, .. } => write!(formatter, " v{dst}, v{src}"),
            Self::MoveB32 { dst, src } => write!(formatter, " v{dst}, {src}"),
            Self::AddNoCarryU32 { dst, src0, src1 }
            | Self::VectorAddF32 { dst, src0, src1 }
            | Self::VectorMulF32 { dst, src0, src1 } => {
                write!(formatter, " v{dst}, v{src0}, v{src1}")
            }
            Self::VectorLshlrevB32 { dst, src0, src1 }
            | Self::VectorLshrrevB32 { dst, src0, src1 }
            | Self::VectorAshrrevI32 { dst, src0, src1 }
            | Self::VectorAndB32 { dst, src0, src1 }
            | Self::VectorOrB32 { dst, src0, src1 }
            | Self::VectorXorB32 { dst, src0, src1 } => {
                write!(formatter, " v{dst}, {src0}, v{src1}")
            }
            Self::Mad64 {
                dst,
                src0,
                src1,
                src2,
                ..
            } => {
                write!(
                    formatter,
                    " v[{dst}:{}], vcc_lo, v{src0}, v{src1}, v[{src2}:{}]",
                    u16::from(dst) + 1,
                    u16::from(src2) + 1
                )
            }
            Self::MultiwordSad {
                opcode,
                dst,
                src0,
                src1,
                src2,
            } => {
                let last = if opcode == 373 { 3 } else { 1 };
                write!(
                    formatter,
                    " v[{dst}:{}], v[{src0}:{}], v{src1}, v[{src2}:{}]",
                    u16::from(dst) + last,
                    u16::from(src0) + 1,
                    u16::from(src2) + last
                )
            }
            Self::VectorDivision {
                opcode,
                dst,
                sources,
            } => {
                let pair = matches!(opcode, 366 | 368);
                let reg = |r: u8| {
                    if pair {
                        format!("v[{r}:{}]", u16::from(r) + 1)
                    } else {
                        format!("v{r}")
                    }
                };
                write!(formatter, " {}", reg(dst))?;
                if opcode <= 366 {
                    write!(formatter, ", vcc_lo")?;
                }
                for r in sources {
                    write!(formatter, ", {}", reg(r))?;
                }
                Ok(())
            }
            Self::VectorFp64 {
                opcode,
                dst,
                sources,
            } => {
                write!(formatter, " v[{dst}:{}]", u16::from(dst) + 1)?;
                for r in sources
                    .iter()
                    .take(if matches!(opcode, 332 | 352) { 3 } else { 2 })
                {
                    write!(formatter, ", v[{r}:{}]", u16::from(*r) + 1)?;
                }
                Ok(())
            }
            Self::VectorWide {
                opcode,
                dst,
                src0,
                src1,
                ..
            } => {
                let reg = |r: u8, pair: bool| {
                    if pair {
                        format!("v[{r}:{}]", u16::from(r) + 1)
                    } else {
                        format!("v{r}")
                    }
                };
                write!(
                    formatter,
                    " {}, {}",
                    reg(dst, wide_output_pair(opcode)),
                    reg(src0, wide_input_pair(opcode))
                )?;
                if matches!(opcode, 360 | 372) || opcode >= 767 {
                    write!(formatter, ", {}", reg(src1, !matches!(opcode, 360 | 372)))?;
                }
                Ok(())
            }
            Self::ScalarWide {
                op,
                dst,
                src0,
                src1,
            } => {
                let reg = |r: u8, pair: bool| {
                    if pair {
                        format!("s[{r}:{}]", r + 1)
                    } else {
                        format!("s{r}")
                    }
                };
                if !op.compares() {
                    write!(formatter, " {},", reg(dst, op.destination_pair()))?;
                }
                write!(formatter, " {}", reg(src0, op.first_pair()))?;
                if op.binary() {
                    write!(formatter, ", {}", reg(src1, op.second_pair()))?;
                }
                Ok(())
            }
            Self::ScalarBitSetB32 { dst, index, .. } => {
                write!(formatter, " {}, {index}", ScalarDestination(dst))
            }
            Self::ScalarBitCompareB32 { src, index, .. } => write!(formatter, " {src}, {index}"),
            Self::ScalarConditionalMoveImmediateI32 { dst, immediate } => {
                write!(formatter, " {}, {immediate}", ScalarDestination(dst))
            }
            Self::ScalarMoveB32 { dst, src }
            | Self::ScalarConditionalMoveB32 { dst, src }
            | Self::ScalarUnary { dst, src, .. } => {
                write!(formatter, " {}, {src}", ScalarDestination(dst))
            }
            Self::ScalarAlu {
                dst, src0, src1, ..
            } => write!(formatter, " {}, {src0}, {src1}", ScalarDestination(dst)),
            Self::ScalarCompare { src0, src1, .. } => write!(formatter, " {src0}, {src1}"),
            Self::VectorMask {
                op,
                dst,
                src0,
                src1,
                ..
            } => {
                if op.writes_vcc() {
                    write!(formatter, " v{dst}, vcc_lo, v{src0}, v{src1}")?;
                    if op.reads_vcc() {
                        write!(formatter, ", vcc_lo")
                    } else {
                        Ok(())
                    }
                } else {
                    write!(formatter, " v{dst}, v{src0}, v{src1}, vcc_lo")
                }
            }
            Self::ScalarMask { op, dst, src } => {
                if op.is_64() {
                    write!(formatter, " s[{}:{}], s[{}:{}]", dst, dst + 1, src, src + 1)
                } else {
                    write!(formatter, " s{dst}, s{src}")
                }
            }
            Self::VectorCompareTyped {
                op,
                src0: VectorSource::Register(src0),
                src1,
                ..
            } if op.is_pair() => {
                if !op.writes_exec() {
                    write!(formatter, " vcc_lo,")?;
                }
                write!(formatter, " v[{}:{}], ", src0, u16::from(src0) + 1)?;
                if op.src1_is_pair() {
                    write!(formatter, "v[{}:{}]", src1, u16::from(src1) + 1)
                } else {
                    write!(formatter, "v{src1}")
                }
            }
            Self::VectorCompareTyped { op, src0, src1, .. } if op.writes_exec() => {
                write!(formatter, " {src0}, v{src1}")
            }
            Self::VectorCompare { src0, src1, .. }
            | Self::VectorCompareTyped { src0, src1, .. } => {
                write!(formatter, " vcc_lo, {src0}, v{src1}")
            }
            Self::VectorProduct {
                dst, src0, src1, ..
            }
            | Self::VectorBinaryE64 {
                dst, src0, src1, ..
            }
            | Self::VectorBitBinary {
                dst, src0, src1, ..
            } => write!(formatter, " v{dst}, {src0}, {src1}"),
            Self::VectorTernary {
                op:
                    VectorTernaryOp::ByteToFloat { .. }
                    | VectorTernaryOp::FrexpExpI16F16 { .. }
                    | VectorTernaryOp::FloorF16 { .. }
                    | VectorTernaryOp::CeilF16 { .. }
                    | VectorTernaryOp::TruncF16 { .. }
                    | VectorTernaryOp::RoundEvenF16 { .. }
                    | VectorTernaryOp::CvtF32I32 { .. }
                    | VectorTernaryOp::CvtF32U32 { .. }
                    | VectorTernaryOp::CvtU32F32 { .. }
                    | VectorTernaryOp::CvtI32F32 { .. }
                    | VectorTernaryOp::CvtF16F32 { .. }
                    | VectorTernaryOp::CvtF32F16 { .. }
                    | VectorTernaryOp::FrexpExpI32F32 { .. }
                    | VectorTernaryOp::FrexpMantF32 { .. }
                    | VectorTernaryOp::CvtF16U16 { .. }
                    | VectorTernaryOp::CvtF16I16 { .. }
                    | VectorTernaryOp::CvtRpiI32F32 { .. }
                    | VectorTernaryOp::CvtU16F16 { .. }
                    | VectorTernaryOp::CvtI16F16 { .. }
                    | VectorTernaryOp::FrexpMantF16 { .. }
                    | VectorTernaryOp::OffsetF32I4 { .. }
                    | VectorTernaryOp::TruncF32 { .. }
                    | VectorTernaryOp::CeilF32 { .. }
                    | VectorTernaryOp::RoundEvenF32 { .. }
                    | VectorTernaryOp::FloorF32 { .. },
                dst,
                src0,
                ..
            } => write!(formatter, " v{dst}, {src0}"),
            Self::VectorTernary {
                op: VectorTernaryOp::Fused { opcode, .. },
                dst,
                src0,
                src1,
                src2,
            } => {
                write!(formatter, " v{dst}, {src0}, {src1}")?;
                if !matches!(opcode, 258 | 262 | 269 | 299 | 310 | 316 | 1015..=1018) {
                    write!(formatter, ", {src2}")?;
                }
                Ok(())
            }
            Self::VectorTernary {
                op: VectorTernaryOp::FloatMath { op, .. },
                dst,
                src0,
                src1,
                src2,
            } => {
                write!(formatter, " v{dst}, {src0}")?;
                if op.arity() >= 2 {
                    write!(formatter, ", {src1}")?;
                }
                if op.arity() == 3 {
                    write!(formatter, ", {src2}")?;
                }
                Ok(())
            }
            Self::VectorTernary {
                op:
                    VectorTernaryOp::FloatMinMax { three: false, .. }
                    | VectorTernaryOp::Halfword(_)
                    | VectorTernaryOp::PackU16
                    | VectorTernaryOp::PackI16,
                dst,
                src0,
                src1,
                ..
            } => write!(formatter, " v{dst}, {src0}, {src1}"),
            Self::VectorTernary {
                dst,
                src0,
                src1,
                src2,
                ..
            } => write!(formatter, " v{dst}, {src0}, {src1}, {src2}"),
            Self::VectorMadSad {
                clamp,
                dst,
                src0,
                src1,
                src2,
                ..
            } => write!(
                formatter,
                " v{dst}, {src0}, {src1}, {src2}{}",
                if clamp { " clamp" } else { "" }
            ),
            Self::VectorClampedE64 {
                dst, src0, src1, ..
            } => write!(formatter, " v{dst}, {src0}, {src1} clamp"),
            Self::VectorUnary { dst, src, .. } | Self::VectorUnaryE64 { dst, src, .. } => {
                write!(formatter, " v{dst}, {src}")
            }
            Self::VectorAlu {
                dst, src0, src1, ..
            } => {
                write!(formatter, " v{dst}, {src0}, v{src1}")
            }
            Self::Branch { target }
            | Self::BranchSccZero { target }
            | Self::BranchSccOne { target }
            | Self::BranchExecNonZero { target }
            | Self::BranchExecZero { target }
            | Self::BranchVccNonZero { target }
            | Self::BranchVccZero { target } => {
                write!(formatter, " -> 0x{target:04x}")
            }
            Self::Export {
                target,
                sources: [a, b, c, d],
                done,
            } => {
                match target {
                    ExportTarget::Position0 => write!(formatter, " pos0")?,
                    ExportTarget::Parameter0 => write!(formatter, " param0")?,
                    ExportTarget::RenderTarget(index) => write!(formatter, " mrt{index}")?,
                }
                write!(formatter, ", v{a}, v{b}, v{c}, v{d}")?;
                if done {
                    write!(formatter, " done")?;
                }
                if matches!(target, ExportTarget::RenderTarget(_)) {
                    write!(formatter, " vm")?;
                }
                Ok(())
            }
            Self::ParameterLoad {
                dst,
                selector,
                attribute,
                component,
                ..
            } => {
                let slot = ["p10", "p20", "p0"]
                    .get(usize::from(selector))
                    .ok_or(fmt::Error)?;
                let channel = ["x", "y", "z", "w"]
                    .get(usize::from(component))
                    .ok_or(fmt::Error)?;
                write!(formatter, " v{dst}, {slot}, attr{attribute}.{channel}")
            }
            Self::InterpolateHalf {
                dst,
                coordinate,
                source,
                attribute,
                component,
                high,
                ..
            } => {
                let channel = ["x", "y", "z", "w"]
                    .get(usize::from(component))
                    .ok_or(fmt::Error)?;
                write!(
                    formatter,
                    " v{dst}, v{coordinate}, attr{attribute}.{channel}"
                )?;
                if let Some(src) = source {
                    write!(formatter, ", v{src}")?;
                }
                if high {
                    formatter.write_str(" high")?;
                }
                Ok(())
            }
            Self::Interpolate {
                dst,
                coordinate,
                attribute,
                component,
                ..
            } => {
                let channel = ["x", "y", "z", "w"]
                    .get(usize::from(component))
                    .ok_or(fmt::Error)?;
                write!(
                    formatter,
                    " v{dst}, v{coordinate}, attr{attribute}.{channel}"
                )
            }
            Self::ImageSampleLz {
                dst,
                coord,
                resource,
                sampler,
            } => {
                let last_dst = dst + 3;
                let last_coord = coord + 1;
                let last_res = resource + 7;
                let last_samp = sampler + 3;
                write!(
                    formatter,
                    " v[{dst}:{last_dst}], v[{coord}:{last_coord}], s[{resource}:{last_res}], s[{sampler}:{last_samp}] dmask:0xf dim:SQ_RSRC_IMG_2D"
                )
            }
            Self::ImageSampleLzArray {
                dst,
                coord,
                resource,
                sampler,
            } => {
                let last_dst = dst + 3;
                let last_coord = coord + 2;
                let last_res = resource + 7;
                let last_samp = sampler + 3;
                write!(
                    formatter,
                    " v[{dst}:{last_dst}], v[{coord}:{last_coord}], s[{resource}:{last_res}], s[{sampler}:{last_samp}] dmask:0xf dim:SQ_RSRC_IMG_2D_ARRAY"
                )
            }
            Self::ImageStore2D {
                data,
                coord,
                resource,
                dmask,
            } => {
                let last_data = u16::from(data) + if dmask == 15 { 3 } else { 0 };
                let last_coord = u16::from(coord) + 1;
                let last_resource = u16::from(resource) + 7;
                write!(
                    formatter,
                    " v[{data}:{last_data}], v[{coord}:{last_coord}], s[{resource}:{last_resource}] dmask:0x{dmask:x} dim:SQ_RSRC_IMG_2D unorm"
                )
            }
            Self::EndProgram => Ok(()),
        }
    }
}

/// Canonical RDNA2 GDS wave synchronization opcodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GwsOp {
    ReleaseAll,
    Init,
    V,
    BulkRelease,
    P,
    Barrier,
}
impl GwsOp {
    pub const fn opcode(self) -> u8 {
        match self {
            Self::ReleaseAll => 24,
            Self::Init => 25,
            Self::V => 26,
            Self::BulkRelease => 27,
            Self::P => 28,
            Self::Barrier => 29,
        }
    }
    pub const fn has_source(self) -> bool {
        matches!(self, Self::Init | Self::BulkRelease | Self::Barrier)
    }
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::ReleaseAll => "ds_gws_sema_release_all",
            Self::Init => "ds_gws_init",
            Self::V => "ds_gws_sema_v",
            Self::BulkRelease => "ds_gws_sema_br",
            Self::P => "ds_gws_sema_p",
            Self::Barrier => "ds_gws_barrier",
        }
    }
}

/// Distinct operand sources for the three half-parameter interpolation stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HalfInterpolationOp {
    FirstLds,
    FirstVgpr,
    Second,
}
impl HalfInterpolationOp {
    pub const fn opcode(self) -> u16 {
        match self {
            Self::FirstLds => 834,
            Self::FirstVgpr => 835,
            Self::Second => 858,
        }
    }
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::FirstLds => "v_interp_p1ll_f16",
            Self::FirstVgpr => "v_interp_p1lv_f16",
            Self::Second => "v_interp_p2_f16",
        }
    }
}
