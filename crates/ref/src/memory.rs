// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent bounded GLOBAL/FLAT/SCRATCH/DS execution (AMD RDNA2 §§9,10.4,12.13,12.18).
//! No production decoder, ISA types, or compiler helpers are used. Alignment is
//! the synthetic contract's DWORD_STRICT-style policy, not a universal GPU rule.
use super::{
    DecodedInstruction, Op, ReferenceError, Source, WaveConfig, WaveLaunch, WaveSize, error,
};

const FRAME_WORDS: usize = 24;
const GLOBAL_BYTES: usize = 64;
const SCRATCH_BYTES: usize = 32;

// Return transfer bytes, store direction, signed extension, and a retained-half
// selector (0 = low, 1 = high). D16 destinations always occupy one whole VGPR.
fn layout(opcode: u8) -> Option<(usize, bool, bool, Option<u32>)> {
    Some(match opcode {
        8 => (1, false, false, None),
        9 => (1, false, true, None),
        10 => (2, false, false, None),
        11 => (2, false, true, None),
        12..=15 => ([4, 8, 16, 12][usize::from(opcode - 12)], false, false, None),
        24..=27 => (
            if opcode < 26 { 1 } else { 2 },
            true,
            false,
            (opcode % 2 == 1).then_some(1),
        ),
        28..=31 => ([4, 8, 16, 12][usize::from(opcode - 28)], true, false, None),
        32..=37 => (
            if opcode < 36 { 1 } else { 2 },
            false,
            matches!(opcode, 34 | 35),
            Some(u32::from(opcode % 2)),
        ),
        _ => return None,
    })
}

pub(super) fn decode(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated memory instruction"))?;
    let first = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let second = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let segment = ((first >> 14) & 3) as u8;
    let opcode = ((first >> 18) & 127) as u8;
    let atomic = matches!(opcode, 48..=64 | 80..=83 | 85..=96);
    if segment == 3 || (segment == 1 && atomic) || (segment == 0 && opcode == 52) {
        return Err(error(offset, "unsupported memory segment"));
    }
    let immediate = (first & 4095) as i16;
    let displacement = if segment == 0 {
        immediate
    } else {
        (immediate << 4) >> 4
    };
    if atomic {
        let words = if opcode >= 80 { 2 } else { 1 };
        let source_words = words
            * if matches!(opcode, 49 | 62 | 81 | 94) {
                2
            } else {
                1
            };
        let data = (second >> 8) as u8;
        let dst = (first & (1 << 16) != 0).then_some((second >> 24) as u8);
        if first >> 26 != 55
            || first & 0x02023000 != 0
            || (segment == 0 && first & 0x800 != 0)
            || (second >> 16) & 255 != 125
            || (dst.is_none() && second >> 24 != 0)
            || (segment == 2 && opcode == 52 && dst.is_none())
        {
            return Err(error(offset, "noncanonical atomic fields"));
        }
        if second as u8 == 255
            || usize::from(data) + source_words > 256
            || dst.is_some_and(|d| usize::from(d) + words > 256)
        {
            return Err(error(offset, "atomic register span exceeds v255"));
        }
        return Ok((
            Op::AtomicMemory {
                segment,
                opcode,
                address: second as u8,
                data,
                dst,
                displacement,
            },
            8,
        ));
    }
    let (size, store, _, _) =
        layout(opcode).ok_or_else(|| error(offset, "unsupported memory opcode"))?;
    // Cache policy, LDS transfer, reserved bit25, reserved bit55, and all
    // noncanonical scalar addresses fail closed. LLVM encodes unused FLAT SADDR
    // as NULL too. Store VDST and load DATA are unused and must be zero.
    if first >> 26 != 55
        || first & 0x02033000 != 0
        || (segment == 0 && first & (1 << 11) != 0)
        || (second >> 16) & 255 != 125
        || (store && second >> 24 != 0)
        || (!store && (second >> 8) & 255 != 0)
    {
        return Err(error(offset, "noncanonical memory fields"));
    }
    let data = if store {
        (second >> 8) as u8
    } else {
        (second >> 24) as u8
    };
    let address = second as u8;
    if usize::from(data) + size.div_ceil(4) > 256 || (segment != 1 && address == 255) {
        return Err(error(offset, "memory register span exceeds v255"));
    }
    Ok((
        Op::Memory {
            segment,
            opcode,
            address,
            data,
            displacement,
        },
        8,
    ))
}

pub(super) fn is_local_opcode(op: u8) -> bool {
    matches!(op, 0..=14 | 16 | 30..=46 | 48 | 54..=55 | 57..=60 |
        64..=78 | 80 | 96..=110 | 112 | 118..=119 | 160..=167 | 15 | 47 | 56 | 79 | 111 | 120 | 222 | 223 | 254 | 255 | 52 | 20 | 17..=19 | 21 | 49..=51 | 81..=83 | 85 | 113..=115)
}
struct LocalLayout {
    bytes: usize,
    reading: bool,
    dual: bool,
    two_sources: bool,
    returning: bool,
}
impl LocalLayout {
    fn new(op: u8) -> Self {
        Self {
            bytes: match op {
                30 | 57 | 58 | 160 | 162..=165 => 1,
                31 | 59 | 60 | 161 | 166 | 167 => 2,
                85 => 4,
                64..=120 => 8,
                222 | 254 => 12,
                223 | 255 => 16,
                _ => 4,
            },
            reading: matches!(op, 54 | 55 | 56 | 57..=60 | 118 | 119 | 120 | 162..=167 | 254 | 255),
            dual: matches!(
                op,
                14 | 46 | 55 | 78 | 110 | 119 | 15 | 47 | 56 | 79 | 111 | 120
            ),
            two_sources: matches!(
                op,
                12 | 14
                    | 16
                    | 44
                    | 46
                    | 48
                    | 76
                    | 78
                    | 80
                    | 108
                    | 110
                    | 112
                    | 15
                    | 47
                    | 79
                    | 111
                    | 52
                    | 17
                    | 49
                    | 81
                    | 113
            ),
            returning: matches!(op, 32..=48 | 54..=60 | 96..=112 | 118 | 119 | 162..=167 | 52 | 120 | 254 | 255 | 49..=51 | 85 | 113..=115),
        }
    }
    fn source_words(&self) -> usize {
        self.bytes.div_ceil(4)
    }
    fn result_words(&self) -> usize {
        self.source_words() * if self.dual { 2 } else { 1 }
    }
}

