// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded FLAT/GLOBAL/SCRATCH identities from public AMD RDNA2 guide 70648,
//! sections 12.18 and 13.8, checked against AMD's public machine-readable ISA.
//! Address apertures, alignment, waits and register readiness belong to callers.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemorySpace {
    Flat,
    Global,
    Scratch,
}

/// Validated identity: exactly 22 FLAT, 22 GLOBAL and 22 SCRATCH forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryOp {
    space: MemorySpace,
    opcode: u8,
}
impl MemoryOp {
    pub const fn from_opcode(space: MemorySpace, opcode: u8) -> Option<Self> {
        let supported = match space {
            MemorySpace::Flat | MemorySpace::Global => matches!(opcode, 8..=15 | 24..=37),
            MemorySpace::Scratch => matches!(opcode, 8..=15 | 24..=37),
        };
        if supported {
            Some(Self { space, opcode })
        } else {
            None
        }
    }
    pub const fn space(self) -> MemorySpace {
        self.space
    }
    pub const fn opcode(self) -> u8 {
        self.opcode
    }
    pub const fn is_store(self) -> bool {
        matches!(self.opcode, 24..=31)
    }
    /// Number of VGPR words transferred or accessed, including a retained D16 word.
    pub const fn words(self) -> u8 {
        match self.opcode {
            13 | 29 => 2,
            14 | 30 => 4,
            15 | 31 => 3,
            _ => 1,
        }
    }
    /// Number of bytes accessed in memory (not the VGPR span).
    pub const fn bytes(self) -> u8 {
        match self.opcode {
            8 | 9 | 24 | 25 | 32..=35 => 1,
            10 | 11 | 26 | 27 | 36 | 37 => 2,
            _ => self.words() * 4,
        }
    }
    /// D16 loads retain the opposite destination half; D16 stores select its high half.
    pub const fn is_d16(self) -> bool {
        matches!(self.opcode, 25 | 27 | 32..=37)
    }
    pub const fn high_half(self) -> bool {
        matches!(self.opcode, 25 | 27 | 33 | 35 | 37)
    }
    /// Sign extension applies to the loaded 32-bit value or selected 16-bit half.
    pub const fn signed(self) -> bool {
        matches!(self.opcode, 9 | 11 | 34 | 35)
    }
    pub const fn mnemonic(self) -> &'static str {
        match (self.space, self.opcode) {
            (MemorySpace::Global, 8) => "global_load_ubyte",
            (MemorySpace::Global, 9) => "global_load_sbyte",
            (MemorySpace::Global, 10) => "global_load_ushort",
            (MemorySpace::Global, 11) => "global_load_sshort",
            (MemorySpace::Global, 12) => "global_load_dword",
            (MemorySpace::Global, 13) => "global_load_dwordx2",
            (MemorySpace::Global, 14) => "global_load_dwordx4",
            (MemorySpace::Global, 15) => "global_load_dwordx3",
            (MemorySpace::Global, 24) => "global_store_byte",
            (MemorySpace::Global, 25) => "global_store_byte_d16_hi",
            (MemorySpace::Global, 26) => "global_store_short",
            (MemorySpace::Global, 27) => "global_store_short_d16_hi",
            (MemorySpace::Global, 28) => "global_store_dword",
            (MemorySpace::Global, 29) => "global_store_dwordx2",
            (MemorySpace::Global, 30) => "global_store_dwordx4",
            (MemorySpace::Global, 31) => "global_store_dwordx3",
            (MemorySpace::Global, 32) => "global_load_ubyte_d16",
            (MemorySpace::Global, 33) => "global_load_ubyte_d16_hi",
            (MemorySpace::Global, 34) => "global_load_sbyte_d16",
            (MemorySpace::Global, 35) => "global_load_sbyte_d16_hi",
            (MemorySpace::Global, 36) => "global_load_short_d16",
            (MemorySpace::Global, 37) => "global_load_short_d16_hi",
            (MemorySpace::Flat, 8) => "flat_load_ubyte",
            (MemorySpace::Flat, 9) => "flat_load_sbyte",
            (MemorySpace::Flat, 10) => "flat_load_ushort",
            (MemorySpace::Flat, 11) => "flat_load_sshort",
            (MemorySpace::Flat, 12) => "flat_load_dword",
            (MemorySpace::Flat, 13) => "flat_load_dwordx2",
            (MemorySpace::Flat, 14) => "flat_load_dwordx4",
            (MemorySpace::Flat, 15) => "flat_load_dwordx3",
            (MemorySpace::Flat, 24) => "flat_store_byte",
            (MemorySpace::Flat, 25) => "flat_store_byte_d16_hi",
            (MemorySpace::Flat, 26) => "flat_store_short",
            (MemorySpace::Flat, 27) => "flat_store_short_d16_hi",
            (MemorySpace::Flat, 28) => "flat_store_dword",
            (MemorySpace::Flat, 29) => "flat_store_dwordx2",
            (MemorySpace::Flat, 30) => "flat_store_dwordx4",
            (MemorySpace::Flat, 31) => "flat_store_dwordx3",
            (MemorySpace::Flat, 32) => "flat_load_ubyte_d16",
            (MemorySpace::Flat, 33) => "flat_load_ubyte_d16_hi",
            (MemorySpace::Flat, 34) => "flat_load_sbyte_d16",
            (MemorySpace::Flat, 35) => "flat_load_sbyte_d16_hi",
            (MemorySpace::Flat, 36) => "flat_load_short_d16",
            (MemorySpace::Flat, 37) => "flat_load_short_d16_hi",
            (MemorySpace::Scratch, 8) => "scratch_load_ubyte",
            (MemorySpace::Scratch, 9) => "scratch_load_sbyte",
            (MemorySpace::Scratch, 10) => "scratch_load_ushort",
            (MemorySpace::Scratch, 11) => "scratch_load_sshort",
            (MemorySpace::Scratch, 12) => "scratch_load_dword",
            (MemorySpace::Scratch, 13) => "scratch_load_dwordx2",
            (MemorySpace::Scratch, 14) => "scratch_load_dwordx4",
            (MemorySpace::Scratch, 15) => "scratch_load_dwordx3",
            (MemorySpace::Scratch, 24) => "scratch_store_byte",
            (MemorySpace::Scratch, 25) => "scratch_store_byte_d16_hi",
            (MemorySpace::Scratch, 26) => "scratch_store_short",
            (MemorySpace::Scratch, 27) => "scratch_store_short_d16_hi",
            (MemorySpace::Scratch, 28) => "scratch_store_dword",
            (MemorySpace::Scratch, 29) => "scratch_store_dwordx2",
            (MemorySpace::Scratch, 30) => "scratch_store_dwordx4",
            (MemorySpace::Scratch, 31) => "scratch_store_dwordx3",
            (MemorySpace::Scratch, 32) => "scratch_load_ubyte_d16",
            (MemorySpace::Scratch, 33) => "scratch_load_ubyte_d16_hi",
            (MemorySpace::Scratch, 34) => "scratch_load_sbyte_d16",
            (MemorySpace::Scratch, 35) => "scratch_load_sbyte_d16_hi",
            (MemorySpace::Scratch, 36) => "scratch_load_short_d16",
            (MemorySpace::Scratch, 37) => "scratch_load_short_d16_hi",
            _ => unreachable!(),
        }
    }
}

