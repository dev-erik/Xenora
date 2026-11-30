// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent canonical control decoding. These forms are admitted only by
//! straight-line private-memory interpreters (immutable code/scalar inputs,
//! no external writers or shared aliases). No native cache behavior is modeled.
//! AMD RDNA2 §§12.3,12.5–6,12.7 defines the controls and prefetch modes.
//! LLVM llvmorg-20.1.8 SMInstructions.td: SM_Inval_Pseudo inherits LGKM_CNT=1.
//! SIInsertWaitcnts::updateEventWaitcntAfter records SMEM_ACCESS for SMRD,
//! but excludes MUBUF invalidations from VMEM events. No VM/VS ACK is invented.
use crate::{Op, ReferenceError, error};
pub(super) fn recognizes(w: u32) -> bool {
    (w >> 26 == 56 && matches!((w >> 18) & 127, 113 | 114))
        || (w >> 26 == 61 && matches!((w >> 18) & 255, 31 | 32))
        || (w & 0xff800000 == 0xbf800000 && matches!((w >> 16) & 127, 19 | 32 | 35))
        || (w & 0xf0000000 == 0xb0000000 && matches!((w >> 23) & 31, 25 | 26))
        || (w & 0xfe000000 == 0x7e000000 && (w >> 9) & 255 == 27)
        || (w & 0xfc000000 == 0xd4000000 && (w >> 16) & 1023 == 411)
}
pub(super) fn decode(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let first = u32::from_le_bytes(
        bytes
            .get(..4)
            .ok_or_else(|| error(offset, "truncated memory control"))?
            .try_into()
            .unwrap(),
    );
    let (kind, mode, second) = match first {
        0xe1c40000 => (0, 0, Some(0)),
        0xe1c80000 => (1, 0, Some(0)),
        0xf47c0000 => (2, 0, Some(0)),
        0xf4800000 => (3, 0, Some(0)),
        0xbf930000 => (4, 0, None),
        0xbfa00001..=0xbfa00003 => (5, (first & 3) as u8, None),
        0xbcfd0000 => (6, 0, None),
        0xbd7d0000 => (7, 0, None),
        0xbfa30000 => (8, 0, None),
        0x7e003600 => (9, 0, None),
        0xd59b0000 => (10, 0, Some(0x02010080)),
        _ => return Err(error(offset, "noncanonical control operands or immediate")),
    };
    let len = if let Some(expected) = second {
        let raw = bytes
            .get(4..8)
            .ok_or_else(|| error(offset, "truncated control second word"))?;
        if u32::from_le_bytes(raw.try_into().unwrap()) != expected {
            return Err(error(offset, "noncanonical control second word"));
        }
        8
    } else {
        4
    };
    Ok((Op::MemoryControl { kind, mode }, len))
}