// gfx1030 uses OP[25:18], GDS[17], reserved[16] (confirmed by LLVM MC).
// The older field positions in guide table 94 do not describe this encoding.
pub(super) fn decode_local(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated DS instruction"))?;
    let first = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let second = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let opcode = ((first >> 18) & 255) as u8;
    if opcode == 20 {
        if first != 0xd8500000 || second != 0 {
            return Err(error(offset, "noncanonical DS_NOP"));
        }
        return Ok((
            Op::LocalMemory {
                opcode,
                address: 0,
                data: 0,
                data1: 0,
                dst: None,
                offset: 0,
            },
            8,
        ));
    }
    let data = (second >> 8) as u8;
    let data1 = (second >> 16) as u8;
    let layout = LocalLayout::new(opcode);
    let dst = layout.returning.then_some((second >> 24) as u8);
    if first >> 26 != 54
        || first & 0x00030000 != 0
        || !is_local_opcode(opcode)
        || (!layout.dual && first & 0xff00 != 0)
        || (layout.reading && data != 0)
        || (!layout.two_sources && data1 != 0)
        || (!layout.returning && second >> 24 != 0)
    {
        return Err(error(offset, "noncanonical or unsupported DS fields"));
    }
    if (!layout.reading && usize::from(data) + layout.source_words() > 256)
        || (layout.two_sources && usize::from(data1) + layout.source_words() > 256)
        || dst.is_some_and(|d| usize::from(d) + layout.result_words() > 256)
    {
        return Err(error(offset, "DS register span exceeds v255"));
    }
    Ok((
        Op::LocalMemory {
            opcode,
            address: second as u8,
            data,
            data1,
            dst,
            offset: first as u16,
        },
        8,
    ))
}

fn issue_local(
    op: Op,
    registers: &[Option<u32>; 256],
    memory: &[u8],
    limit: usize,
    offset: usize,
) -> Result<Transfer, ReferenceError> {
    let Op::LocalMemory {
        opcode,
        address,
        data,
        data1,
        dst,
        offset: displacement,
    } = op
    else {
        unreachable!()
    };
    let layout = LocalLayout::new(opcode);
    if address != 2
        || (!layout.reading && data < 3)
        || (layout.two_sources && data1 < 3)
        || dst.is_some_and(|d| d < 3)
    {
        return Err(error(offset, "DS operands outside local frame ABI"));
    }
    let base = u64::from(registers[2].unwrap());
    let count = if layout.dual { 2 } else { 1 };
    let positions = if layout.dual {
        let a = displacement & 255;
        let b = displacement >> 8;
        // AMD §10.4.3 collapses equal offsets to one access; the second return
        // is unspecified. Reject in execution, not raw decoding.
        if a == b {
            return Err(error(
                offset,
                "equal dual DS offsets have no bounded return contract",
            ));
        }
        let stride = layout.bytes as u64
            * if matches!(opcode, 15 | 47 | 56 | 79 | 111 | 120) {
                64
            } else {
                1
            };
        [base + u64::from(a) * stride, base + u64::from(b) * stride]
    } else {
        [base + u64::from(displacement), 0]
    };
    for &position in &positions[..count] {
        if position + layout.bytes as u64 > limit as u64
            || !position.is_multiple_of(if layout.bytes >= 12 {
                16
            } else {
                layout.bytes as u64
            })
        {
            return Err(error(offset, "DS span outside aligned local window"));
        }
    }
    if layout.bytes >= 12 {
        let position = positions[0] as usize;
        let returned = if layout.reading {
            Some((
                usize::from(dst.unwrap()),
                memory[position..position + layout.bytes]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes(*b))
                    .collect(),
            ))
        } else {
            None
        };
        let writes = if layout.reading {
            vec![]
        } else {
            let values: Vec<u32> = (0..layout.source_words())
                .map(|i| read(data + i as u8, registers, &None, offset))
                .collect::<Result<_, _>>()?;
            vec![(
                position,
                values.iter().flat_map(|v| v.to_le_bytes()).collect(),
            )]
        };
        return Ok(Transfer::Local { writes, returned });
    }
    let operand = |first: u8| -> Result<u64, ReferenceError> {
        let mut value = 0u64;
        for i in 0..layout.source_words() {
            value |= u64::from(read(first + i as u8, registers, &None, offset)?) << (i * 32);
        }
        Ok(value)
    };
    // Capture every source, retained half, and old memory value before writes.
    let source = if layout.reading { 0 } else { operand(data)? };
    let source1 = if layout.two_sources {
        operand(data1)?
    } else {
        0
    };
    let retained = if matches!(opcode, 162..=167) {
        read(dst.unwrap(), registers, &None, offset)?
    } else {
        0
    };
    let mut before = Vec::with_capacity(count);
    for &position in &positions[..count] {
        let mut bytes = [0u8; 8];
        bytes[..layout.bytes]
            .copy_from_slice(&memory[position as usize..position as usize + layout.bytes]);
        before.push(u64::from_le_bytes(bytes));
    }
    let mut values = Vec::new();
    let mut writes = Vec::new();
    for (i, &old) in before.iter().enumerate() {
        if layout.returning {
            let result = match opcode {
                57 => old as u8 as i8 as i32 as u32 as u64,
                59 => old as u16 as i16 as i32 as u32 as u64,
                162..=167 => {
                    let half = if matches!(opcode, 164 | 165) {
                        old as u8 as i8 as i16 as u16 as u32
                    } else {
                        old as u32
                    };
                    let shift = u32::from(opcode % 2) * 16;
                    u64::from((retained & !(65535 << shift)) | ((half & 65535) << shift))
                }
                _ => old,
            };
            for w in 0..layout.source_words() {
                values.push((result >> (w * 32)) as u32);
            }
        }
        if !layout.reading {
            let value = match opcode {
                17 | 49 | 81 | 113 => float_value(0, layout.bytes, old, source1, source, offset)?,
                18 | 50 | 82 | 114 => float_value(1, layout.bytes, old, source, 0, offset)?,
                19 | 51 | 83 | 115 => float_value(2, layout.bytes, old, source, 0, offset)?,
                21 | 85 => float_value(3, 4, old, source, 0, offset)?,
                52 => {
                    if old >= source {
                        old - source
                    } else {
                        old.wrapping_add(source1)
                    }
                }
                15 | 47 | 79 | 111 => {
                    if i == 0 {
                        source
                    } else {
                        source1
                    }
                }
                30 | 31 => source,
                160 | 161 => source >> 16,
                _ => match opcode % 32 {
                    0 => old.wrapping_add(source),
                    1 => old.wrapping_sub(source),
                    2 => source.wrapping_sub(old),
                    3 => {
                        if old >= source {
                            0
                        } else {
                            old + 1
                        }
                    }
                    4 => {
                        if old == 0 || old > source {
                            source
                        } else {
                            old - 1
                        }
                    }
                    5 if layout.bytes == 8 => (old as i64).min(source as i64) as u64,
                    5 => (old as u32 as i32).min(source as u32 as i32) as u32 as u64,
                    6 if layout.bytes == 8 => (old as i64).max(source as i64) as u64,
                    6 => (old as u32 as i32).max(source as u32 as i32) as u32 as u64,
                    7 => old.min(source),
                    8 => old.max(source),
                    9 => old & source,
                    10 => old | source,
                    11 => old ^ source,
                    12 => (old & !source) | source1,
                    13 => source,
                    14 => {
                        if i == 0 {
                            source
                        } else {
                            source1
                        }
                    }
                    16 => {
                        if old == source {
                            source1
                        } else {
                            old
                        }
                    }
                    _ => unreachable!("validated DS opcode"),
                },
            };
            writes.push((
                positions[i] as usize,
                value.to_le_bytes()[..layout.bytes].to_vec(),
            ));
        }
    }
    Ok(Transfer::Local {
        writes,
        returned: dst.map(|d| (usize::from(d), values)),
    })
}