/// Validated atomic identity; GLC return selection belongs to the instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtomicMemoryOp {
    space: MemorySpace,
    opcode: u8,
}
impl AtomicMemoryOp {
    pub const fn from_opcode(space: MemorySpace, opcode: u8) -> Option<Self> {
        if matches!(space, MemorySpace::Flat | MemorySpace::Global)
            && (matches!(opcode,48..=51 | 53..=64 | 80..=83 | 85..=96)
                || (matches!(space, MemorySpace::Global) && opcode == 52))
        {
            Some(Self { space, opcode })
        } else {
            None
        }
    }
    pub const fn space(self) -> MemorySpace {
        self.space
    }
    pub const fn opcode(self) -> u8 {
        self.opcode
    }
    pub const fn words(self) -> u8 {
        if self.opcode >= 80 { 2 } else { 1 }
    }
    pub const fn data_words(self) -> u8 {
        if matches!(self.opcode, 49 | 62 | 81 | 94) {
            self.words() * 2
        } else {
            self.words()
        }
    }
    pub const fn mnemonic(self) -> &'static str {
        match (self.space, self.opcode) {
            (MemorySpace::Flat, 48) => "flat_atomic_swap",
            (MemorySpace::Flat, 49) => "flat_atomic_cmpswap",
            (MemorySpace::Flat, 50) => "flat_atomic_add",
            (MemorySpace::Flat, 51) => "flat_atomic_sub",
            (MemorySpace::Flat, 53) => "flat_atomic_smin",
            (MemorySpace::Flat, 54) => "flat_atomic_umin",
            (MemorySpace::Flat, 55) => "flat_atomic_smax",
            (MemorySpace::Flat, 56) => "flat_atomic_umax",
            (MemorySpace::Flat, 57) => "flat_atomic_and",
            (MemorySpace::Flat, 58) => "flat_atomic_or",
            (MemorySpace::Flat, 59) => "flat_atomic_xor",
            (MemorySpace::Flat, 60) => "flat_atomic_inc",
            (MemorySpace::Flat, 61) => "flat_atomic_dec",
            (MemorySpace::Flat, 80) => "flat_atomic_swap_x2",
            (MemorySpace::Flat, 81) => "flat_atomic_cmpswap_x2",
            (MemorySpace::Flat, 82) => "flat_atomic_add_x2",
            (MemorySpace::Flat, 83) => "flat_atomic_sub_x2",
            (MemorySpace::Flat, 85) => "flat_atomic_smin_x2",
            (MemorySpace::Flat, 86) => "flat_atomic_umin_x2",
            (MemorySpace::Flat, 87) => "flat_atomic_smax_x2",
            (MemorySpace::Flat, 88) => "flat_atomic_umax_x2",
            (MemorySpace::Flat, 89) => "flat_atomic_and_x2",
            (MemorySpace::Flat, 90) => "flat_atomic_or_x2",
            (MemorySpace::Flat, 91) => "flat_atomic_xor_x2",
            (MemorySpace::Flat, 92) => "flat_atomic_inc_x2",
            (MemorySpace::Flat, 93) => "flat_atomic_dec_x2",
            (MemorySpace::Global, 48) => "global_atomic_swap",
            (MemorySpace::Global, 49) => "global_atomic_cmpswap",
            (MemorySpace::Global, 50) => "global_atomic_add",
            (MemorySpace::Global, 51) => "global_atomic_sub",
            (MemorySpace::Global, 52) => "global_atomic_csub",
            (MemorySpace::Global, 53) => "global_atomic_smin",
            (MemorySpace::Global, 54) => "global_atomic_umin",
            (MemorySpace::Global, 55) => "global_atomic_smax",
            (MemorySpace::Global, 56) => "global_atomic_umax",
            (MemorySpace::Global, 57) => "global_atomic_and",
            (MemorySpace::Global, 58) => "global_atomic_or",
            (MemorySpace::Global, 59) => "global_atomic_xor",
            (MemorySpace::Global, 60) => "global_atomic_inc",
            (MemorySpace::Global, 61) => "global_atomic_dec",
            (MemorySpace::Global, 80) => "global_atomic_swap_x2",
            (MemorySpace::Global, 81) => "global_atomic_cmpswap_x2",
            (MemorySpace::Global, 82) => "global_atomic_add_x2",
            (MemorySpace::Global, 83) => "global_atomic_sub_x2",
            (MemorySpace::Global, 85) => "global_atomic_smin_x2",
            (MemorySpace::Global, 86) => "global_atomic_umin_x2",
            (MemorySpace::Global, 87) => "global_atomic_smax_x2",
            (MemorySpace::Global, 88) => "global_atomic_umax_x2",
            (MemorySpace::Global, 89) => "global_atomic_and_x2",
            (MemorySpace::Global, 90) => "global_atomic_or_x2",
            (MemorySpace::Global, 91) => "global_atomic_xor_x2",
            (MemorySpace::Global, 92) => "global_atomic_inc_x2",
            (MemorySpace::Global, 93) => "global_atomic_dec_x2",
            (MemorySpace::Global, 62) => "global_atomic_fcmpswap",
            (MemorySpace::Global, 63) => "global_atomic_fmin",
            (MemorySpace::Global, 64) => "global_atomic_fmax",
            (MemorySpace::Global, 94) => "global_atomic_fcmpswap_x2",
            (MemorySpace::Global, 95) => "global_atomic_fmin_x2",
            (MemorySpace::Global, 96) => "global_atomic_fmax_x2",
            (MemorySpace::Flat, 62) => "flat_atomic_fcmpswap",
            (MemorySpace::Flat, 63) => "flat_atomic_fmin",
            (MemorySpace::Flat, 64) => "flat_atomic_fmax",
            (MemorySpace::Flat, 94) => "flat_atomic_fcmpswap_x2",
            (MemorySpace::Flat, 95) => "flat_atomic_fmin_x2",
            (MemorySpace::Flat, 96) => "flat_atomic_fmax_x2",
            _ => unreachable!(),
        }
    }
}

