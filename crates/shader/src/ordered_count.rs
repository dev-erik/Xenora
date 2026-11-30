// SPDX-License-Identifier: GPL-3.0-or-later
//! RDNA2 70648 p198 / LLVM GFX10 single-dword intersection: EXEC1, count1,
//! only lane0 observable. Synthetic pipeline1, M0 address0 and launch IDs0..2.
use std::fmt::{self, Write};
use xenora_decoder::{Architecture, Instruction, MemoryControlOp, VectorSource};
#[derive(Clone, Copy, Debug)]
pub struct OrderedCountConfig {
    pub step_budget: u32,
}
#[derive(Debug, PartialEq, Eq)]
pub struct OrderedCountError {
    pub wave: Option<usize>,
    pub offset: Option<usize>,
    pub reason: &'static str,
}
impl fmt::Display for OrderedCountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ordered count: {} (wave {:?}, offset {:?})",
            self.reason, self.wave, self.offset
        )
    }
}
impl std::error::Error for OrderedCountError {}
fn error(reason: &'static str) -> OrderedCountError {
    OrderedCountError {
        wave: None,
        offset: None,
        reason,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderedCountStatus {
    Complete,
    Deadlock,
    BudgetExceeded,
    InvalidState,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderedCountReport {
    pub results: [u32; 3],
    pub counter: u32,
    pub status: OrderedCountStatus,
    pub steps: u32,
    pub next_launch: u32,
    pub issued_mask: u32,
    pub granted_mask: u32,
    pub queued_mask: u32,
    pub arrival_order: u32,
    pub arrival_count: u32,
    pub pcs: [u32; 3],
    pub lgkm_pending: u32,
    pub exp_pending: u32,
    pub ended_mask: u32,
    pub queued_before_eligible: u32,
}
impl OrderedCountReport {
    pub fn words(&self) -> [u32; 32] {
        let mut w = [0; 32];
        w[..3].copy_from_slice(&self.results);
        w[3] = self.counter;
        w[4] = match self.status {
            OrderedCountStatus::Complete => 0,
            OrderedCountStatus::Deadlock => 1,
            OrderedCountStatus::BudgetExceeded => 2,
            OrderedCountStatus::InvalidState => 3,
        };
        w[5..12].copy_from_slice(&[
            self.steps,
            self.next_launch,
            self.issued_mask,
            self.granted_mask,
            self.queued_mask,
            self.arrival_order,
            self.arrival_count,
        ]);
        w[12..15].copy_from_slice(&self.pcs);
        w[15..19].copy_from_slice(&[
            self.lgkm_pending,
            self.exp_pending,
            self.ended_mask,
            self.queued_before_eligible,
        ]);
        w
    }
}
#[derive(Debug)]
pub struct CompiledOrderedCount {
    msl: String,
    lengths: [u32; 3],
    budget: u32,
}
impl CompiledOrderedCount {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    pub const fn step_budget(&self) -> u32 {
        self.budget
    }
    pub const fn stream_lengths(&self) -> [u32; 3] {
        self.lengths
    }
    pub fn pack_input(&self, initial_counter: u32) -> Result<Vec<u32>, OrderedCountError> {
        if initial_counter > u32::MAX - 3 {
            return Err(error("initial counter may overflow three increments"));
        }
        let mut words = vec![0; 32];
        words[0] = initial_counter;
        Ok(words)
    }
    pub fn read_report(&self, w: &[u32]) -> Result<OrderedCountReport, OrderedCountError> {
        if w.len() != 32 {
            return Err(error("invalid report length"));
        }
        let status = match w[4] {
            0 => OrderedCountStatus::Complete,
            1 => OrderedCountStatus::Deadlock,
            2 => OrderedCountStatus::BudgetExceeded,
            3 => OrderedCountStatus::InvalidState,
            _ => return Err(error("invalid status")),
        };
        if w[5] > self.budget
            || w[6] > 3
            || w[11] > 3
            || w[18] > 2
            || w[19..].iter().any(|v| *v != 0)
            || [7, 8, 9, 15, 16, 17].iter().any(|i| w[*i] > 7)
        {
            return Err(error("invalid report bounds"));
        }
        let issued = w[7];
        let granted = w[8];
        let queue = w[9];
        let lgkm = w[15];
        let exp = w[16];
        let ended = w[17];
        if granted != (1 << w[6]) - 1
            || granted & !issued != 0
            || queue != issued & !granted
            || lgkm & !issued != 0
            || exp & !issued != 0
            || queue & !(lgkm & exp) != 0
            || ended & (!granted | lgkm | exp) != 0
            || w[11] != issued.count_ones()
            || w[18] > w[11]
        {
            return Err(error("inconsistent request masks"));
        }
        let mut arrivals = 0;
        for i in 0..w[11] {
            let id = (w[10] >> (2 * i)) & 3;
            if id == 0 || arrivals & (1 << (id - 1)) != 0 {
                return Err(error("invalid arrival sequence"));
            }
            arrivals |= 1 << (id - 1);
        }
        if arrivals != issued || w[10] >> (2 * w[11]) != 0 {
            return Err(error("arrival slots differ from issued mask"));
        }
        for (i, len) in self.lengths.iter().enumerate() {
            if w[12 + i] > *len
                || (ended & (1 << i) != 0) != (w[12 + i] == *len)
                || (granted & (1 << i) == 0 && w[i] != 0)
            {
                return Err(error("invalid PC or ungranted result"));
            }
        }
        if status == OrderedCountStatus::Complete
            && (issued != 7 || granted != 7 || queue != 0 || lgkm != 0 || exp != 0 || ended != 7)
        {
            return Err(error("incomplete success report"));
        }
        // PCs count retired instructions. A fault consumes one step without retiring.
        let retired: u32 = w[12..15].iter().sum();
        let fault_step = u32::from(status == OrderedCountStatus::InvalidState);
        if w[5] != retired + fault_step || (status != OrderedCountStatus::Complete && ended == 7) {
            return Err(error(
                "inconsistent instruction accounting or terminal status",
            ));
        }
        if status == OrderedCountStatus::BudgetExceeded && w[5] != self.budget {
            return Err(error("invalid budget report"));
        }
        Ok(OrderedCountReport {
            results: [w[0], w[1], w[2]],
            counter: w[3],
            status,
            steps: w[5],
            next_launch: w[6],
            issued_mask: issued,
            granted_mask: granted,
            queued_mask: queue,
            arrival_order: w[10],
            arrival_count: w[11],
            pcs: [w[12], w[13], w[14]],
            lgkm_pending: lgkm,
            exp_pending: exp,
            ended_mask: ended,
            queued_before_eligible: w[18],
        })
    }
}
/// Compile three straight-line streams; only the GPU executes their requests.
pub fn compile_ordered_count(
    architecture: Architecture,
    streams: [&[u8]; 3],
    config: OrderedCountConfig,
) -> Result<CompiledOrderedCount, OrderedCountError> {
    if !(1..=4096).contains(&config.step_budget) {
        return Err(error("budget must be 1..4096"));
    }
    let mut code = Vec::<[u32; 4]>::new();
    let mut starts = [0; 3];
    let mut lengths = [0; 3];
    for (wave, bytes) in streams.iter().enumerate() {
        let fail = |offset, reason| OrderedCountError {
            wave: Some(wave),
            offset: Some(offset),
            reason,
        };
        if bytes.len() > 2048 {
            return Err(fail(0, "stream exceeds 2048 bytes"));
        }
        let decoded = xenora_decoder::decode(architecture, bytes)
            .map_err(|e| fail(e.offset, "central decoder rejected stream"))?;
        if decoded.len() > 256 {
            return Err(fail(0, "stream exceeds 256 instructions"));
        }
        starts[wave] = code.len();
        lengths[wave] = decoded.len() as u32;
        let mut initialized = [false; 256];
        initialized[2] = true;
        let mut values = [None; 256];
        values[2] = Some(1u32);
        let mut pending: Option<u8> = None;
        let mut locked: Option<u8> = None;
        let mut requested = false;
        let mut ended = false;
        for line in decoded {
            let err = |reason| fail(line.offset, reason);
            if ended {
                return Err(err("instruction after END"));
            }
            let read = |r: u8| {
                if r < 2 || !initialized[usize::from(r)] || pending == Some(r) {
                    Err(err("source uninitialized, reserved or LGKM-pending"))
                } else {
                    Ok(())
                }
            };
            let write = |r: u8| {
                if r < 2 || pending == Some(r) || locked == Some(r) {
                    Err(err("destination reserved, LGKM-pending or EXP-locked"))
                } else {
                    Ok(())
                }
            };
            let record = match line.instruction {
                Instruction::MoveB32 { dst, src } => {
                    let word =
                        u32::from_le_bytes(bytes[line.offset..line.offset + 4].try_into().unwrap());
                    if word & 0xfe01fe00 != 0x7e000200 {
                        return Err(err("plain MOV required"));
                    }
                    write(dst)?;
                    let (record, value) = match src {
                        VectorSource::Immediate(v) => ([0, u32::from(dst), 0, v], Some(v)),
                        VectorSource::Register(r) => {
                            read(r)?;
                            ([1, u32::from(dst), u32::from(r), 0], values[usize::from(r)])
                        }
                        _ => return Err(err("scalar MOV source unsupported")),
                    };
                    initialized[usize::from(dst)] = true;
                    values[usize::from(dst)] = value;
                    record
                }
                Instruction::OrderedCount { dst, src, offset } => {
                    if requested || offset != 0x0300 {
                        return Err(err(
                            "exactly one final release/done single-dword request required",
                        ));
                    }
                    read(src)?;
                    write(dst)?;
                    if values[usize::from(src)] != Some(1) {
                        return Err(err("ordered source must be proven one"));
                    }
                    requested = true;
                    pending = Some(dst);
                    locked = Some(src);
                    initialized[usize::from(dst)] = true;
                    values[usize::from(dst)] = None;
                    [2, u32::from(dst), u32::from(src), 0]
                }
                Instruction::WaitLgkm
                | Instruction::MemoryControl {
                    op: MemoryControlOp::WaitLgkm,
                    ..
                } => {
                    pending = None;
                    [3, 0, 0, 0]
                }
                Instruction::MemoryControl {
                    op: MemoryControlOp::WaitExp,
                    ..
                } => {
                    locked = None;
                    [4, 0, 0, 0]
                }
                Instruction::WaitLoad | Instruction::WaitVmcnt | Instruction::WaitStore => {
                    [5, 0, 0, 0]
                }
                Instruction::EndProgram => {
                    if pending.is_some() || locked.is_some() {
                        return Err(err("END requires both LGKM and EXP acknowledgment"));
                    }
                    ended = true;
                    [6, 0, 0, 0]
                }
                _ => return Err(err("instruction outside ordered-count subset")),
            };
            code.push(record);
        }
        if !ended || !requested {
            return Err(fail(
                bytes.len(),
                "stream requires one request and final END",
            ));
        }
    }
    let mut msl = String::from(
        "#include <metal_stdlib>\nusing namespace metal;\nstruct OrderedInst {uint op,dst,src,value;};\nconstant OrderedInst code[]={\n",
    );
    for [op, dst, src, value] in code {
        writeln!(msl, "{{{op}u,{dst}u,{src}u,{value}u}},").unwrap();
    }
    writeln!(
        msl,
        "}};\nconstant uint starts[3]={{{},{},{}}};\nconstant uint lengths[3]={{{},{},{}}};",
        starts[0], starts[1], starts[2], lengths[0], lengths[1], lengths[2]
    )
    .unwrap();
    msl.push_str(
        &include_str!("ordered_count.metal")
            .replace("STEP_BUDGET", &config.step_budget.to_string()),
    );
    Ok(CompiledOrderedCount {
        msl,
        lengths,
        budget: config.step_budget,
    })
}