enum Transfer {
    /// Scalar cache invalidation has a destinationless LGKM completion event.
    CacheInvalidate,
    // Formatted D16 defines only the selected halves; unlike raw D16,
    // the other half is not observable through this bounded contract.
    PartialLoad {
        register: usize,
        values: Vec<u32>,
        masks: Vec<u32>,
    },
    Scalar {
        register: usize,
        values: Vec<u32>,
    },
    Local {
        writes: Vec<(usize, Vec<u8>)>,
        returned: Option<(usize, Vec<u32>)>,
    },
    Load {
        register: usize,
        values: Vec<u32>,
    },
    Store {
        address: usize,
        bytes: Vec<u8>,
    },
    Atomic {
        address: usize,
        bytes: Vec<u8>,
        returned: Option<(usize, Vec<u32>)>,
    },
}
struct Pending {
    transfer: Transfer,
    vm: bool,
    vs: bool,
    lgkm: bool,
}
impl Pending {
    fn blocks(&self, register: usize) -> bool {
        match &self.transfer {
            Transfer::PartialLoad {
                register: first,
                values,
                ..
            }
            | Transfer::Load {
                register: first,
                values,
            } => (*first..*first + values.len()).contains(&register),
            Transfer::Local {
                returned: Some((first, values)),
                ..
            }
            | Transfer::Atomic {
                returned: Some((first, values)),
                ..
            } => (*first..*first + values.len()).contains(&register),
            _ => false,
        }
    }
}
fn read(
    register: u8,
    registers: &[Option<u32>; 256],
    pending: &Option<Pending>,
    offset: usize,
) -> Result<u32, ReferenceError> {
    if register < 2 {
        return Err(error(
            offset,
            "memory ABI address registers cannot be read as data",
        ));
    }
    if pending
        .as_ref()
        .is_some_and(|p| p.blocks(usize::from(register)))
    {
        return Err(error(offset, "memory load destination is pending"));
    }
    registers[usize::from(register)].ok_or_else(|| error(offset, "memory operand is uninitialized"))
}