/// Validated identity for bounded LDS forms. Addressing and waits are caller policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalMemoryOp {
    opcode: u8,
}
impl LocalMemoryOp {
    pub const fn from_opcode(opcode: u8) -> Option<Self> {
        if matches!(opcode, 0..=21 | 30..=52 | 54..=60 | 64..=83 | 85 | 96..=115 | 118..=120 | 160..=167 | 222..=223 | 254..=255)
        {
            Some(Self { opcode })
        } else {
            None
        }
    }
    pub const fn opcode(self) -> u8 {
        self.opcode
    }
    /// Bytes accessed at each address, not the combined width of dual operations.
    pub const fn bytes(self) -> u8 {
        match self.opcode {
            20 => 0,
            85 => 4,
            30 | 57 | 58 | 160 | 162..=165 => 1,
            31 | 59 | 60 | 161 | 166 | 167 => 2,
            64..=120 => 8,
            222 | 254 => 12,
            223 | 255 => 16,
            _ => 4,
        }
    }
    /// VGPR words per element, including one word for narrow/D16 operands.
    pub const fn words(self) -> u8 {
        self.bytes().div_ceil(4)
    }
    /// DATA0 span only. DATA1, if present, has a separate `words()` span.
    pub const fn data_words(self) -> u8 {
        if self.is_read() { 0 } else { self.words() }
    }
    /// Total returned VGPR span, concatenating both elements of dual returns.
    pub const fn result_words(self) -> u8 {
        if !self.returns() {
            0
        } else if self.is_dual() {
            self.words() * 2
        } else {
            self.words()
        }
    }
    /// Pure DS reads; read-modify-write atomics are classified as writes.
    pub const fn is_read(self) -> bool {
        matches!(self.opcode, 54..=60 | 118..=120 | 162..=167 | 254 | 255)
    }
    pub const fn is_write(self) -> bool {
        !self.is_read() && !self.is_nop()
    }
    pub const fn returns(self) -> bool {
        matches!(self.opcode, 32..=52 | 54..=60 | 85 | 96..=115 | 118..=120 | 162..=167 | 254 | 255)
    }
    pub const fn uses_data1(self) -> bool {
        matches!(
            self.opcode,
            12 | 14..=17 | 44 | 46..=49 | 52 | 76 | 78..=81 | 108 | 110..=113
        )
    }
    pub const fn is_dual(self) -> bool {
        matches!(
            self.opcode,
            14 | 15 | 46 | 47 | 55 | 56 | 78 | 79 | 110 | 111 | 119 | 120
        )
    }
    pub const fn is_nop(self) -> bool {
        self.opcode == 20
    }
    pub const fn is_stride64(self) -> bool {
        matches!(self.opcode, 15 | 47 | 56 | 79 | 111 | 120)
    }
    pub const fn is_d16(self) -> bool {
        matches!(self.opcode, 160..=167)
    }
    pub const fn high_half(self) -> bool {
        matches!(self.opcode, 160 | 161 | 163 | 165 | 167)
    }
    /// Sign extension of narrow reads, not signed atomic comparison selection.
    pub const fn signed(self) -> bool {
        matches!(self.opcode, 57 | 59 | 164 | 165)
    }
    pub const fn mnemonic(self) -> &'static str {
        match self.opcode {
            15 => "ds_write2st64_b32",
            47 => "ds_wrxchg2st64_rtn_b32",
            52 => "ds_wrap_rtn_b32",
            56 => "ds_read2st64_b32",
            79 => "ds_write2st64_b64",
            111 => "ds_wrxchg2st64_rtn_b64",
            120 => "ds_read2st64_b64",
            222 => "ds_write_b96",
            223 => "ds_write_b128",
            254 => "ds_read_b96",
            255 => "ds_read_b128",
            20 => "ds_nop",
            0 => "ds_add_u32",
            1 => "ds_sub_u32",
            2 => "ds_rsub_u32",
            3 => "ds_inc_u32",
            4 => "ds_dec_u32",
            5 => "ds_min_i32",
            6 => "ds_max_i32",
            7 => "ds_min_u32",
            8 => "ds_max_u32",
            9 => "ds_and_b32",
            10 => "ds_or_b32",
            11 => "ds_xor_b32",
            12 => "ds_mskor_b32",
            13 => "ds_write_b32",
            32 => "ds_add_rtn_u32",
            33 => "ds_sub_rtn_u32",
            34 => "ds_rsub_rtn_u32",
            35 => "ds_inc_rtn_u32",
            36 => "ds_dec_rtn_u32",
            37 => "ds_min_rtn_i32",
            38 => "ds_max_rtn_i32",
            39 => "ds_min_rtn_u32",
            40 => "ds_max_rtn_u32",
            41 => "ds_and_rtn_b32",
            42 => "ds_or_rtn_b32",
            43 => "ds_xor_rtn_b32",
            44 => "ds_mskor_rtn_b32",
            54 => "ds_read_b32",
            57 => "ds_read_i8",
            58 => "ds_read_u8",
            59 => "ds_read_i16",
            60 => "ds_read_u16",
            14 => "ds_write2_b32",
            16 => "ds_cmpst_b32",
            30 => "ds_write_b8",
            31 => "ds_write_b16",
            45 => "ds_wrxchg_rtn_b32",
            46 => "ds_wrxchg2_rtn_b32",
            48 => "ds_cmpst_rtn_b32",
            55 => "ds_read2_b32",
            64 => "ds_add_u64",
            65 => "ds_sub_u64",
            66 => "ds_rsub_u64",
            67 => "ds_inc_u64",
            68 => "ds_dec_u64",
            69 => "ds_min_i64",
            70 => "ds_max_i64",
            71 => "ds_min_u64",
            72 => "ds_max_u64",
            73 => "ds_and_b64",
            74 => "ds_or_b64",
            75 => "ds_xor_b64",
            76 => "ds_mskor_b64",
            77 => "ds_write_b64",
            78 => "ds_write2_b64",
            80 => "ds_cmpst_b64",
            96 => "ds_add_rtn_u64",
            97 => "ds_sub_rtn_u64",
            98 => "ds_rsub_rtn_u64",
            99 => "ds_inc_rtn_u64",
            100 => "ds_dec_rtn_u64",
            101 => "ds_min_rtn_i64",
            102 => "ds_max_rtn_i64",
            103 => "ds_min_rtn_u64",
            104 => "ds_max_rtn_u64",
            105 => "ds_and_rtn_b64",
            106 => "ds_or_rtn_b64",
            107 => "ds_xor_rtn_b64",
            108 => "ds_mskor_rtn_b64",
            109 => "ds_wrxchg_rtn_b64",
            110 => "ds_wrxchg2_rtn_b64",
            112 => "ds_cmpst_rtn_b64",
            118 => "ds_read_b64",
            119 => "ds_read2_b64",
            160 => "ds_write_b8_d16_hi",
            161 => "ds_write_b16_d16_hi",
            162 => "ds_read_u8_d16",
            163 => "ds_read_u8_d16_hi",
            164 => "ds_read_i8_d16",
            165 => "ds_read_i8_d16_hi",
            166 => "ds_read_u16_d16",
            167 => "ds_read_u16_d16_hi",
            17 => "ds_cmpst_f32",
            18 => "ds_min_f32",
            19 => "ds_max_f32",
            21 => "ds_add_f32",
            49 => "ds_cmpst_rtn_f32",
            50 => "ds_min_rtn_f32",
            51 => "ds_max_rtn_f32",
            81 => "ds_cmpst_f64",
            82 => "ds_min_f64",
            83 => "ds_max_f64",
            85 => "ds_add_rtn_f32",
            113 => "ds_cmpst_rtn_f64",
            114 => "ds_min_rtn_f64",
            115 => "ds_max_rtn_f64",
            _ => unreachable!(),
        }
    }
}

