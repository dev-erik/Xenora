// SPDX-License-Identifier: GPL-3.0-or-later
//! Control identities; admission of cache effects belongs to the compiler.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryControlOp {
    BufferGl0Inv,
    BufferGl1Inv,
    ScalarGl1Inv,
    ScalarDcacheInv,
    IcacheInv,
    InstPrefetch,
    WaitExp,
    WaitLgkm,
    Depctr,
    PipeFlushE32,
    PipeFlushE64,
}
impl MemoryControlOp {
    pub const ALL: [Self; 11] = [
        Self::BufferGl0Inv,
        Self::BufferGl1Inv,
        Self::ScalarGl1Inv,
        Self::ScalarDcacheInv,
        Self::IcacheInv,
        Self::InstPrefetch,
        Self::WaitExp,
        Self::WaitLgkm,
        Self::Depctr,
        Self::PipeFlushE32,
        Self::PipeFlushE64,
    ];
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::BufferGl0Inv => "buffer_gl0_inv",
            Self::BufferGl1Inv => "buffer_gl1_inv",
            Self::ScalarGl1Inv => "s_gl1_inv",
            Self::ScalarDcacheInv => "s_dcache_inv",
            Self::IcacheInv => "s_icache_inv",
            Self::InstPrefetch => "s_inst_prefetch",
            Self::WaitExp => "s_waitcnt_expcnt",
            Self::WaitLgkm => "s_waitcnt_lgkmcnt",
            Self::Depctr => "s_waitcnt_depctr",
            Self::PipeFlushE32 => "v_pipeflush_e32",
            Self::PipeFlushE64 => "v_pipeflush_e64",
        }
    }
    /// (canonical first word excluding immediate, optional second word, identity mask).
    pub const fn encoding(self) -> (u32, Option<u32>, u32) {
        match self {
            Self::BufferGl0Inv => (0xe1c40000, Some(0), 0xfdfc0000),
            Self::BufferGl1Inv => (0xe1c80000, Some(0), 0xfdfc0000),
            Self::ScalarGl1Inv => (0xf47c0000, Some(0), 0xfffc0000),
            Self::ScalarDcacheInv => (0xf4800000, Some(0), 0xfffc0000),
            Self::IcacheInv => (0xbf930000, None, 0xffff0000),
            Self::InstPrefetch => (0xbfa00000, None, 0xffff0000),
            Self::WaitExp => (0xbcfd0000, None, 0xff800000),
            Self::WaitLgkm => (0xbd7d0000, None, 0xff800000),
            Self::Depctr => (0xbfa30000, None, 0xffff0000),
            Self::PipeFlushE32 => (0x7e003600, None, 0xfe01fe00),
            Self::PipeFlushE64 => (0xd59b0000, Some(0x02010080), 0xffff0000),
        }
    }
    pub const fn invalidates_data(self) -> bool {
        matches!(
            self,
            Self::BufferGl0Inv | Self::BufferGl1Inv | Self::ScalarGl1Inv | Self::ScalarDcacheInv
        )
    }
    pub const fn creates_lgkm_event(self) -> bool {
        matches!(self, Self::ScalarGl1Inv | Self::ScalarDcacheInv)
    }
}