pub(super) fn execute(
    program: &[DecodedInstruction],
    code: &[u8],
    input: &[u32],
    config: WaveConfig,
) -> Result<Vec<u32>, ReferenceError> {
    let expanded = expanded_local(program);
    let frame_words = if expanded { 264 } else { FRAME_WORDS };
    if !input.len().is_multiple_of(frame_words) {
        return Err(error(
            0,
            "memory input must contain complete 24-word frames",
        ));
    }
    let lanes = input.len() / frame_words;
    if config.launch == WaveLaunch::FullWavesRequired && !lanes.is_multiple_of(config.size.lanes())
    {
        return Err(error(
            0,
            "memory full waves count logical frames, not words",
        ));
    }
    if config.size == WaveSize::Wave64 && config.launch != WaveLaunch::FullWavesRequired {
        return Err(error(0, "Wave64 memory requires full waves"));
    }
    if !program.last().is_some_and(|i| i.op == Op::End) {
        return Err(error(code.len(), "memory program requires s_endpgm"));
    }
    // Controls are admitted only within a concrete private-memory program.
    if program
        .iter()
        .any(|i| matches!(i.op, Op::MemoryControl { .. }))
        && !program.iter().any(|i| {
            matches!(
                i.op,
                Op::ImageMemory { .. }
                    | Op::ScalarMemory { .. }
                    | Op::TypedBufferMemory { .. }
                    | Op::BufferMemory { .. }
                    | Op::Memory { .. }
                    | Op::AtomicMemory { .. }
                    | Op::LocalMemory { .. }
            )
        })
    {
        return Err(error(
            0,
            "memory controls require a supported memory binding instruction",
        ));
    }
    let float_program = program.iter().any(|i| match i.op {
        Op::ImageMemory {
            opcode: 29..=31, ..
        } => true,
        Op::AtomicMemory { opcode, .. } | Op::BufferMemory { opcode, .. } => {
            matches!(opcode,62..=64|94..=96)
        }
        Op::LocalMemory { opcode, .. } => matches!(opcode,17..=19|21|49..=51|81..=83|85|113..=115),
        _ => false,
    });
    if float_program
        && program.iter().any(|i| !match i.op {
            Op::Move(..)
            | Op::WaitRead
            | Op::WaitWrite
            | Op::WaitLgkm
            | Op::MemoryControl { .. }
            | Op::End => true,
            Op::ImageMemory {
                opcode: 0..=5 | 9..=11 | 29..=31,
                ..
            } => true,
            Op::Memory { opcode, .. } => matches!(opcode,12..=15|28..=31),
            Op::AtomicMemory { opcode, .. } => matches!(opcode,62..=64|94..=96),
            Op::BufferMemory { opcode, .. } => matches!(opcode,12..=15|28..=31|62..=64|94..=96),
            Op::LocalMemory { opcode, .. } => {
                matches!(opcode,13|77|54|118|17..=19|21|49..=51|81..=83|85|113..=115)
            }
            _ => false,
        })
    {
        return Err(error(
            0,
            "floating memory program outside preflight operation subset",
        ));
    }
    let image_program = program
        .iter()
        .any(|i| matches!(i.op, Op::ImageMemory { .. }));
    if image_program
        && program.iter().any(|i| {
            !matches!(
                i.op,
                Op::ImageMemory { .. }
                    | Op::MemoryControl { .. }
                    | Op::Move(..)
                    | Op::WaitRead
                    | Op::WaitWrite
                    | Op::WaitLgkm
                    | Op::End
            )
        })
    {
        return Err(error(
            0,
            "image requires a dedicated fixed-resource program",
        ));
    }
    let scalar_program = program
        .iter()
        .any(|i| matches!(i.op, Op::ScalarMemory { .. }));
    if scalar_program
        && program.iter().any(|i| {
            matches!(
                i.op,
                Op::LocalMemory { .. }
                    | Op::BufferMemory { .. }
                    | Op::TypedBufferMemory { .. }
                    | Op::Memory { segment: 0 | 1, .. }
                    | Op::AtomicMemory { .. }
            )
        })
    {
        return Err(error(0, "scalar memory may mix only GLOBAL transfers"));
    }
    let buffer_program = program
        .iter()
        .any(|i| matches!(i.op, Op::BufferMemory { .. } | Op::TypedBufferMemory { .. }));
    if buffer_program
        && program.iter().any(|i| {
            matches!(
                i.op,
                Op::Memory { .. }
                    | Op::AtomicMemory { .. }
                    | Op::LocalMemory { .. }
                    | Op::Load { .. }
                    | Op::LoadNarrow { .. }
                    | Op::Store { .. }
            )
        })
    {
        return Err(error(0, "buffer requires a dedicated OFFEN program"));
    }
    let local_program = program
        .iter()
        .any(|i| matches!(i.op, Op::LocalMemory { .. }));
    if local_program
        && program
            .iter()
            .any(|i| matches!(i.op, Op::Memory { .. } | Op::AtomicMemory { .. }))
    {
        return Err(error(0, "DS requires a dedicated local-memory program"));
    }
    for instruction in program {
        match instruction.op {
            Op::MemoryControl { .. }
            | Op::ImageMemory { .. }
            | Op::ScalarMemory { .. }
            | Op::TypedBufferMemory { .. }
            | Op::BufferMemory { .. }
            | Op::Memory { .. }
            | Op::AtomicMemory { .. }
            | Op::LocalMemory { .. }
            | Op::WaitRead
            | Op::WaitWrite
            | Op::WaitLgkm => {}
            Op::MoveScalar(..) if scalar_program => {
                let first = u32::from_le_bytes(
                    code[instruction.offset..instruction.offset + 4]
                        .try_into()
                        .unwrap(),
                );
                if first & 0xfe01fe00 != 0x7e000200 {
                    return Err(error(
                        instruction.offset,
                        "memory program requires plain scalar V_MOV_B32",
                    ));
                }
            }
            Op::Move(..) => {
                let first = u32::from_le_bytes(
                    code[instruction.offset..instruction.offset + 4]
                        .try_into()
                        .unwrap(),
                );
                if first & 0xfe01fe00 != 0x7e000200 {
                    return Err(error(
                        instruction.offset,
                        "memory program requires plain V_MOV_B32",
                    ));
                }
            }
            Op::End if instruction.offset + instruction.byte_len == code.len() => {}
            _ => {
                return Err(error(
                    instruction.offset,
                    "instruction outside full-EXEC memory contract",
                ));
            }
        }
    }
    let mut output = Vec::with_capacity(input.len());
    for (lane, frame) in input.chunks_exact(frame_words).enumerate() {
        let mut memory: Vec<u8> = frame.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut small_cells = [false; 16];
        let mut scalars = [None; 106];
        let mut registers = [None; 256];
        let mut known = [None; 256];
        known[2] = Some(0);
        // Full definitions live in registers. A partial definition clears that
        // entry, so every ordinary operand read rejects it automatically.
        // D16 stores alone may consult the saved value and defined-bit mask.
        let mut partial_registers: [Option<(u32, u32)>; 256] = [None; 256];
        registers[0] = Some((lane * GLOBAL_BYTES) as u32);
        registers[1] = Some(0);
        registers[2] = Some(0);
        let mut pending: Option<Pending> = None;
        for instruction in program {
            let offset = instruction.offset;
            match instruction.op {
                Op::MemoryControl { kind, .. } if kind != 7 => {
                    if kind < 4 && pending.is_some() {
                        return Err(error(
                            offset,
                            "cache invalidation requires all pending events complete",
                        ));
                    }
                    if matches!(kind, 2 | 3) {
                        pending = Some(Pending {
                            transfer: Transfer::CacheInvalidate,
                            vm: false,
                            vs: false,
                            lgkm: true,
                        });
                    }
                    // No data-cache action is needed for private allocations with no
                    // external writers. Immutable code makes ICACHE/PREFETCH data-neutral;
                    // PIPEFLUSH/DEPCTR/EXP do not acknowledge any memory event.
                }
                Op::ScalarMemory {
                    opcode,
                    base,
                    data,
                    offset: displacement,
                } => {
                    let words = 1usize << (opcode % 8);
                    if pending.is_some()
                        || base != 0
                        || data < 4
                        || displacement < 0
                        || displacement % 4 != 0
                        || displacement as usize + words * 4 > 64
                    {
                        return Err(error(
                            offset,
                            "scalar load outside fixed uniform source contract",
                        ));
                    }
                    let start = (lane / config.size.lanes()) * config.size.lanes() * FRAME_WORDS
                        + displacement as usize / 4;
                    pending = Some(Pending {
                        transfer: Transfer::Scalar {
                            register: usize::from(data),
                            values: input[start..start + words].to_vec(),
                        },
                        vm: false,
                        vs: false,
                        lgkm: true,
                    });
                }
                Op::MoveScalar(dst, src) => {
                    if dst < 3
                        || !(4..=105).contains(&src)
                        || pending.as_ref().is_some_and(|p| p.blocks(usize::from(dst)))
                    {
                        return Err(error(
                            offset,
                            "scalar broadcast register outside frame contract",
                        ));
                    }
                    if pending.as_ref().is_some_and(|p|matches!(&p.transfer,Transfer::Scalar{register,values} if (*register..*register+values.len()).contains(&usize::from(src)))) {
                        return Err(error(offset,"scalar source is pending LGKM"));
                    }
                    registers[usize::from(dst)] = Some(
                        scalars[usize::from(src)]
                            .ok_or_else(|| error(offset, "scalar source uninitialized"))?,
                    );
                }
                Op::Move(dst, src) => {
                    if dst < 2 || pending.as_ref().is_some_and(|p| p.blocks(usize::from(dst))) {
                        return Err(error(offset, "write to reserved or pending memory VGPR"));
                    }
                    if dst == 2 && !matches!(src, Source::Immediate(_)) {
                        return Err(error(offset, "memory offset requires a constant move"));
                    }
                    let value = match src {
                        Source::Immediate(value) => value,
                        Source::Register(register) => read(register, &registers, &pending, offset)?,
                    };
                    known[usize::from(dst)] = match src {
                        Source::Immediate(value) => Some(value),
                        Source::Register(r) => known[usize::from(r)],
                    };
                    registers[usize::from(dst)] = Some(value);
                }
                op @ Op::ImageMemory { data, .. } => {
                    if pending.is_some() {
                        return Err(error(offset, "image operation before prior completion"));
                    }
                    let transfer = issue_image(op, &registers, &known, &memory, offset)?;
                    for (r, value) in known.iter_mut().enumerate().skip(usize::from(data)) {
                        if transfer.blocks(r) {
                            *value = None;
                        }
                    }
                    pending = Some(transfer);
                }
                op @ (Op::BufferMemory { .. } | Op::TypedBufferMemory { .. }) => {
                    if pending.is_some() {
                        return Err(error(offset, "buffer operation before prior completion"));
                    }
                    pending = Some(issue_buffer(
                        op,
                        &registers,
                        &partial_registers,
                        &memory,
                        &mut small_cells,
                        offset,
                    )?);
                }
                op @ Op::LocalMemory { .. } => {
                    if matches!(op, Op::LocalMemory { opcode: 20, .. }) {
                        continue;
                    }
                    if pending.is_some() {
                        return Err(error(offset, "DS operation before prior LGKM completion"));
                    }
                    pending = Some(Pending {
                        transfer: issue_local(
                            op,
                            &registers,
                            &memory,
                            if expanded { 1024 } else { 64 },
                            offset,
                        )?,
                        vm: false,
                        vs: false,
                        lgkm: true,
                    });
                }
                Op::AtomicMemory {
                    segment,
                    opcode,
                    address,
                    data,
                    dst,
                    displacement,
                } => {
                    if pending.is_some() {
                        return Err(error(offset, "atomic before prior transfer completion"));
                    }
                    if address != 0 || data < 3 || dst.is_some_and(|d| d < 3) {
                        return Err(error(offset, "atomic operands outside frame ABI"));
                    }
                    let width = if opcode >= 80 { 8 } else { 4 };
                    let position = i64::from(displacement);
                    if position < 0
                        || position + width as i64 > GLOBAL_BYTES as i64
                        || position % 4 != 0
                    {
                        return Err(error(offset, "atomic span outside aligned global window"));
                    }
                    let position = position as usize;
                    let source_words = width / 4
                        * if matches!(opcode, 49 | 62 | 81 | 94) {
                            2
                        } else {
                            1
                        };
                    let mut operands = Vec::with_capacity(source_words);
                    for i in 0..source_words {
                        operands.push(read(data + i as u8, &registers, &pending, offset)?);
                    }
                    let mut raw = [0u8; 8];
                    raw[..width].copy_from_slice(&memory[position..position + width]);
                    let old = u64::from_le_bytes(raw);
                    let source = u64::from(operands[0])
                        | if width == 8 {
                            u64::from(operands[1]) << 32
                        } else {
                            0
                        };
                    let compare = if matches!(opcode, 49 | 62 | 81 | 94) {
                        u64::from(operands[width / 4])
                            | if width == 8 {
                                u64::from(operands[3]) << 32
                            } else {
                                0
                            }
                    } else {
                        0
                    };
                    // Primary guide §12.18: all arithmetic is modulo the transfer width.
                    let value = match opcode {
                        62..=64 | 94..=96 => float_value(
                            if opcode >= 94 {
                                opcode - 94
                            } else {
                                opcode - 62
                            },
                            width,
                            old,
                            source,
                            compare,
                            offset,
                        )?,
                        48 | 80 => source,
                        49 | 81 => {
                            if old == compare {
                                source
                            } else {
                                old
                            }
                        }
                        50 | 82 => old.wrapping_add(source),
                        51 | 83 => old.wrapping_sub(source),
                        52 => old.saturating_sub(source),
                        53 => (old as u32 as i32).min(source as u32 as i32) as u32 as u64,
                        85 => (old as i64).min(source as i64) as u64,
                        54 | 86 => old.min(source),
                        55 => (old as u32 as i32).max(source as u32 as i32) as u32 as u64,
                        87 => (old as i64).max(source as i64) as u64,
                        56 | 88 => old.max(source),
                        57 | 89 => old & source,
                        58 | 90 => old | source,
                        59 | 91 => old ^ source,
                        60 | 92 => {
                            if old >= source {
                                0
                            } else {
                                old + 1
                            }
                        }
                        61 | 93 => {
                            if old == 0 || old > source {
                                source
                            } else {
                                old - 1
                            }
                        }
                        _ => unreachable!("validated integer atomic"),
                    };
                    let returned = dst.map(|d| {
                        (
                            usize::from(d),
                            (0..width / 4).map(|i| (old >> (i * 32)) as u32).collect(),
                        )
                    });
                    pending = Some(Pending {
                        transfer: Transfer::Atomic {
                            address: position,
                            bytes: value.to_le_bytes()[..width].to_vec(),
                            returned,
                        },
                        vm: dst.is_some(),
                        vs: dst.is_none(),
                        lgkm: segment == 0,
                    });
                }
                Op::Memory {
                    segment,
                    opcode,
                    address,
                    data,
                    displacement,
                } => {
                    if pending.is_some() {
                        return Err(error(offset, "memory transfer before prior completion"));
                    }
                    if data < 3 || address != if segment == 1 { 2 } else { 0 } {
                        return Err(error(offset, "memory operands outside frame ABI"));
                    }
                    let (size, store, signed, half) = layout(opcode).unwrap();
                    let local = if segment == 1 {
                        i64::from(registers[2].unwrap())
                    } else {
                        0
                    } + i64::from(displacement);
                    let limit = if segment == 1 {
                        SCRATCH_BYTES
                    } else {
                        GLOBAL_BYTES
                    };
                    if local < 0 || local + size as i64 > limit as i64 {
                        return Err(error(offset, "memory span outside lane window"));
                    }
                    let local = local as usize;
                    if !local.is_multiple_of(size.min(4)) {
                        return Err(error(offset, "memory address violates bounded alignment"));
                    }
                    let byte_address = local + if segment == 1 { GLOBAL_BYTES } else { 0 };
                    let transfer = if store {
                        let mut bytes = Vec::with_capacity(size);
                        for word in 0..size.div_ceil(4) {
                            let value = read(data + word as u8, &registers, &pending, offset)?;
                            let value = if half == Some(1) { value >> 16 } else { value };
                            bytes.extend(value.to_le_bytes());
                        }
                        bytes.truncate(size);
                        Transfer::Store {
                            address: byte_address,
                            bytes,
                        }
                    } else {
                        let raw = &memory[byte_address..byte_address + size];
                        let values = if size >= 4 {
                            raw.as_chunks::<4>()
                                .0
                                .iter()
                                .map(|v| u32::from_le_bytes(*v))
                                .collect()
                        } else {
                            let value = if signed {
                                if size == 1 {
                                    i32::from(raw[0] as i8) as u32
                                } else {
                                    i32::from(i16::from_le_bytes([raw[0], raw[1]])) as u32
                                }
                            } else if size == 1 {
                                u32::from(raw[0])
                            } else {
                                u32::from(u16::from_le_bytes([raw[0], raw[1]]))
                            };
                            let value = if let Some(half) = half {
                                let old = read(data, &registers, &pending, offset)?;
                                let shift = half * 16;
                                (old & !(65535 << shift)) | ((value & 65535) << shift)
                            } else {
                                value
                            };
                            vec![value]
                        };
                        Transfer::Load {
                            register: usize::from(data),
                            values,
                        }
                    };
                    pending = Some(Pending {
                        transfer,
                        vm: !store,
                        vs: store,
                        lgkm: segment == 0,
                    });
                }
                Op::WaitRead | Op::WaitWrite | Op::WaitLgkm | Op::MemoryControl { kind: 7, .. } => {
                    if let Some(p) = pending.as_mut() {
                        match instruction.op {
                            Op::WaitRead => p.vm = false,
                            Op::WaitWrite => p.vs = false,
                            Op::WaitLgkm | Op::MemoryControl { kind: 7, .. } => p.lgkm = false,
                            _ => unreachable!(),
                        }
                        if !p.vm && !p.vs && !p.lgkm {
                            match pending.take().unwrap().transfer {
                                Transfer::CacheInvalidate => {}
                                Transfer::PartialLoad {
                                    register,
                                    values,
                                    masks,
                                } => {
                                    for (i, (value, mask)) in
                                        values.into_iter().zip(masks).enumerate()
                                    {
                                        if mask == u32::MAX {
                                            registers[register + i] = Some(value);
                                        } else {
                                            registers[register + i] = None;
                                            partial_registers[register + i] = Some((value, mask));
                                        }
                                    }
                                }
                                Transfer::Scalar { register, values } => {
                                    for (i, value) in values.into_iter().enumerate() {
                                        scalars[register + i] = Some(value);
                                    }
                                }
                                Transfer::Local { writes, returned } => {
                                    for (address, bytes) in writes {
                                        memory[address..address + bytes.len()]
                                            .copy_from_slice(&bytes);
                                    }
                                    if let Some((first, values)) = returned {
                                        for (i, value) in values.into_iter().enumerate() {
                                            registers[first + i] = Some(value);
                                        }
                                    }
                                }
                                Transfer::Load { register, values } => {
                                    for (i, value) in values.into_iter().enumerate() {
                                        registers[register + i] = Some(value);
                                    }
                                }
                                Transfer::Atomic {
                                    address,
                                    bytes,
                                    returned,
                                } => {
                                    memory[address..address + bytes.len()].copy_from_slice(&bytes);
                                    if let Some((first, values)) = returned {
                                        for (i, value) in values.into_iter().enumerate() {
                                            registers[first + i] = Some(value);
                                        }
                                    }
                                }
                                Transfer::Store { address, bytes } => {
                                    memory[address..address + bytes.len()].copy_from_slice(&bytes)
                                }
                            }
                        }
                    }
                }
                Op::End => {
                    if pending.is_some() {
                        return Err(error(offset, "memory transfer pending at termination"));
                    }
                }
                _ => unreachable!("validated memory program"),
            }
        }
        output.extend(
            memory
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b)),
        );
    }
    Ok(output)
}