/// Validated identity for bounded OFFEN MUBUF forms. Descriptor and frame
/// admission belong to callers; the six legacy IDXEN forms remain separate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferMemoryOp {
    opcode: u8,
}
impl BufferMemoryOp {
    pub const fn from_opcode(opcode: u8) -> Option<Self> {
        if matches!(opcode, 0..=15 | 24..=39 | 48..=64 | 80..=83 | 85..=96 | 128..=135) {
            Some(Self { opcode })
        } else {
            None
        }
    }
    pub const fn opcode(self) -> u8 {
        self.opcode
    }
    pub const fn is_formatted(self) -> bool {
        self.opcode < 8 || matches!(self.opcode, 38 | 39 | 128..=135)
    }
    pub const fn is_atomic(self) -> bool {
        matches!(self.opcode, 48..=64 | 80..=96)
    }
    pub const fn is_store(self) -> bool {
        matches!(self.opcode, 4..=7 | 24..=31 | 39 | 132..=135)
    }
    pub const fn is_load(self) -> bool {
        !self.is_store() && !self.is_atomic()
    }
    /// Transfer/result words. Formatted widths assume the matched UINT32 descriptor.
    pub const fn words(self) -> u8 {
        match self.opcode {
            0..=7 => self.opcode % 4 + 1,
            128..=135 => (self.opcode % 4 + 1).div_ceil(2),
            13 | 29 | 80..=96 => 2,
            14 | 30 => 4,
            15 | 31 => 3,
            _ => 1,
        }
    }
    /// Complete encoded VDATA span, including both compare-and-swap inputs.
    pub const fn data_words(self) -> u8 {
        if matches!(self.opcode, 49 | 62 | 81 | 94) {
            self.words() * 2
        } else {
            self.words()
        }
    }
    /// Access size for raw forms or matched-width UINT32 formatted descriptors.
    /// Formatted D16 register packing does not determine the memory format width.
    pub const fn bytes(self) -> u8 {
        match self.opcode {
            38 | 39 => 4,
            128..=135 => (self.opcode % 4 + 1) * 4,
            8 | 9 | 24 | 25 | 32..=35 => 1,
            10 | 11 | 26 | 27 | 36 | 37 => 2,
            _ => self.words() * 4,
        }
    }
    pub const fn is_d16(self) -> bool {
        matches!(self.opcode, 25 | 27 | 32..=39 | 128..=135)
    }
    pub const fn high_half(self) -> bool {
        matches!(self.opcode, 25 | 27 | 33 | 35 | 37 | 38 | 39)
    }
    pub const fn signed(self) -> bool {
        matches!(self.opcode, 9 | 11 | 34 | 35)
    }
    pub const fn mnemonic(self) -> &'static str {
        match self.opcode {
            38 => "buffer_load_format_d16_hi_x",
            39 => "buffer_store_format_d16_hi_x",
            52 => "buffer_atomic_csub",
            128 => "buffer_load_format_d16_x",
            129 => "buffer_load_format_d16_xy",
            130 => "buffer_load_format_d16_xyz",
            131 => "buffer_load_format_d16_xyzw",
            132 => "buffer_store_format_d16_x",
            133 => "buffer_store_format_d16_xy",
            134 => "buffer_store_format_d16_xyz",
            135 => "buffer_store_format_d16_xyzw",
            0 => "buffer_load_format_x",
            1 => "buffer_load_format_xy",
            2 => "buffer_load_format_xyz",
            3 => "buffer_load_format_xyzw",
            4 => "buffer_store_format_x",
            5 => "buffer_store_format_xy",
            6 => "buffer_store_format_xyz",
            7 => "buffer_store_format_xyzw",
            8 => "buffer_load_ubyte",
            9 => "buffer_load_sbyte",
            10 => "buffer_load_ushort",
            11 => "buffer_load_sshort",
            12 => "buffer_load_dword",
            13 => "buffer_load_dwordx2",
            14 => "buffer_load_dwordx4",
            15 => "buffer_load_dwordx3",
            24 => "buffer_store_byte",
            25 => "buffer_store_byte_d16_hi",
            26 => "buffer_store_short",
            27 => "buffer_store_short_d16_hi",
            28 => "buffer_store_dword",
            29 => "buffer_store_dwordx2",
            30 => "buffer_store_dwordx4",
            31 => "buffer_store_dwordx3",
            32 => "buffer_load_ubyte_d16",
            33 => "buffer_load_ubyte_d16_hi",
            34 => "buffer_load_sbyte_d16",
            35 => "buffer_load_sbyte_d16_hi",
            36 => "buffer_load_short_d16",
            37 => "buffer_load_short_d16_hi",
            48 => "buffer_atomic_swap",
            49 => "buffer_atomic_cmpswap",
            50 => "buffer_atomic_add",
            51 => "buffer_atomic_sub",
            53 => "buffer_atomic_smin",
            54 => "buffer_atomic_umin",
            55 => "buffer_atomic_smax",
            56 => "buffer_atomic_umax",
            57 => "buffer_atomic_and",
            58 => "buffer_atomic_or",
            59 => "buffer_atomic_xor",
            60 => "buffer_atomic_inc",
            61 => "buffer_atomic_dec",
            80 => "buffer_atomic_swap_x2",
            81 => "buffer_atomic_cmpswap_x2",
            82 => "buffer_atomic_add_x2",
            83 => "buffer_atomic_sub_x2",
            85 => "buffer_atomic_smin_x2",
            86 => "buffer_atomic_umin_x2",
            87 => "buffer_atomic_smax_x2",
            88 => "buffer_atomic_umax_x2",
            89 => "buffer_atomic_and_x2",
            90 => "buffer_atomic_or_x2",
            91 => "buffer_atomic_xor_x2",
            92 => "buffer_atomic_inc_x2",
            93 => "buffer_atomic_dec_x2",
            62 => "buffer_atomic_fcmpswap",
            63 => "buffer_atomic_fmin",
            64 => "buffer_atomic_fmax",
            94 => "buffer_atomic_fcmpswap_x2",
            95 => "buffer_atomic_fmin_x2",
            96 => "buffer_atomic_fmax_x2",
            _ => unreachable!(),
        }
    }
}

