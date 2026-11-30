// SPDX-License-Identifier: GPL-3.0-or-later
//! Lane-private, bounded byte memory ABI. See docs/shader-memory.md.
use super::*;
use xenora_decoder::{MemoryControlOp, MemorySpace};

pub(super) const FRAME_WORDS: usize = 24;
pub(super) const LARGE_LOCAL_FRAME_WORDS: usize = 264;
struct Pending {
    scalar: bool,
    first: usize,
    words: usize,
    vm: bool,
    vs: bool,
    lgkm: bool,
}

pub(super) fn compile(
    decoded: &[DecodedInstruction],
    code: &[u8],
    config: WaveConfig,
) -> Result<CompiledShader, CompileError> {
    use crate::memory_guard::{Operation, Step};
    let float_mode = decoded.iter().any(|i| match i.instruction {
        Instruction::ImageMemory { op, .. } => matches!(op.opcode(), 29..=31),
        Instruction::AtomicMemory { op, .. } => matches!(op.opcode(),62..=64|94..=96),
        Instruction::BufferMemory { op, .. } => matches!(op.opcode(),62..=64|94..=96),
        Instruction::LocalMemory { op, .. } => {
            matches!(op.opcode(),17..=19|21|49..=51|81..=83|85|113..=115)
        }
        _ => false,
    });
    let mut guard = Vec::new();
    if float_mode {
        for i in decoded {
            let allowed = match i.instruction {
                Instruction::MoveB32 { src, .. } => !matches!(src, VectorSource::Scalar(_)),
                Instruction::ImageMemory { op, .. } => matches!(op.opcode(),0..=5|9..=11|29..=31),
                Instruction::MemoryControl { .. } => true,
                Instruction::Memory { op, .. } => matches!(op.opcode(),12..=15|28..=31),
                Instruction::BufferMemory { op, .. } => {
                    matches!(op.opcode(),12..=15|28..=31|62..=64|94..=96)
                }
                Instruction::AtomicMemory { op, .. } => matches!(op.opcode(),62..=64|94..=96),
                Instruction::LocalMemory { op, .. } => {
                    matches!(op.opcode(),13|54|77|118|17..=19|21|49..=51|81..=83|85|113..=115)
                }
                Instruction::WaitLoad
                | Instruction::WaitVmcnt
                | Instruction::WaitStore
                | Instruction::WaitLgkm
                | Instruction::EndProgram => true,
                _ => false,
            };
            if !allowed {
                return Err(CompileError::Verify {
                    offset: i.offset,
                    reason: "floating memory permits only raw word transfers, plain moves, waits and floating updates",
                });
            }
        }
    }
    let large_local = decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::LocalMemory { op, .. } if op.is_stride64()));
    let frame_words = if large_local {
        LARGE_LOCAL_FRAME_WORDS
    } else {
        FRAME_WORDS
    };
    let local_bytes = if large_local { 1024 } else { 64 };
    let local_mode = decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::LocalMemory { .. }));
    if local_mode
        && let Some(i) = decoded.iter().find(|i| {
            matches!(
                i.instruction,
                Instruction::Memory { .. } | Instruction::AtomicMemory { .. }
            )
        })
    {
        return Err(CompileError::Verify {
            offset: i.offset,
            reason: "local and global/scratch frame contracts cannot be mixed",
        });
    }
    let buffer_mode = decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::BufferMemory { .. } | Instruction::TypedBufferMemory { .. }
        )
    });
    if buffer_mode
        && let Some(i) = decoded.iter().find(|i| {
            matches!(
                i.instruction,
                Instruction::Memory { .. }
                    | Instruction::AtomicMemory { .. }
                    | Instruction::LocalMemory { .. }
                    | Instruction::BufferLoadDword { .. }
                    | Instruction::BufferLoadNarrow { .. }
                    | Instruction::BufferStoreDword { .. }
            )
        })
    {
        return Err(CompileError::Verify {
            offset: i.offset,
            reason: "buffer frames cannot mix other memory contracts",
        });
    }
    let scalar_mode = decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::ScalarMemory { .. }));
    if scalar_mode && let Some(i) = decoded.iter().find(|i| matches!(i.instruction,
        Instruction::LocalMemory { .. } | Instruction::BufferMemory { .. } | Instruction::TypedBufferMemory { .. }
        | Instruction::BufferLoadDword { .. } | Instruction::BufferLoadNarrow { .. } | Instruction::BufferStoreDword { .. })
        || matches!(i.instruction, Instruction::Memory { op, .. } if op.space() != MemorySpace::Global)
        || matches!(i.instruction, Instruction::AtomicMemory { .. })) {
        return Err(CompileError::Verify { offset:i.offset, reason:"scalar frame permits only readonly scalar loads and private GLOBAL transfers" });
    }
    let image_mode = decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::ImageMemory { .. }));
    if image_mode
        && let Some(i) = decoded.iter().find(|i| {
            matches!(
                i.instruction,
                Instruction::Memory { .. }
                    | Instruction::AtomicMemory { .. }
                    | Instruction::LocalMemory { .. }
                    | Instruction::BufferMemory { .. }
                    | Instruction::TypedBufferMemory { .. }
                    | Instruction::ScalarMemory { .. }
                    | Instruction::BufferLoadDword { .. }
                    | Instruction::BufferLoadNarrow { .. }
                    | Instruction::BufferStoreDword { .. }
            )
        })
    {
        return Err(CompileError::Verify {
            offset: i.offset,
            reason: "image frames cannot mix other memory contracts",
        });
    }
    let control_mode = decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::MemoryControl { .. }));
    if control_mode
        && !decoded.iter().any(|i| {
            matches!(
                i.instruction,
                Instruction::Memory { .. }
                    | Instruction::AtomicMemory { .. }
                    | Instruction::LocalMemory { .. }
                    | Instruction::BufferMemory { .. }
                    | Instruction::TypedBufferMemory { .. }
                    | Instruction::ScalarMemory { .. }
                    | Instruction::ImageMemory { .. }
            )
        })
    {
        return Err(replay_error(
            "memory controls require a supported private-memory program",
        ));
    }
    let mut small_cells = [false; 16];
    // Nonzero masks identify only the defined halves of formatted D16 results.
    let mut partial_halves = [0u8; 256];
    let mut scalar_ready = [false; 106];
    let mut ready = [false; 256];
    let mut known = [None; 256];
    ready[2] = true;
    known[2] = Some(0u32);
    let mut pending: Option<Pending> = None;
    let mut ended = false;
    let mut msl = String::from(
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void xenora_compute(device const uint* input [[buffer(0)]], device uint* output [[buffer(1)]], uint index [[thread_position_in_grid]]) {\n if (index % 24u != 0u) return;\n uchar memory[96];\n uint v[256]; v[2] = 0u;\n for (uint j=0; j<96; ++j) memory[j] = uchar(input[index+j/4] >> ((j%4)*8));\n",
    );
    let mut ir =
        String::from("memory frame: 64 global bytes + 32 scratch bytes per logical lane\n");
    if local_mode {
        ir = String::from(
            "memory frame: 64 exclusive local bytes + 32 preserved bytes per logical lane\n",
        );
    }
    if buffer_mode {
        ir = String::from(
            "memory frame: 64 exclusive buffer bytes + 32 preserved bytes per logical lane; fixed UINT descriptors\n",
        );
    }
    if large_local {
        msl = msl
            .replace("index % 24u", "index % 264u")
            .replace("memory[96]", "memory[1056]")
            .replace("j<96", "j<1056");
        ir = String::from(
            "memory frame: 1024 exclusive local bytes + 32 preserved bytes per logical lane\n",
        );
    }
    if image_mode {
        ir = String::from(
            "memory frame: fixed 16-texel 32-bit 1D image allocation + eight preserved words per logical lane; synthetic descriptor; AMD descriptor format bits are not parsed\n",
        );
        if float_mode {
            ir.push_str("synthetic floating view of raw image words: floating atomic opcodes interpret words as F32; accompanying raw loads and stores preserve bits\n");
        }
    }
    if scalar_mode {
        msl = msl.replace("uint v[256];", "uint s[106]; uint v[256];");
        ir.push_str("scalar input: readonly first logical frame of each wave; independent of private GLOBAL output\n");
    }
    if control_mode {
        ir.push_str("control binding proof: immutable code and scalar input; private mutable allocations; no external writers, shared aliases or observable timing; cache effects elided under this proof\n");
    }
    for line in decoded {
        let error = |reason| CompileError::Verify {
            offset: line.offset,
            reason,
        };
        if ended {
            return Err(error("instruction follows endpgm"));
        }
        if let Instruction::MemoryControl { op, immediate } = line.instruction {
            if op.invalidates_data() && pending.is_some() {
                return Err(error(
                    "cache invalidation requires all pending transfers completed",
                ));
            }
            if op.creates_lgkm_event() {
                pending = Some(Pending {
                    scalar: true,
                    first: 0,
                    words: 0,
                    vm: false,
                    vs: false,
                    lgkm: true,
                });
            }
            if op == MemoryControlOp::WaitLgkm
                && let Some(p) = pending.as_mut()
            {
                p.lgkm = false;
                if !p.vm && !p.vs {
                    if p.scalar {
                        scalar_ready[p.first..p.first + p.words].fill(true);
                    } else {
                        ready[p.first..p.first + p.words].fill(true);
                    }
                    pending = None;
                }
            }
            let effect = match op {
                MemoryControlOp::ScalarGl1Inv | MemoryControlOp::ScalarDcacheInv => {
                    "private cache effect elided; destinationless LGKM event created"
                }
                MemoryControlOp::BufferGl0Inv | MemoryControlOp::BufferGl1Inv => {
                    "private cache effect elided; no VM/VS event inferred for ACK"
                }
                MemoryControlOp::WaitLgkm => "release LGKM only",
                MemoryControlOp::WaitExp => "EXP producer-free proof; no memory counter released",
                MemoryControlOp::IcacheInv => "immutable code proof; no memory counter released",
                MemoryControlOp::InstPrefetch => {
                    "recorded prefetch mode; timing unobservable; no memory counter released"
                }
                MemoryControlOp::Depctr => {
                    "zero dependency thresholds; sequential MSL register evaluation; no memory counter released"
                }
                MemoryControlOp::PipeFlushE32 | MemoryControlOp::PipeFlushE64 => {
                    "sequential MSL register evaluation; no memory counter released"
                }
            };
            let metadata = format!("control {} immediate={immediate}: {effect}", op.mnemonic());
            let _ = writeln!(ir, "{metadata}");
            append_msl(&mut msl, &format!("// {metadata}\n"))?;
            continue;
        }
        let read = |r: usize| -> Result<(), CompileError> {
            if !(2..256).contains(&r) || !ready[r] || partial_halves[r] != 0 {
                Err(error(
                    "memory program reads uninitialized, reserved or pending VGPR",
                ))
            } else {
                Ok(())
            }
        };
        let mut statement = String::new();
        if let Instruction::ImageMemory {
            op,
            address,
            data,
            resource,
            dmask,
            returning,
        } = line.instruction
        {
            if pending.is_some() {
                return Err(error("image operation requires prior transfer completion"));
            }
            let opcode = op.opcode();
            let info = opcode == 14;
            let store = op.is_store();
            let atomic = op.is_atomic();
            if resource != 0
                || address != 2
                || (!info && dmask != if matches!(opcode, 16 | 29) { 3 } else { 1 })
                || (info && dmask != 1)
            {
                return Err(error(
                    "image requires fixed 32-bit 1D image, v2 coordinate and matching mask",
                ));
            }
            read(2)?;
            let coordinate =
                known[2].ok_or_else(|| error("image coordinate must be statically known"))?;
            if (info && coordinate != 0) || (!info && coordinate >= 16) {
                return Err(error("image coordinate or mip outside fixed resource"));
            }
            if op.has_mip() {
                read(3)?;
                if known[3] != Some(0) {
                    return Err(error("image mip must be statically zero"));
                }
            }
            let first = usize::from(data);
            let words = 1;
            let sources = if matches!(opcode, 16 | 29) { 2 } else { 1 };
            if first < 3 || first + words.max(if atomic { sources } else { 1 }) > 256 {
                return Err(error("image data span outside data VGPRs"));
            }
            if store || atomic {
                for r in first..first + sources {
                    read(r)?;
                }
            }
            let position = coordinate as usize * 4;
            statement.push_str("{\n");
            if info {
                let _ = writeln!(statement, "v[{first}] = 16u;");
            } else {
                let _ = writeln!(
                    statement,
                    "uint before = uint(memory[{position}]) | (uint(memory[{}])<<8u) | (uint(memory[{}])<<16u) | (uint(memory[{}])<<24u);",
                    position + 1,
                    position + 2,
                    position + 3
                );
                if store || atomic {
                    let _ = writeln!(statement, "uint source = v[{first}];");
                    if matches!(opcode, 16 | 29) {
                        let _ = writeln!(statement, "uint compare = v[{}];", first + 1);
                    }
                    let expr = match opcode {
                        9..=11 | 15 => "source",
                        16 => "before == compare ? source : before",
                        29 => "as_type<float>(before) == as_type<float>(compare) ? source : before",
                        30 => "as_type<float>(source) < as_type<float>(before) ? source : before",
                        31 => "as_type<float>(source) > as_type<float>(before) ? source : before",
                        17 => "before + source",
                        18 => "before - source",
                        20 => "as_type<int>(source) < as_type<int>(before) ? source : before",
                        21 => "min(source,before)",
                        22 => "as_type<int>(source) > as_type<int>(before) ? source : before",
                        23 => "max(source,before)",
                        24 => "before & source",
                        25 => "before | source",
                        26 => "before ^ source",
                        27 => "before >= source ? 0u : before + 1u",
                        28 => "before == 0u || before > source ? source : before - 1u",
                        _ => return Err(error("image operation outside bounded contract")),
                    };
                    let _ = writeln!(statement, "uint after = {expr};");
                    for b in 0..4 {
                        let _ = writeln!(
                            statement,
                            "memory[{}] = uchar(after >> {}u);",
                            position + b,
                            b * 8
                        );
                    }
                }
                if !store && (!atomic || returning) {
                    let _ = writeln!(statement, "v[{first}] = before;");
                }
            }
            if float_mode {
                if matches!(opcode, 29..=31) {
                    guard.push(Step::Float {
                        word: coordinate as usize,
                        source: first,
                        compare: (opcode == 29).then_some(first + 1),
                        dst: returning.then_some(first),
                        wide: false,
                        operation: match opcode {
                            29 => Operation::CompareStore,
                            30 => Operation::Min,
                            _ => Operation::Max,
                        },
                    });
                } else {
                    guard.push(Step::Transfer {
                        word: coordinate as usize,
                        register: first,
                        words: 1,
                        store,
                    });
                }
            }
            let result = !store && (!atomic || returning);
            if result {
                for r in first..first + words {
                    ready[r] = false;
                    known[r] = None;
                    partial_halves[r] = 0;
                }
            }
            pending = Some(Pending {
                scalar: false,
                first,
                words: if result { words } else { 0 },
                vm: result,
                vs: !result,
                lgkm: false,
            });
            statement.push_str("}\n");
            let _ = writeln!(ir, "{line}");
            append_msl(&mut msl, &statement)?;
            continue;
        }
        // Typed formats override the descriptor format; only matching UINT32
        // components are admitted. Keep original fields in the disassembly.
        let instruction = if let Instruction::TypedBufferMemory {
            op,
            address,
            data,
            resource,
            offset,
            format,
        } = line.instruction
        {
            let components = usize::from(op.components());
            if resource != 0 || format != [20, 62, 72, 75][components - 1] {
                return Err(error(
                    "typed buffer requires resource zero and matching UINT32 format",
                ));
            }
            Instruction::BufferMemory {
                op: xenora_decoder::BufferMemoryOp::from_opcode(if op.is_d16() {
                    128 + (op.opcode() % 8)
                } else {
                    op.opcode()
                })
                .unwrap(),
                address,
                data,
                resource: (components as u8 - 1) * 4,
                offset,
                returning: false,
            }
        } else {
            line.instruction
        };
        let instruction = if let Instruction::BufferMemory {
            op,
            address,
            data,
            resource,
            offset,
            returning,
        } = instruction
        {
            let opcode = op.opcode();
            let packed = matches!(opcode, 38 | 39 | 128..=135);
            let components = if matches!(opcode, 38 | 39) {
                1
            } else {
                usize::from(opcode % 4 + 1)
            };
            let expected_resource = if opcode < 8 || packed {
                (components as u8 - 1) * 4
            } else {
                0
            };
            if resource != expected_resource || address != 2 {
                return Err(error(
                    "buffer requires fixed matching UINT descriptor and v2 offset",
                ));
            }
            let position =
                u64::from(known[2].ok_or_else(|| error("buffer offset must be a known constant"))?)
                    + u64::from(offset);
            if position >= 64 {
                return Err(error("buffer offset exceeds the exclusive lane window"));
            }
            if packed {
                if pending.is_some() {
                    return Err(error("packed buffer requires completion of prior transfer"));
                }
                if !position.is_multiple_of(4) || position + components as u64 * 4 > 64 {
                    return Err(error("packed buffer requires aligned complete UINT32 span"));
                }
                let first = usize::from(data);
                let words = components.div_ceil(2);
                if first < 3 || first + words > 256 {
                    return Err(error("packed buffer data span outside data VGPRs"));
                }
                let position = position as usize;
                let high = matches!(opcode, 38 | 39);
                if op.is_store() {
                    for r in first..first + words {
                        let needed = if high {
                            2
                        } else if r == first + words - 1 && components % 2 != 0 {
                            1
                        } else {
                            3
                        };
                        if !ready[r]
                            || (partial_halves[r] != 0 && partial_halves[r] & needed != needed)
                        {
                            return Err(error(
                                "packed store reads uninitialized, pending or undefined register halves",
                            ));
                        }
                    }
                    for c in 0..components {
                        let shift = if high { 16 } else { (c % 2) * 16 };
                        for b in 0..4 {
                            let value = if b < 2 {
                                format!("uchar(v[{}] >> {}u)", first + c / 2, shift + b * 8)
                            } else {
                                "uchar(0)".into()
                            };
                            let _ =
                                writeln!(statement, "memory[{}] = {value};", position + c * 4 + b);
                        }
                        small_cells[position / 4 + c] = true;
                    }
                } else {
                    if !small_cells[position / 4..position / 4 + components]
                        .iter()
                        .all(|v| *v)
                    {
                        return Err(error(
                            "D16 formatted load requires prior zero-extended D16 stores; out-of-range conversion is not admitted",
                        ));
                    }
                    for w in 0..words {
                        let value = |c: usize| {
                            (0..4)
                                .map(|b| {
                                    format!(
                                        "(uint(memory[{}]) << {}u)",
                                        position + c * 4 + b,
                                        b * 8
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(" | ")
                        };
                        let low = value(w * 2);
                        let expr = if high {
                            format!("({low}) << 16u")
                        } else if w * 2 + 1 < components {
                            format!("({low}) | (({}) << 16u)", value(w * 2 + 1))
                        } else {
                            format!("({low})")
                        };
                        let _ = writeln!(statement, "v[{}] = {expr};", first + w);
                        ready[first + w] = false;
                        known[first + w] = None;
                        partial_halves[first + w] = if high {
                            2
                        } else if w * 2 + 1 == components {
                            1
                        } else {
                            0
                        };
                    }
                }
                pending = Some(Pending {
                    scalar: false,
                    first,
                    words: if op.is_store() { 0 } else { words },
                    vm: !op.is_store(),
                    vs: op.is_store(),
                    lgkm: false,
                });
                let _ = writeln!(ir, "{line}");
                append_msl(&mut msl, &statement)?;
                continue;
            }
            if op.is_atomic() {
                Instruction::AtomicMemory {
                    op: xenora_decoder::AtomicMemoryOp::from_opcode(MemorySpace::Global, opcode)
                        .ok_or_else(|| error("unsupported buffer atomic"))?,
                    address: 0,
                    data,
                    dst: returning.then_some(data),
                    offset: position as i16,
                }
            } else {
                let mapped = match opcode {
                    0..=3 => [12, 13, 15, 14][usize::from(opcode)],
                    4..=7 => [28, 29, 31, 30][usize::from(opcode - 4)],
                    _ => opcode,
                };
                Instruction::Memory {
                    op: xenora_decoder::MemoryOp::from_opcode(MemorySpace::Global, mapped)
                        .ok_or_else(|| error("unsupported buffer transfer"))?,
                    address: 0,
                    data,
                    offset: position as i16,
                }
            }
        } else {
            instruction
        };
        match instruction {
            Instruction::MoveB32 { dst, src } => {
                let raw =
                    u32::from_le_bytes(code[line.offset..line.offset + 4].try_into().unwrap());
                if raw & 0xfe01fe00 != 0x7e000200 {
                    return Err(error("memory program requires plain V_MOV_B32"));
                }
                if dst == 2 && !matches!(src, VectorSource::Immediate(_)) {
                    return Err(error("scratch offset requires a constant move"));
                }
                let dst = usize::from(dst);
                if dst < 2 {
                    return Err(error("memory frame base registers are immutable"));
                }
                if pending
                    .as_ref()
                    .is_some_and(|p| !p.scalar && dst >= p.first && dst < p.first + p.words)
                {
                    return Err(error("move overwrites pending load"));
                }
                let (expr, value) = match src {
                    VectorSource::Immediate(bits) => (format!("{bits}u"), Some(bits)),
                    VectorSource::Register(r) => {
                        read(usize::from(r))?;
                        (format!("v[{r}]"), known[usize::from(r)])
                    }
                    VectorSource::Scalar(r) => {
                        if !scalar_mode || !(4..106).contains(&r) || !scalar_ready[usize::from(r)] {
                            return Err(error(
                                "scalar memory source is uninitialized, reserved or pending",
                            ));
                        }
                        (format!("s[{r}]"), None)
                    }
                };
                let _ = writeln!(statement, "v[{dst}] = {expr};");
                partial_halves[dst] = 0;
                ready[dst] = true;
                known[dst] = value;
                if float_mode {
                    guard.push(Step::Move { dst, src });
                }
            }
            Instruction::ScalarMemory {
                op,
                address,
                data,
                offset,
            } => {
                if pending.is_some() {
                    return Err(error("scalar load requires completion of prior transfer"));
                }
                let words = usize::from(op.words());
                let first = usize::from(data);
                if address != 0
                    || first < 4
                    || first + words > 106
                    || !first.is_multiple_of(words.min(4))
                    || !offset.is_multiple_of(4)
                    || u64::from(offset) + words as u64 * 4 > 64
                {
                    return Err(error(
                        "scalar load requires fixed descriptor, aligned complete register and readonly byte spans",
                    ));
                }
                let wave = config.size.lanes();
                for w in 0..words {
                    let _ = writeln!(
                        statement,
                        "s[{}] = input[((index / 24u) / {wave}u) * {wave}u * 24u + {}u];",
                        first + w,
                        offset as usize / 4 + w
                    );
                    scalar_ready[first + w] = false;
                }
                pending = Some(Pending {
                    scalar: true,
                    first,
                    words,
                    vm: false,
                    vs: false,
                    lgkm: true,
                });
            }
            Instruction::Memory {
                op,
                address,
                data,
                offset,
            } => {
                if pending.is_some() {
                    return Err(error(
                        "memory operation requires completion of prior transfer",
                    ));
                }
                let scratch = op.space() == MemorySpace::Scratch;
                if address != if scratch { 2 } else { 0 } {
                    return Err(error("memory address is outside the fixed frame ABI"));
                }
                let base = if scratch {
                    i64::from(
                        known[2].ok_or_else(|| error("scratch offset must be a known constant"))?,
                    )
                } else {
                    0
                };
                let local = base + i64::from(offset);
                let bytes = usize::from(op.bytes());
                let limit = if scratch { 32 } else { 64 };
                if local < 0 || local + bytes as i64 > limit {
                    return Err(error("complete memory access must fit its lane window"));
                }
                if !(local as usize).is_multiple_of(bytes.min(4)) {
                    return Err(error(
                        "memory access requires natural alignment up to four bytes",
                    ));
                }
                let position = local as usize + if scratch { 64 } else { 0 };
                let first = usize::from(data);
                let words = usize::from(op.words());
                if float_mode {
                    guard.push(Step::Transfer {
                        word: position / 4,
                        register: first,
                        words,
                        store: op.is_store(),
                    });
                }
                if first < 3 || first + words > 256 {
                    return Err(error(
                        "memory data span overlaps reserved registers or exceeds VGPRs",
                    ));
                }
                if op.is_store() {
                    if buffer_mode {
                        small_cells[position / 4..(position + bytes).div_ceil(4)].fill(false);
                    }
                    for r in first..first + words {
                        read(r)?;
                    }
                    for b in 0..bytes {
                        let shift = (b % 4) * 8 + if op.high_half() { 16 } else { 0 };
                        let _ = writeln!(
                            statement,
                            "memory[{}] = uchar(v[{}] >> {shift}u);",
                            position + b,
                            first + b / 4
                        );
                    }
                } else {
                    if op.is_d16() {
                        read(first)?;
                    }
                    for w in 0..words {
                        let width = (bytes - w * 4).min(4);
                        let mut value = (0..width)
                            .map(|b| {
                                format!("(uint(memory[{}]) << {}u)", position + w * 4 + b, b * 8)
                            })
                            .collect::<Vec<_>>()
                            .join(" | ");
                        if op.signed() {
                            value = format!(
                                "uint(as_type<int>(({value}) << {}u) >> {}u)",
                                32 - width * 8,
                                32 - width * 8
                            );
                        }
                        if op.is_d16() {
                            value = if op.high_half() {
                                format!("(v[{first}] & 65535u) | (({value}) << 16u)")
                            } else {
                                format!("(v[{first}] & 4294901760u) | (({value}) & 65535u)")
                            };
                        }
                        let _ = writeln!(statement, "v[{}] = {value};", first + w);
                        partial_halves[first + w] = 0;
                        ready[first + w] = false;
                        known[first + w] = None;
                    }
                }
                pending = Some(Pending {
                    scalar: false,
                    first,
                    words: if op.is_store() { 0 } else { words },
                    vm: !op.is_store(),
                    vs: op.is_store(),
                    lgkm: op.space() == MemorySpace::Flat,
                });
            }
            Instruction::LocalMemory {
                op,
                address,
                data,
                data1,
                dst,
                offset,
            } => {
                if op.opcode() == 20 {
                    let _ = writeln!(ir, "{line}");
                    continue;
                }

                if pending.is_some() {
                    return Err(error(
                        "local operation requires completion of prior transfer",
                    ));
                }
                if address != 2 {
                    return Err(error("local address requires the fixed v2 frame offset"));
                }
                let base =
                    u64::from(known[2].ok_or_else(|| error("local address must be constant"))?);
                let bytes = usize::from(op.bytes());
                let words = bytes.div_ceil(4);
                let dual = op.is_dual();
                let positions = if dual {
                    vec![
                        base + u64::from(offset & 255)
                            * bytes as u64
                            * if op.is_stride64() { 64 } else { 1 },
                        base + u64::from(offset >> 8)
                            * bytes as u64
                            * if op.is_stride64() { 64 } else { 1 },
                    ]
                } else {
                    vec![base + u64::from(offset)]
                };
                if dual && positions[0] == positions[1] {
                    return Err(error(
                        "equal local pair offsets have no bounded result contract",
                    ));
                }
                for &position in &positions {
                    if position + bytes as u64 > local_bytes
                        || !position.is_multiple_of(if bytes > 8 { 16 } else { bytes as u64 })
                    {
                        return Err(error("local access requires aligned complete lane span"));
                    }
                }
                let reading = op.is_read();
                if float_mode {
                    let operation = match op.opcode() {
                        17 | 49 | 81 | 113 => Some(Operation::CompareStore),
                        18 | 50 | 82 | 114 => Some(Operation::Min),
                        19 | 51 | 83 | 115 => Some(Operation::Max),
                        21 | 85 => Some(Operation::Add),
                        _ => None,
                    };
                    if let Some(operation) = operation {
                        let cmp = matches!(operation, Operation::CompareStore);
                        guard.push(Step::Float {
                            word: positions[0] as usize / 4,
                            source: usize::from(if cmp { data1 } else { data }),
                            compare: cmp.then_some(usize::from(data)),
                            dst: dst.map(usize::from),
                            wide: bytes == 8,
                            operation,
                        });
                    } else {
                        guard.push(Step::Transfer {
                            word: positions[0] as usize / 4,
                            register: usize::from(if reading { dst.unwrap() } else { data }),
                            words,
                            store: !reading,
                        });
                    }
                }

                let span = |r: u8, n: usize| -> Result<(), CompileError> {
                    if r < 3 || usize::from(r) + n > 256 {
                        Err(error(
                            "local data span overlaps reserved registers or exceeds VGPRs",
                        ))
                    } else {
                        Ok(())
                    }
                };
                if !reading {
                    span(data, words)?;
                    for r in usize::from(data)..usize::from(data) + words {
                        read(r)?;
                    }
                    if op.uses_data1() {
                        span(data1, words)?;
                        for r in usize::from(data1)..usize::from(data1) + words {
                            read(r)?;
                        }
                    }
                }
                let result_words = words * positions.len();
                if let Some(d) = dst {
                    span(d, result_words)?;
                    if op.is_d16() && reading {
                        read(usize::from(d))?;
                    }
                }
                if bytes > 8 {
                    let position = positions[0] as usize;
                    if reading {
                        let d = usize::from(
                            dst.ok_or_else(|| error("wide local read requires a destination"))?,
                        );
                        for w in 0..words {
                            let value = (0..4)
                                .map(|b| {
                                    format!(
                                        "(uint(memory[{}]) << {}u)",
                                        position + w * 4 + b,
                                        b * 8
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(" | ");
                            let _ = writeln!(statement, "v[{}] = {value};", d + w);
                            ready[d + w] = false;
                            known[d + w] = None;
                        }
                    } else {
                        for b in 0..bytes {
                            let _ = writeln!(
                                statement,
                                "memory[{}] = uchar(v[{}] >> {}u);",
                                position + b,
                                usize::from(data) + b / 4,
                                (b % 4) * 8
                            );
                        }
                    }
                    pending = Some(Pending {
                        scalar: false,
                        first: usize::from(dst.unwrap_or(0)),
                        words: if reading { words } else { 0 },
                        vm: false,
                        vs: false,
                        lgkm: true,
                    });
                    let _ = writeln!(ir, "{line}");
                    append_msl(&mut msl, &statement)?;
                    continue;
                }
                let ty = if bytes == 8 { "ulong" } else { "uint" };
                statement.push_str("{\n");
                // Capture every memory value and source before either write or any result.
                for (i, &position) in positions.iter().enumerate() {
                    let old = (0..bytes)
                        .map(|b| format!("({ty}(memory[{}]) << {}u)", position as usize + b, b * 8))
                        .collect::<Vec<_>>()
                        .join(" | ");
                    let _ = writeln!(statement, "{ty} before{i} = {old};");
                }
                if !reading {
                    for (i, r) in [data, data1]
                        .into_iter()
                        .take(if op.uses_data1() { 2 } else { 1 })
                        .enumerate()
                    {
                        let source = if bytes == 8 {
                            format!("ulong(v[{r}]) | (ulong(v[{}]) << 32u)", usize::from(r) + 1)
                        } else if op.high_half() {
                            format!("v[{r}] >> 16u")
                        } else {
                            format!("v[{r}]")
                        };
                        let _ = writeln!(statement, "{ty} source{i} = {source};");
                    }
                    let opcode = op.opcode();
                    let operation = (opcode % 64) % 32;
                    let expr = if matches!(opcode, 30 | 31 | 160 | 161) || dual {
                        "source0"
                    } else {
                        match operation {
                            0 => "before0 + source0",
                            1 => "before0 - source0",
                            2 => "source0 - before0",
                            3 => "before0 >= source0 ? 0u : before0 + 1u",
                            4 => "before0 == 0u || before0 > source0 ? source0 : before0 - 1u",
                            5 if bytes == 8 => {
                                "as_type<long>(source0) < as_type<long>(before0) ? source0 : before0"
                            }
                            5 => {
                                "as_type<int>(source0) < as_type<int>(before0) ? source0 : before0"
                            }
                            6 if bytes == 8 => {
                                "as_type<long>(source0) > as_type<long>(before0) ? source0 : before0"
                            }
                            6 => {
                                "as_type<int>(source0) > as_type<int>(before0) ? source0 : before0"
                            }
                            7 => "min(source0, before0)",
                            8 => "max(source0, before0)",
                            9 => "before0 & source0",
                            10 => "before0 | source0",
                            11 => "before0 ^ source0",
                            12 => "(before0 & ~source0) | source1",
                            13 => "source0",
                            16 => "before0 == source0 ? source1 : before0",
                            17 => "before0 == source0 ? source1 : before0",
                            18 if bytes == 8 => {
                                "xenora_memory_lt64(source0,before0) ? source0 : before0"
                            }
                            18 => "xenora_memory_lt32(source0,before0) ? source0 : before0",
                            19 if bytes == 8 => {
                                "xenora_memory_lt64(before0,source0) ? source0 : before0"
                            }
                            19 => "xenora_memory_lt32(before0,source0) ? source0 : before0",
                            21 => {
                                "as_type<uint>(as_type<float>(before0) + as_type<float>(source0))"
                            }

                            20 => "before0 >= source0 ? before0 - source0 : before0 + source1",
                            _ => return Err(error("unsupported local operation")),
                        }
                    };
                    let _ = writeln!(statement, "{ty} after = {expr};");
                    for (i, &position) in positions.iter().enumerate() {
                        let value = if i == 0 { "after" } else { "source1" };
                        for b in 0..bytes {
                            let _ = writeln!(
                                statement,
                                "memory[{}] = uchar({value} >> {}u);",
                                position as usize + b,
                                b * 8
                            );
                        }
                    }
                }
                if let Some(d) = dst {
                    for i in 0..positions.len() {
                        if reading && bytes < 4 {
                            let mut value = if op.signed() {
                                format!(
                                    "uint(as_type<int>(before{i} << {}u) >> {}u)",
                                    32 - bytes * 8,
                                    32 - bytes * 8
                                )
                            } else {
                                format!("before{i}")
                            };
                            if op.is_d16() {
                                value = if op.high_half() {
                                    format!("(v[{d}] & 65535u) | (({value}) << 16u)")
                                } else {
                                    format!("(v[{d}] & 4294901760u) | (({value}) & 65535u)")
                                };
                            }
                            let _ = writeln!(statement, "v[{d}] = {value};");
                        } else {
                            for w in 0..words {
                                let _ = writeln!(
                                    statement,
                                    "v[{}] = uint(before{i} >> {}u);",
                                    usize::from(d) + i * words + w,
                                    w * 32
                                );
                            }
                        }
                    }
                    for r in usize::from(d)..usize::from(d) + result_words {
                        partial_halves[r] = 0;
                        ready[r] = false;
                        known[r] = None;
                    }
                }
                statement.push_str("}\n");
                pending = Some(Pending {
                    scalar: false,
                    first: usize::from(dst.unwrap_or(0)),
                    words: if dst.is_some() { result_words } else { 0 },
                    vm: false,
                    vs: false,
                    lgkm: true,
                });
            }

            Instruction::AtomicMemory {
                op,
                address,
                data,
                dst,
                offset,
            } => {
                if pending.is_some() {
                    return Err(error("atomic requires completion of prior transfer"));
                }
                if address != 0 {
                    return Err(error("atomic address is outside fixed global frame"));
                }
                let words = usize::from(op.words());
                let bytes = words * 4;
                let position = i64::from(offset);
                if position < 0
                    || position + bytes as i64 > 64
                    || !(position as usize).is_multiple_of(4)
                {
                    return Err(error("atomic requires aligned complete global span"));
                }
                if buffer_mode {
                    small_cells[position as usize / 4..(position as usize + bytes).div_ceil(4)]
                        .fill(false);
                }
                let first = usize::from(data);
                let data_words = usize::from(op.data_words());
                if first < 3 || first + data_words > 256 {
                    return Err(error("atomic source span outside data VGPRs"));
                }
                for r in first..first + data_words {
                    read(r)?;
                }
                if dst.is_some_and(|d| d < 3 || usize::from(d) + words > 256) {
                    return Err(error("atomic result span outside data VGPRs"));
                }
                let ty = if words == 2 { "ulong" } else { "uint" };
                let old = (0..bytes)
                    .map(|b| format!("({ty}(memory[{}]) << {}u)", position as usize + b, b * 8))
                    .collect::<Vec<_>>()
                    .join(" | ");
                let source = |r: usize| {
                    if words == 2 {
                        format!("ulong(v[{r}]) | (ulong(v[{}]) << 32u)", r + 1)
                    } else {
                        format!("v[{r}]")
                    }
                };
                let _ = writeln!(
                    statement,
                    "{{ {ty} before = {old}; {ty} source = {};",
                    source(first)
                );
                let opcode = op.opcode();
                let operation = if opcode >= 80 { opcode - 32 } else { opcode };
                if float_mode {
                    guard.push(Step::Float {
                        word: position as usize / 4,
                        source: first,
                        compare: (operation == 62).then_some(first + words),
                        dst: dst.map(usize::from),
                        wide: words == 2,
                        operation: match operation {
                            62 => Operation::CompareStore,
                            63 => Operation::Min,
                            64 => Operation::Max,
                            _ => return Err(error("nonfloating atomic in numerical profile")),
                        },
                    });
                }

                let expression = match operation {
                    48 => "source",
                    49 => {
                        let _ = writeln!(statement, "{ty} compare = {};", source(first + words));
                        "before == compare ? source : before"
                    }
                    50 => "before + source",
                    51 => "before - source",
                    52 => "before < source ? 0u : before - source",
                    53 if words == 2 => {
                        "as_type<long>(source) < as_type<long>(before) ? source : before"
                    }
                    53 => "as_type<int>(source) < as_type<int>(before) ? source : before",
                    54 => "min(source, before)",
                    55 if words == 2 => {
                        "as_type<long>(source) > as_type<long>(before) ? source : before"
                    }
                    55 => "as_type<int>(source) > as_type<int>(before) ? source : before",
                    56 => "max(source, before)",
                    57 => "before & source",
                    58 => "before | source",
                    59 => "before ^ source",
                    60 => "before >= source ? 0u : before + 1u",
                    61 => "before == 0u || before > source ? source : before - 1u",
                    62 => {
                        let _ = writeln!(statement, "{ty} compare = {};", source(first + words));
                        if words == 2 {
                            "xenora_memory_eq64(before, compare) ? source : before"
                        } else {
                            "xenora_memory_eq32(before, compare) ? source : before"
                        }
                    }
                    63 if words == 2 => "xenora_memory_lt64(source, before) ? source : before",
                    63 => "xenora_memory_lt32(source, before) ? source : before",
                    64 if words == 2 => "xenora_memory_lt64(before, source) ? source : before",
                    64 => "xenora_memory_lt32(before, source) ? source : before",

                    _ => return Err(error("unsupported atomic operation")),
                };
                let _ = writeln!(statement, "{ty} after = {expression};");
                for b in 0..bytes {
                    let _ = writeln!(
                        statement,
                        "memory[{}] = uchar(after >> {}u);",
                        position as usize + b,
                        b * 8
                    );
                }
                if let Some(dst) = dst {
                    for w in 0..words {
                        let r = usize::from(dst) + w;
                        let _ = writeln!(statement, "v[{r}] = uint(before >> {}u);", w * 32);
                        partial_halves[r] = 0;
                        ready[r] = false;
                        known[r] = None;
                    }
                }
                statement.push_str("}\n");
                pending = Some(Pending {
                    scalar: false,
                    first: usize::from(dst.unwrap_or(0)),
                    words: if dst.is_some() { words } else { 0 },
                    vm: dst.is_some(),
                    vs: dst.is_none(),
                    lgkm: op.space() == MemorySpace::Flat,
                });
            }
            Instruction::WaitLoad
            | Instruction::WaitVmcnt
            | Instruction::WaitLgkm
            | Instruction::WaitStore => {
                if let Some(p) = pending.as_mut() {
                    match line.instruction {
                        Instruction::WaitLoad | Instruction::WaitVmcnt => p.vm = false,
                        Instruction::WaitStore => p.vs = false,
                        _ => p.lgkm = false,
                    }
                    if !p.vm && !p.vs && !p.lgkm {
                        if p.scalar {
                            scalar_ready[p.first..p.first + p.words].fill(true);
                        } else {
                            ready[p.first..p.first + p.words].fill(true);
                        }
                        pending = None;
                    }
                }
            }
            Instruction::EndProgram => {
                if pending.is_some() {
                    return Err(error("endpgm requires all memory transfers completed"));
                }
                ended = true;
            }
            _ => return Err(error("instruction has no bounded memory frame contract")),
        }
        let _ = writeln!(ir, "{line}");
        append_msl(&mut msl, &statement)?;
    }
    if !ended {
        return Err(CompileError::Verify {
            offset: decoded.last().map_or(0, |i| i.offset),
            reason: "memory program requires endpgm",
        });
    }
    append_msl(
        &mut msl,
        &format!(
            "for (uint j=0; j<{frame_words}; ++j) output[index+j] = uint(memory[j*4]) | (uint(memory[j*4+1])<<8u) | (uint(memory[j*4+2])<<16u) | (uint(memory[j*4+3])<<24u);\n}}\n"
        ),
    )?;
    if float_mode {
        msl = msl.replacen(
            "using namespace metal;",
            r#"using namespace metal;
inline bool xenora_memory_eq32(uint a,uint b) { return a==b; }
inline bool xenora_memory_eq64(ulong a,ulong b) { return a==b; }
inline bool xenora_memory_lt32(uint a,uint b) {
    return ((a^b)&0x80000000u)!=0u ? (a>>31u)!=0u : ((a>>31u)!=0u ? a>b : a<b);
}
inline bool xenora_memory_lt64(ulong a,ulong b) {
    return ((a^b)&0x8000000000000000ul)!=0ul ? (a>>63u)!=0ul : ((a>>63u)!=0ul ? a>b : a<b);
}
"#,
            1,
        );
    }
    if msl.len() > MAX_MSL_BYTES {
        return Err(replay_error("generated MSL exceeds 64 KiB"));
    }
    Ok(CompiledShader {
        config,
        frame_words,
        memory_guard: guard,
        disassembly: decoded.iter().map(|line| format!("{line}\n")).collect(),
        ir,
        msl,
    })
}