// RDNA2 §8.1: OFFEN byte offsets, inline-zero SOFFSET, no indexed/swizzled
// addressing. Encoding admission is separate from the fixed descriptor ABI.
fn buffer_atomic(op: u8) -> bool {
    matches!(op, 48..=64 | 80..=83 | 85..=96)
}
fn buffer_layout(op: u8) -> Option<(usize, bool, bool, Option<u32>)> {
    if matches!(op, 38 | 39 | 128..=135) {
        Some((
            if op < 128 {
                4
            } else {
                usize::from(op % 4 + 1) * 4
            },
            op == 39 || op >= 132,
            false,
            None,
        ))
    } else if op < 8 {
        Some((usize::from(op % 4 + 1) * 4, op >= 4, false, None))
    } else {
        layout(op)
    }
}
pub(super) fn decode_buffer(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated buffer instruction"))?;
    let first = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let second = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let opcode = ((first >> 18) & 255) as u8;
    let atomic = buffer_atomic(opcode);
    let returning = first & (1 << 14) != 0;
    if first >> 26 != 56
        || first & 0x0003a000 != 0
        || first & 0x1000 == 0
        || second >> 24 != 128
        || second & 0x00e00000 != 0
        || (!atomic && returning)
    {
        return Err(error(offset, "noncanonical buffer fields"));
    }
    let words = if atomic {
        (if opcode >= 80 { 2 } else { 1 })
            * if matches!(opcode, 49 | 62 | 81 | 94) {
                2
            } else {
                1
            }
    } else {
        buffer_layout(opcode)
            .ok_or_else(|| error(offset, "unsupported buffer opcode"))?
            .0
            .div_ceil(4)
    };
    let words = if matches!(opcode, 38 | 39 | 128..=135) {
        words.div_ceil(2)
    } else {
        words
    };
    let data = (second >> 8) as u8;
    if usize::from(data) + words > 256 {
        return Err(error(offset, "buffer data span exceeds v255"));
    }
    let resource = (((second >> 16) & 31) * 4) as u8;
    if resource > 100 {
        return Err(error(offset, "buffer descriptor exceeds normal SGPR span"));
    }
    Ok((
        Op::BufferMemory {
            opcode,
            address: second as u8,
            data,
            resource,
            offset: (first & 4095) as u16,
            returning,
        },
        8,
    ))
}
fn issue_buffer(
    op: Op,
    registers: &[Option<u32>; 256],
    partial_registers: &[Option<(u32, u32)>; 256],
    memory: &[u8],
    small_cells: &mut [bool; 16],
    offset: usize,
) -> Result<Pending, ReferenceError> {
    let (opcode, address, data, resource, immediate, returning, typed) = match op {
        Op::BufferMemory {
            opcode,
            address,
            data,
            resource,
            offset,
            returning,
        } => (opcode, address, data, resource, offset, returning, false),
        Op::TypedBufferMemory {
            opcode,
            address,
            data,
            resource,
            offset: immediate,
            format,
        } => {
            if format != [20, 62, 72, 75][usize::from(opcode % 4)] {
                return Err(error(
                    offset,
                    "typed buffer requires matching UINT32 format",
                ));
            }
            (
                if opcode >= 8 { opcode + 120 } else { opcode },
                address,
                data,
                resource,
                immediate,
                false,
                true,
            )
        }
        _ => unreachable!(),
    };
    if address != 2
        || data < 3
        || resource
            != if typed || matches!(opcode, 38 | 39) {
                0
            } else if !(8..128).contains(&opcode) {
                (opcode % 4) * 4
            } else {
                0
            }
    {
        return Err(error(
            offset,
            "buffer operands outside fixed descriptor ABI",
        ));
    }
    let atomic = buffer_atomic(opcode);
    let (size, store, signed, half) = if atomic {
        (if opcode >= 80 { 8 } else { 4 }, false, false, None)
    } else {
        buffer_layout(opcode).unwrap()
    };
    let position = u64::from(registers[2].unwrap()) + u64::from(immediate);
    if position + size as u64 > GLOBAL_BYTES as u64 || !position.is_multiple_of(size.min(4) as u64)
    {
        return Err(error(offset, "buffer complete span outside aligned window"));
    }
    let position = position as usize;
    let d16 = matches!(opcode, 38 | 39 | 128..=135);
    if d16
        && !store
        && small_cells[position / 4..(position + size) / 4]
            .iter()
            .any(|v| !v)
    {
        return Err(error(
            offset,
            "D16 load requires cells established by D16 stores",
        ));
    }
    let transfer = if d16 {
        let channels = size / 4;
        if store {
            let mut bytes = Vec::with_capacity(size);
            for i in 0..channels {
                let shift = if opcode == 39 { 16 } else { (i % 2) * 16 };
                let r = usize::from(data) + i / 2;
                let packed = if let Some(value) = registers[r] {
                    value
                } else if let Some((value, mask)) = partial_registers[r] {
                    if mask & (65535 << shift) != 65535 << shift {
                        return Err(error(offset, "D16 store reads undefined half"));
                    }
                    value
                } else {
                    return Err(error(offset, "D16 store source uninitialized"));
                };
                bytes.extend(((packed >> shift) & 65535).to_le_bytes());
            }
            Transfer::Store {
                address: position,
                bytes,
            }
        } else {
            let words = channels.div_ceil(2);
            let mut values = vec![0; words];
            let mut masks = vec![0; words];
            for i in 0..channels {
                let value = u32::from_le_bytes(
                    memory[position + i * 4..position + i * 4 + 4]
                        .try_into()
                        .unwrap(),
                );
                let shift = if opcode == 38 { 16 } else { (i % 2) * 16 };
                values[i / 2] |= value << shift;
                masks[i / 2] |= 65535 << shift;
            }
            Transfer::PartialLoad {
                register: usize::from(data),
                values,
                masks,
            }
        }
    } else if atomic {
        let width = size;
        let count = width / 4
            * if matches!(opcode, 49 | 62 | 81 | 94) {
                2
            } else {
                1
            };
        let operands: Vec<u32> = (0..count)
            .map(|i| read(data + i as u8, registers, &None, offset))
            .collect::<Result<_, _>>()?;
        let mut raw = [0u8; 8];
        raw[..width].copy_from_slice(&memory[position..position + width]);
        let old = u64::from_le_bytes(raw);
        let source = u64::from(operands[0])
            | if width == 8 {
                u64::from(operands[1]) << 32
            } else {
                0
            };
        // MUBUF compare/swap stores replacement first and comparison second.
        // Capture the entire source span before the in-place return is pending.
        let compare = if matches!(opcode, 49 | 62 | 81 | 94) {
            u64::from(operands[width / 4])
                | if width == 8 {
                    u64::from(operands[3]) << 32
                } else {
                    0
                }
        } else {
            0
        };
        let value = match opcode {
            62..=64 | 94..=96 => float_value(
                if opcode >= 94 {
                    opcode - 94
                } else {
                    opcode - 62
                },
                width,
                old,
                source,
                compare,
                offset,
            )?,
            48 | 80 => source,
            49 | 81 => {
                if old == compare {
                    source
                } else {
                    old
                }
            }
            50 | 82 => old.wrapping_add(source),
            51 | 83 => old.wrapping_sub(source),
            52 => old.saturating_sub(source),
            53 => (old as u32 as i32).min(source as u32 as i32) as u32 as u64,
            85 => (old as i64).min(source as i64) as u64,
            54 | 86 => old.min(source),
            55 => (old as u32 as i32).max(source as u32 as i32) as u32 as u64,
            87 => (old as i64).max(source as i64) as u64,
            56 | 88 => old.max(source),
            57 | 89 => old & source,
            58 | 90 => old | source,
            59 | 91 => old ^ source,
            60 | 92 => {
                if old >= source {
                    0
                } else {
                    old + 1
                }
            }
            61 | 93 => {
                if old == 0 || old > source {
                    source
                } else {
                    old - 1
                }
            }
            _ => unreachable!("validated integer atomic"),
        };

        Transfer::Atomic {
            address: position,
            bytes: value.to_le_bytes()[..width].to_vec(),
            returned: returning.then(|| {
                (
                    usize::from(data),
                    (0..width / 4).map(|i| (old >> (32 * i)) as u32).collect(),
                )
            }),
        }
    } else if store {
        let mut bytes = Vec::with_capacity(size);
        for i in 0..size.div_ceil(4) {
            let value = read(data + i as u8, registers, &None, offset)?;
            bytes.extend((if half == Some(1) { value >> 16 } else { value }).to_le_bytes());
        }
        bytes.truncate(size);
        Transfer::Store {
            address: position,
            bytes,
        }
    } else {
        let raw = &memory[position..position + size];
        let values = if size >= 4 {
            raw.as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect()
        } else {
            let value = match (size, signed) {
                (1, true) => i32::from(raw[0] as i8) as u32,
                (1, false) => u32::from(raw[0]),
                (_, true) => i32::from(i16::from_le_bytes([raw[0], raw[1]])) as u32,
                (_, false) => u32::from(u16::from_le_bytes([raw[0], raw[1]])),
            };
            let value = if let Some(half) = half {
                let prior = read(data, registers, &None, offset)?;
                let shift = 16 * half;
                (prior & !(65535 << shift)) | ((value & 65535) << shift)
            } else {
                value
            };
            vec![value]
        };
        Transfer::Load {
            register: usize::from(data),
            values,
        }
    };
    if atomic || store {
        small_cells[position / 4..(position + size).div_ceil(4)].fill(d16);
    }
    let vm = if atomic { returning } else { !store };
    Ok(Pending {
        transfer,
        vm,
        vs: !vm,
        lgkm: false,
    })
}