/// Validated 1D image identity. Descriptor formats and memory bounds are caller policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageMemoryOp {
    opcode: u8,
}
impl ImageMemoryOp {
    pub const fn from_opcode(opcode: u8) -> Option<Self> {
        if matches!(opcode, 0..=5 | 9..=11 | 14..=18 | 20..=31) {
            Some(Self { opcode })
        } else {
            None
        }
    }
    pub const fn opcode(self) -> u8 {
        self.opcode
    }
    pub const fn is_atomic(self) -> bool {
        self.opcode >= 15
    }
    pub const fn is_store(self) -> bool {
        matches!(self.opcode, 9..=11)
    }
    /// Coordinate followed by a mip level; GET_RESINFO instead takes only a mip level.
    pub const fn has_mip(self) -> bool {
        matches!(self.opcode, 1 | 4 | 5 | 9 | 11)
    }
    /// Result words for mask 1 (CMPSWAP mask 3 also returns one word).
    /// GET_RESINFO's actual result span is the population count of DMASK.
    pub const fn words(self) -> u8 {
        1
    }
    /// VDATA source span, or destination span for a mask-1 load.
    pub const fn data_words(self) -> u8 {
        if matches!(self.opcode, 16 | 29) { 2 } else { 1 }
    }
    pub const fn mnemonic(self) -> &'static str {
        match self.opcode {
            0 => "image_load",
            1 => "image_load_mip",
            2 => "image_load_pck",
            3 => "image_load_pck_sgn",
            4 => "image_load_mip_pck",
            5 => "image_load_mip_pck_sgn",
            10 => "image_store_pck",
            11 => "image_store_mip_pck",
            9 => "image_store_mip",
            14 => "image_get_resinfo",
            15 => "image_atomic_swap",
            16 => "image_atomic_cmpswap",
            17 => "image_atomic_add",
            18 => "image_atomic_sub",
            20 => "image_atomic_smin",
            21 => "image_atomic_umin",
            22 => "image_atomic_smax",
            23 => "image_atomic_umax",
            24 => "image_atomic_and",
            25 => "image_atomic_or",
            26 => "image_atomic_xor",
            27 => "image_atomic_inc",
            28 => "image_atomic_dec",
            29 => "image_atomic_fcmpswap",
            30 => "image_atomic_fmin",
            31 => "image_atomic_fmax",
            _ => unreachable!(),
        }
    }
}

