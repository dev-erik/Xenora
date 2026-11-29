// SPDX-License-Identifier: GPL-3.0-or-later
//! Lane-private, bounded byte memory ABI. See docs/shader-memory.md.
use super::*;
use xenora_decoder::MemorySpace;

pub(super) const FRAME_WORDS: usize = 24;
struct Pending {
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
    let buffer_mode = decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::BufferMemory { .. }));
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
    for line in decoded {
        let error = |reason| CompileError::Verify {
            offset: line.offset,
            reason,
        };
        if ended {
            return Err(error("instruction follows endpgm"));
        }
        let read = |r: usize| -> Result<(), CompileError> {
            if !(2..256).contains(&r) || !ready[r] {
                Err(error(
                    "memory program reads uninitialized, reserved or pending VGPR",
                ))
            } else {
                Ok(())
            }
        };
        let mut statement = String::new();
        // Resolve the bounded descriptor/address contract before using the common
        // byte-transfer emitter. Formatted operations admit matching UINT32 channels
        // only; their conversion is bit-preserving. Preserve original disassembly.
        let instruction = if let Instruction::BufferMemory {
            op,
            address,
            data,
            resource,
            offset,
            returning,
        } = line.instruction
        {
            let opcode = op.opcode();
            let expected_resource = if opcode < 8 { (opcode % 4) * 4 } else { 0 };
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
            if opcode >= 48 {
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
            line.instruction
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
                    .is_some_and(|p| dst >= p.first && dst < p.first + p.words)
                {
                    return Err(error("move overwrites pending load"));
                }
                let (expr, value) = match src {
                    VectorSource::Immediate(bits) => (format!("{bits}u"), Some(bits)),
                    VectorSource::Register(r) => {
                        read(usize::from(r))?;
                        (format!("v[{r}]"), known[usize::from(r)])
                    }
                    VectorSource::Scalar(_) => {
                        return Err(error("memory frame has no scalar input contract"));
                    }
                };
                let _ = writeln!(statement, "v[{dst}] = {expr};");
                ready[dst] = true;
                known[dst] = value;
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
                if first < 3 || first + words > 256 {
                    return Err(error(
                        "memory data span overlaps reserved registers or exceeds VGPRs",
                    ));
                }
                if op.is_store() {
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
                        ready[first + w] = false;
                        known[first + w] = None;
                    }
                }
                pending = Some(Pending {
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
                        base + u64::from(offset & 255) * bytes as u64,
                        base + u64::from(offset >> 8) * bytes as u64,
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
                    if position + bytes as u64 > 64 || !position.is_multiple_of(bytes as u64) {
                        return Err(error("local access requires aligned complete lane span"));
                    }
                }
                let reading = op.is_read();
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
                        ready[r] = false;
                        known[r] = None;
                    }
                }
                statement.push_str("}\n");
                pending = Some(Pending {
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
                let expression = match operation {
                    48 => "source",
                    49 => {
                        let _ = writeln!(statement, "{ty} compare = {};", source(first + words));
                        "before == compare ? source : before"
                    }
                    50 => "before + source",
                    51 => "before - source",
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
                        ready[r] = false;
                        known[r] = None;
                    }
                }
                statement.push_str("}\n");
                pending = Some(Pending {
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
                        ready[p.first..p.first + p.words].fill(true);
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
        "for (uint j=0; j<24; ++j) output[index+j] = uint(memory[j*4]) | (uint(memory[j*4+1])<<8u) | (uint(memory[j*4+2])<<16u) | (uint(memory[j*4+3])<<24u);\n}\n",
    )?;
    Ok(CompiledShader {
        config,
        frame_words: FRAME_WORDS,
        disassembly: decoded.iter().map(|line| format!("{line}\n")).collect(),
        ir,
        msl,
    })
}