pub(super) fn expanded_local(program: &[DecodedInstruction]) -> bool {
    program.iter().any(|i| {
        matches!(
            i.op,
            Op::LocalThreadMemory { .. }
                | Op::LocalMemory {
                    opcode: 15 | 47 | 56 | 79 | 111 | 120,
                    ..
                }
        )
    })
}
pub(super) fn decode_scalar(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated scalar memory"))?;
    let first = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let second = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let opcode = ((first >> 18) & 255) as u8;
    let base = ((first & 63) * 2) as u8;
    let data = ((first >> 6) & 127) as u8;
    if !matches!(opcode,0..=4|8..=12)
        || first >> 26 != 61
        || first & 0x3e000 != 0
        || second & 0xffe00000 != 0xfa000000
    {
        return Err(error(offset, "noncanonical scalar memory fields"));
    }
    let words = 1usize << (opcode % 8);
    if usize::from(data) + words > 106
        || !usize::from(data).is_multiple_of(words.min(4))
        || base > if opcode < 8 { 104 } else { 100 }
        || (opcode >= 8 && !base.is_multiple_of(4))
    {
        return Err(error(offset, "scalar memory register span or alignment"));
    }
    Ok((
        Op::ScalarMemory {
            opcode,
            base,
            data,
            offset: ((second & 0x1fffff) as i32) << 11 >> 11,
        },
        8,
    ))
}