/// Validated typed-buffer identity; FORMAT determines the memory element width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypedBufferMemoryOp {
    opcode: u8,
}
impl TypedBufferMemoryOp {
    pub const fn from_opcode(opcode: u8) -> Option<Self> {
        if opcode < 16 {
            Some(Self { opcode })
        } else {
            None
        }
    }
    pub const fn opcode(self) -> u8 {
        self.opcode
    }
    pub const fn components(self) -> u8 {
        self.opcode % 4 + 1
    }
    pub const fn is_d16(self) -> bool {
        self.opcode >= 8
    }
    pub const fn is_store(self) -> bool {
        self.opcode & 4 != 0
    }
    pub const fn is_load(self) -> bool {
        !self.is_store()
    }
    /// Encoded VGPR span, independent of the resource format.
    pub const fn words(self) -> u8 {
        if self.is_d16() {
            self.components().div_ceil(2)
        } else {
            self.components()
        }
    }
    pub const fn data_words(self) -> u8 {
        self.words()
    }
    pub const fn mnemonic(self) -> &'static str {
        match self.opcode {
            0 => "tbuffer_load_format_x",
            1 => "tbuffer_load_format_xy",
            2 => "tbuffer_load_format_xyz",
            3 => "tbuffer_load_format_xyzw",
            4 => "tbuffer_store_format_x",
            5 => "tbuffer_store_format_xy",
            6 => "tbuffer_store_format_xyz",
            7 => "tbuffer_store_format_xyzw",
            8 => "tbuffer_load_format_d16_x",
            9 => "tbuffer_load_format_d16_xy",
            10 => "tbuffer_load_format_d16_xyz",
            11 => "tbuffer_load_format_d16_xyzw",
            12 => "tbuffer_store_format_d16_x",
            13 => "tbuffer_store_format_d16_xy",
            14 => "tbuffer_store_format_d16_xyz",
            15 => "tbuffer_store_format_d16_xyzw",
            _ => unreachable!(),
        }
    }
}
/// Canonical scalar loads. Runtime source regions and SGPR readiness are caller policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalarMemoryOp {
    opcode: u8,
}
impl ScalarMemoryOp {
    pub const fn from_opcode(opcode: u8) -> Option<Self> {
        if matches!(opcode, 0..=4 | 8..=12) {
            Some(Self { opcode })
        } else {
            None
        }
    }
    pub const fn opcode(self) -> u8 {
        self.opcode
    }
    pub const fn is_buffer(self) -> bool {
        self.opcode >= 8
    }
    pub const fn words(self) -> u8 {
        1 << (self.opcode & 7)
    }
    pub const fn bytes(self) -> u8 {
        self.words() * 4
    }
    pub const fn mnemonic(self) -> &'static str {
        match self.opcode {
            0 => "s_load_dword",
            1 => "s_load_dwordx2",
            2 => "s_load_dwordx4",
            3 => "s_load_dwordx8",
            4 => "s_load_dwordx16",
            8 => "s_buffer_load_dword",
            9 => "s_buffer_load_dwordx2",
            10 => "s_buffer_load_dwordx4",
            11 => "s_buffer_load_dwordx8",
            12 => "s_buffer_load_dwordx16",
            _ => unreachable!(),
        }
    }
}
