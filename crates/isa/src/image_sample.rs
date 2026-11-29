// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded 1D, A16=0 sample address layouts. Indices are relative to VADDR.
//! Primary layout evidence: LLVM IntrinsicsAMDGPU.td AMDGPUDimProfile,
//! and llvm.amdgcn.image.sample.g16.ll (GFX10 sample_d_1d).
//! https://github.com/llvm/llvm-project/blob/main/llvm/include/llvm/IR/IntrinsicsAMDGPU.td
//! https://github.com/llvm/llvm-project/blob/main/llvm/test/CodeGen/AMDGPU/llvm.amdgcn.image.sample.g16.ll
//! D/CD consume horizontal then vertical derivatives. G16 retains two words
//! in 1D, each gradient in its own low half. This API does not admit A16.
//! AMD RDNA2 guide 70648, sections 8.2.4-8.2.5, gives the ordinary
//! offset/bias/reference/gradient/body order and signed offset fields.
//! https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture
//! Opcode identities come from this repository's pinned public AMD ISA snapshot.

/// A selected sample opcode, independent of runtime descriptor/value admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImageSampleMemoryOp(u8);
impl ImageSampleMemoryOp {
    /// Select one of the fifty bounded encoding forms; legacy opcode 39 is separate.
    pub const fn from_opcode(opcode: u8) -> Option<Self> {
        match opcode {
            32..=38
            | 40..=63
            | 104..=111
            | 162
            | 163
            | 170
            | 171
            | 178
            | 179
            | 186
            | 187
            | 232..=234 => Some(Self(opcode)),
            _ => None,
        }
    }
    /// Full eight-bit opcode, including the high bit encoded at instruction bit zero.
    pub const fn opcode(self) -> u8 {
        self.0
    }
    /// Lowercase ISA mnemonic.
    pub const fn mnemonic(self) -> &'static str {
        match self.0 {
            32 => "image_sample",
            33 => "image_sample_cl",
            34 => "image_sample_d",
            35 => "image_sample_d_cl",
            36 => "image_sample_l",
            37 => "image_sample_b",
            38 => "image_sample_b_cl",
            40 => "image_sample_c",
            41 => "image_sample_c_cl",
            42 => "image_sample_c_d",
            43 => "image_sample_c_d_cl",
            44 => "image_sample_c_l",
            45 => "image_sample_c_b",
            46 => "image_sample_c_b_cl",
            47 => "image_sample_c_lz",
            48 => "image_sample_o",
            49 => "image_sample_cl_o",
            50 => "image_sample_d_o",
            51 => "image_sample_d_cl_o",
            52 => "image_sample_l_o",
            53 => "image_sample_b_o",
            54 => "image_sample_b_cl_o",
            55 => "image_sample_lz_o",
            56 => "image_sample_c_o",
            57 => "image_sample_c_cl_o",
            58 => "image_sample_c_d_o",
            59 => "image_sample_c_d_cl_o",
            60 => "image_sample_c_l_o",
            61 => "image_sample_c_b_o",
            62 => "image_sample_c_b_cl_o",
            63 => "image_sample_c_lz_o",
            104 => "image_sample_cd",
            105 => "image_sample_cd_cl",
            106 => "image_sample_c_cd",
            107 => "image_sample_c_cd_cl",
            108 => "image_sample_cd_o",
            109 => "image_sample_cd_cl_o",
            110 => "image_sample_c_cd_o",
            111 => "image_sample_c_cd_cl_o",
            162 => "image_sample_d_g16",
            163 => "image_sample_d_cl_g16",
            170 => "image_sample_c_d_g16",
            171 => "image_sample_c_d_cl_g16",
            178 => "image_sample_d_o_g16",
            179 => "image_sample_d_cl_o_g16",
            186 => "image_sample_c_d_o_g16",
            187 => "image_sample_c_d_cl_o_g16",
            232 => "image_sample_cd_g16",
            233 => "image_sample_cd_cl_g16",
            234 => "image_sample_c_cd_g16",
            _ => unreachable!(),
        }
    }
    /// Offset word, before bias/comparison/gradients, when present.
    pub const fn offset_index(self) -> Option<u8> {
        if self.has_offset() { Some(0) } else { None }
    }
    /// True for the packed signed texel-offset variants.
    pub const fn has_offset(self) -> bool {
        matches!(self.0, 48..=63 | 108..=111 | 178 | 179 | 186 | 187)
    }
    /// True for depth-comparison variants (CD alone is not comparison).
    pub const fn is_comparison(self) -> bool {
        matches!(self.0, 40..=47 | 56..=63 | 106 | 107 | 110 | 111 | 170 | 171 | 186 | 187 | 234)
    }
    const fn has_bias(self) -> bool {
        matches!(self.0, 37 | 38 | 45 | 46 | 53 | 54 | 61 | 62)
    }
    const fn has_gradients(self) -> bool {
        matches!(self.0, 34 | 35 | 42 | 43 | 50 | 51 | 58 | 59 | 104..=111 | 162 | 163 | 170 | 171 | 178 | 179 | 186 | 187 | 232..=234)
    }
    const fn has_lod_or_clamp(self) -> bool {
        matches!(
            self.0,
            33 | 35
                | 36
                | 38
                | 41
                | 43
                | 44
                | 46
                | 49
                | 51
                | 52
                | 54
                | 57
                | 59
                | 60
                | 62
                | 105
                | 107
                | 109
                | 111
                | 163
                | 171
                | 179
                | 187
                | 233
        )
    }
    /// Full-width comparison reference, after offset and bias when present.
    pub const fn comparison_index(self) -> Option<u8> {
        if self.is_comparison() {
            Some(self.has_offset() as u8 + self.has_bias() as u8)
        } else {
            None
        }
    }
    /// Full-width normalized coordinate, after extras and derivative words.
    pub const fn coordinate_index(self) -> u8 {
        self.has_offset() as u8
            + self.has_bias() as u8
            + self.is_comparison() as u8
            + 2 * self.has_gradients() as u8
    }
    /// Consumed contiguous VGPR words, including a trailing LOD/clamp if present.
    pub const fn address_words(self) -> u8 {
        self.coordinate_index() + 1 + self.has_lod_or_clamp() as u8
    }
}