pub(super) fn decode_typed(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated typed buffer"))?;
    let first = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let second = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let opcode = (((first >> 16) & 7) | ((second >> 21) & 1) << 3) as u8;
    let data = (second >> 8) as u8;
    let resource = (((second >> 16) & 31) * 4) as u8;
    let channels = usize::from(opcode % 4 + 1);
    let words = if opcode >= 8 {
        channels.div_ceil(2)
    } else {
        channels
    };
    if first >> 26 != 58
        || first & 0xf000 != 0x1000
        || second & 0xffc00000 != 0x80000000
        || resource > 100
        || usize::from(data) + words > 256
    {
        return Err(error(
            offset,
            "noncanonical typed buffer fields or register span",
        ));
    }
    Ok((
        Op::TypedBufferMemory {
            opcode,
            address: second as u8,
            data,
            resource,
            offset: (first & 4095) as u16,
            format: ((first >> 19) & 127) as u8,
        },
        8,
    ))
}

// RDNA2 MIMG fields, independently decoded from AMD's public XML layout.
pub(super) fn decode_image(bytes: &[u8], offset: usize) -> Result<(Op, usize), ReferenceError> {
    let raw = bytes
        .get(..8)
        .ok_or_else(|| error(offset, "truncated image instruction"))?;
    let first = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let second = u32::from_le_bytes(raw[4..].try_into().unwrap());
    let opcode = ((first >> 18) & 127) as u8;
    let dmask = ((first >> 8) & 15) as u8;
    let data = (second >> 8) as u8;
    let address = second as u8;
    let resource = (((second >> 16) & 31) * 4) as u8;
    let returning = first & (1 << 13) != 0;
    let atomic = matches!(opcode,15..=18|20..=31);
    if first >> 26 != 60
        || !matches!(opcode,0..=5|9..=11|14..=18|20..=31)
        || first & 0x0203c0ff != 0
        || second & 0xffe00000 != 0
        || resource > 96
        || !resource.is_multiple_of(8)
        || dmask == 0
        || (!atomic && returning)
        || (first & (1 << 12) != 0) != (opcode != 14)
    {
        return Err(error(offset, "noncanonical fixed image fields"));
    }
    let words = if opcode == 14 {
        dmask.count_ones() as usize
    } else if matches!(opcode, 16 | 29) {
        2
    } else {
        1
    };
    if usize::from(data) + words > 256 || matches!(opcode, 1 | 4 | 5 | 9 | 11) && address == 255 {
        return Err(error(offset, "image register span exceeds v255"));
    }
    Ok((
        Op::ImageMemory {
            opcode,
            address,
            data,
            resource,
            dmask,
            returning,
        },
        8,
    ))
}
fn issue_image(
    op: Op,
    registers: &[Option<u32>; 256],
    known: &[Option<u32>; 256],
    memory: &[u8],
    offset: usize,
) -> Result<Pending, ReferenceError> {
    let Op::ImageMemory {
        opcode,
        address,
        data,
        resource,
        dmask,
        returning,
    } = op
    else {
        unreachable!()
    };
    let info = opcode == 14;
    let atomic = opcode >= 15;
    let store = matches!(opcode, 9..=11);
    if address != 2
        || resource != 0
        || data < 3
        || (!info && dmask != if matches!(opcode, 16 | 29) { 3 } else { 1 })
        || (info && dmask != 1)
    {
        return Err(error(
            offset,
            "image operands outside fixed R32_UINT contract",
        ));
    }
    let coordinate = known[2].ok_or_else(|| error(offset, "image coordinate must be known"))?;
    if (info && coordinate != 0)
        || (!info && coordinate >= 16)
        || matches!(opcode, 1 | 4 | 5 | 9 | 11) && known[3] != Some(0)
    {
        return Err(error(offset, "image coordinate or mip outside resource"));
    }
    let position = coordinate as usize * 4;
    let before = u32::from_le_bytes(memory[position..position + 4].try_into().unwrap());
    let mut writes = vec![];
    if store || atomic {
        let source = read(data, registers, &None, offset)?;
        let value = match opcode {
            9..=11 | 15 => source,
            29..=31 => float_value(
                opcode - 29,
                4,
                u64::from(before),
                u64::from(source),
                if opcode == 29 {
                    u64::from(read(data + 1, registers, &None, offset)?)
                } else {
                    0
                },
                offset,
            )? as u32,
            16 => {
                if before == read(data + 1, registers, &None, offset)? {
                    source
                } else {
                    before
                }
            }
            17 => before.wrapping_add(source),
            18 => before.wrapping_sub(source),
            20 => {
                if (source as i32) < (before as i32) {
                    source
                } else {
                    before
                }
            }
            21 => before.min(source),
            22 => {
                if (source as i32) > (before as i32) {
                    source
                } else {
                    before
                }
            }
            23 => before.max(source),
            24 => before & source,
            25 => before | source,
            26 => before ^ source,
            27 => {
                if before >= source {
                    0
                } else {
                    before.wrapping_add(1)
                }
            }
            28 => {
                if before == 0 || before > source {
                    source
                } else {
                    before - 1
                }
            }
            _ => unreachable!(),
        };
        writes.push((position, value.to_le_bytes().to_vec()));
    }
    let result = !store && (!atomic || returning);
    let returned = result.then(|| {
        (
            usize::from(data),
            if info { vec![16] } else { vec![before] },
        )
    });
    Ok(Pending {
        transfer: Transfer::Local { writes, returned },
        vm: result,
        vs: !result,
        lgkm: false,
    })
}

// Selected contract: finite NORMAL nonzero operands, plus a normal nonzero
// result for RNE F32 addition. NaN, signed-zero and denormal rules are not inferred.
fn float_value(
    kind: u8,
    width: usize,
    old: u64,
    source: u64,
    compare: u64,
    offset: usize,
) -> Result<u64, ReferenceError> {
    let normal = |bits: u64| {
        if width == 8 {
            let e = (bits >> 52) & 2047;
            e != 0 && e != 2047
        } else {
            let e = (bits >> 23) & 255;
            e != 0 && e != 255
        }
    };
    if !normal(old) || !normal(source) || (kind == 0 && !normal(compare)) {
        return Err(error(
            offset,
            "floating memory requires normal nonzero operands",
        ));
    }
    let value = |bits| {
        if width == 8 {
            f64::from_bits(bits)
        } else {
            f64::from(f32::from_bits(bits as u32))
        }
    };
    let result = match kind {
        0 => {
            if value(old) == value(compare) {
                source
            } else {
                old
            }
        }
        1 => {
            if value(source) < value(old) {
                source
            } else {
                old
            }
        }
        2 => {
            if value(source) > value(old) {
                source
            } else {
                old
            }
        }
        3 => u64::from((f32::from_bits(old as u32) + f32::from_bits(source as u32)).to_bits()),
        _ => unreachable!(),
    };
    if !normal(result) {
        return Err(error(offset, "floating add requires normal nonzero result"));
    }
    Ok(result)
}
