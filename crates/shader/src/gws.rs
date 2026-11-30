// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded GPU interpreter for three virtual Wave32 streams and two GWS resources.
//! AMD RDNA2 70648 §12.13 pp.191–193; scheduling order is synthetic, not AMD fairness.
use std::fmt::{self, Write};
use xenora_decoder::{Architecture, GwsOp, Instruction, MemoryControlOp, VectorSource};

const WORDS: usize = 160;
#[derive(Clone, Copy, Debug)]
pub struct GwsConfig {
    pub step_budget: u32,
}
#[derive(Debug, PartialEq, Eq)]
pub struct GwsCompileError(pub &'static str);
impl fmt::Display for GwsCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for GwsCompileError {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GwsStatus {
    Complete,
    Deadlock,
    BudgetExceeded,
    InvalidResourceState,
    InvalidValue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GwsResourceState {
    pub counter: u32,
    pub flag: bool,
    pub initialized: bool,
    pub queue_mask: u32,
    pub enqueued: u32,
    pub woken: u32,
    pub generations: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GwsWaveState {
    pub pc: u32,
    pub pending: bool,
    pub completed: bool,
    pub ended: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GwsReport {
    pub lanes: [[u32; 32]; 3],
    pub status: GwsStatus,
    pub steps: u32,
    pub resources: [GwsResourceState; 2],
    pub waves: [GwsWaveState; 3],
}
#[derive(Debug)]
pub struct CompiledGwsProgram {
    msl: String,
    lengths: [u32; 3],
    budget: u32,
}
impl CompiledGwsProgram {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    /// Packs inputs only; guest execution and every resource transition occur on GPU.
    pub fn pack_input(&self, input: &[[u32; 32]; 3]) -> Vec<u32> {
        let mut words = vec![0; WORDS];
        for (wave, lanes) in input.iter().enumerate() {
            words[wave * 32..wave * 32 + 32].copy_from_slice(lanes);
        }
        words
    }
    /// Parse native diagnostics without simulating guest execution.
    pub fn read_report(&self, words: &[u32]) -> Result<GwsReport, GwsCompileError> {
        if words.len() != WORDS {
            return Err(GwsCompileError("invalid GWS readback length"));
        }
        let status = match words[96] {
            0 => GwsStatus::Complete,
            1 => GwsStatus::Deadlock,
            2 => GwsStatus::BudgetExceeded,
            3 => GwsStatus::InvalidResourceState,
            4 => GwsStatus::InvalidValue,
            _ => return Err(GwsCompileError("invalid GWS status")),
        };
        if words[97] > self.budget || words[124..].iter().any(|v| *v != 0) {
            return Err(GwsCompileError("invalid GWS diagnostics"));
        }
        for slot in 0..2 {
            let b = 98 + slot * 7;
            if words[b] > 1024
                || words[b + 1] > 1
                || words[b + 2] > 1
                || words[b + 3] > 7
                || words[b + 4] > words[97]
                || words[b + 5] > words[b + 4]
                || words[b + 4] - words[b + 5] != words[b + 3].count_ones()
                || words[b + 6] > words[97] / 2
                || (slot == 0 && (words[b + 1] != 0 || words[b + 6] != 0))
                || (slot == 1 && (words[b] > 1 || words[b + 6] * 2 != words[b + 5]))
                || (words[b + 2] == 0 && words[b..b + 7].iter().any(|v| *v != 0))
            {
                return Err(GwsCompileError("invalid GWS resource diagnostics"));
            }
        }
        for (wave, length) in self.lengths.iter().enumerate() {
            let b = 112 + wave * 4;
            if words[b] > *length
                || words[b + 1..b + 4].iter().any(|v| *v > 1)
                || (words[b + 2] != 0 && words[b + 1] == 0)
                || (words[b + 3] != 0 && words[b + 1] != 0)
            {
                return Err(GwsCompileError("invalid GWS wave diagnostics"));
            }
        }
        // PCs count retired instructions; only a terminal fault adds an unretired attempt.
        // Sum after validating each PC against its bounded stream length.
        let retired: u32 = (0..3).map(|w| words[112 + w * 4]).sum();
        let fault_attempt = u32::from(matches!(
            status,
            GwsStatus::InvalidResourceState | GwsStatus::InvalidValue
        ));
        if words[97] != retired + fault_attempt {
            return Err(GwsCompileError("inconsistent GWS instruction accounting"));
        }
        if status != GwsStatus::Complete && (0..3).all(|w| words[115 + w * 4] == 1) {
            return Err(GwsCompileError(
                "noncomplete GWS report has all waves ended",
            ));
        }
        if words[101] & words[108] != 0 {
            return Err(GwsCompileError("overlapping GWS queues"));
        }
        for wave in 0..3 {
            let queued = (words[101] | words[108]) & (1 << wave) != 0;
            if queued != (words[113 + wave * 4] != 0 && words[114 + wave * 4] == 0) {
                return Err(GwsCompileError("inconsistent GWS pending queue"));
            }
        }
        if status == GwsStatus::Complete
            && (words[101] != 0
                || words[108] != 0
                || (0..3).any(|w| words[115 + w * 4] != 1 || words[112 + w * 4] != self.lengths[w]))
        {
            return Err(GwsCompileError("incomplete GWS success report"));
        }
        Ok(GwsReport {
            lanes: std::array::from_fn(|w| std::array::from_fn(|l| words[w * 32 + l])),
            status,
            steps: words[97],
            resources: std::array::from_fn(|r| {
                let b = 98 + r * 7;
                GwsResourceState {
                    counter: words[b],
                    flag: words[b + 1] != 0,
                    initialized: words[b + 2] != 0,
                    queue_mask: words[b + 3],
                    enqueued: words[b + 4],
                    woken: words[b + 5],
                    generations: words[b + 6],
                }
            }),
            waves: std::array::from_fn(|w| {
                let b = 112 + w * 4;
                GwsWaveState {
                    pc: words[b],
                    pending: words[b + 1] != 0,
                    completed: words[b + 2] != 0,
                    ended: words[b + 3] != 0,
                }
            }),
        })
    }
}
/// Compile three independently decoded straight-line streams for GPU interpretation.
pub fn compile_gws(
    architecture: Architecture,
    streams: [&[u8]; 3],
    config: GwsConfig,
) -> Result<CompiledGwsProgram, GwsCompileError> {
    if !(1..=4096).contains(&config.step_budget) {
        return Err(GwsCompileError("GWS budget must be 1..4096"));
    }
    let mut code = Vec::<[u32; 5]>::new();
    let mut starts = [0; 3];
    let mut lengths = [0; 3];
    let mut used = [false; 256];
    used[2] = true;
    used[3] = true;
    let mut gws_count = 0;
    let mut barrier_streams = [false; 3];
    for (wave, bytes) in streams.iter().enumerate() {
        if bytes.len() > 2048 {
            return Err(GwsCompileError("GWS stream exceeds 2048 bytes"));
        }
        let decoded = xenora_decoder::decode(architecture, bytes)
            .map_err(|_| GwsCompileError("GWS central decoding failed"))?;
        if decoded.len() > 256 {
            return Err(GwsCompileError("GWS stream exceeds 256 instructions"));
        }
        starts[wave] = code.len();
        lengths[wave] = decoded.len() as u32;
        let mut ready = [false; 256];
        ready[2] = true;
        ready[3] = true;
        let mut pending = false;
        let mut ended = false;
        for line in decoded {
            if ended {
                return Err(GwsCompileError("instruction after GWS stream END"));
            }
            let is_wait = matches!(
                line.instruction,
                Instruction::WaitLgkm
                    | Instruction::WaitLoad
                    | Instruction::WaitVmcnt
                    | Instruction::WaitStore
                    | Instruction::MemoryControl {
                        op: MemoryControlOp::WaitLgkm | MemoryControlOp::WaitExp,
                        ..
                    }
            );
            if pending && !is_wait {
                return Err(GwsCompileError(
                    "GWS pending request requires LGKM before other instructions",
                ));
            }
            let record = match line.instruction {
                Instruction::Gws {
                    op,
                    resource,
                    source,
                } => {
                    if resource > 1
                        || (op == GwsOp::Barrier && resource != 1)
                        || (!matches!(op, GwsOp::Init | GwsOp::Barrier) && resource != 0)
                    {
                        return Err(GwsCompileError("GWS fixed resource mode mismatch"));
                    }
                    if let Some(src) = source {
                        if src < 2 || !ready[usize::from(src)] {
                            return Err(GwsCompileError("GWS source uninitialized or reserved"));
                        }
                        used[usize::from(src)] = true;
                    }
                    barrier_streams[wave] |= op == GwsOp::Barrier;
                    pending = true;
                    gws_count += 1;
                    [
                        u32::from(op.opcode()),
                        0,
                        u32::from(source.unwrap_or(2)),
                        0,
                        u32::from(resource),
                    ]
                }
                Instruction::MoveB32 { dst, src } => {
                    let word = u32::from_le_bytes(
                        bytes[line.offset..line.offset + 4]
                            .try_into()
                            .expect("decoded word"),
                    );
                    if dst < 2 || word & 0xfe01fe00 != 0x7e000200 {
                        return Err(GwsCompileError("GWS requires plain vector MOV and dst>=2"));
                    }
                    used[usize::from(dst)] = true;
                    let record = match src {
                        VectorSource::Immediate(value) => [0, u32::from(dst), 2, value, 0],
                        VectorSource::Register(src) => {
                            if src < 2 || !ready[usize::from(src)] {
                                return Err(GwsCompileError(
                                    "GWS MOV source uninitialized or reserved",
                                ));
                            }
                            used[usize::from(src)] = true;
                            [1, u32::from(dst), u32::from(src), 0, 0]
                        }
                        VectorSource::Scalar(_) => {
                            return Err(GwsCompileError("GWS scalar sources unsupported"));
                        }
                    };
                    ready[usize::from(dst)] = true;
                    record
                }
                Instruction::WaitLgkm
                | Instruction::MemoryControl {
                    op: MemoryControlOp::WaitLgkm,
                    ..
                } => {
                    pending = false;
                    [2, 0, 2, 0, 0]
                }
                Instruction::WaitLoad
                | Instruction::WaitVmcnt
                | Instruction::WaitStore
                | Instruction::MemoryControl {
                    op: MemoryControlOp::WaitExp,
                    ..
                } => [3, 0, 2, 0, 0],
                Instruction::EndProgram => {
                    ended = true;
                    [4, 0, 2, 0, 0]
                }
                _ => return Err(GwsCompileError("instruction outside bounded GWS subset")),
            };
            code.push(record);
        }
        if !ended {
            return Err(GwsCompileError("GWS stream requires explicit END"));
        }
    }
    if barrier_streams.iter().filter(|v| **v).count() > 2 {
        return Err(GwsCompileError(
            "GWS permits at most two barrier-participating streams",
        ));
    }
    if gws_count == 0 {
        return Err(GwsCompileError("GWS program requires a resource operation"));
    }
    let mut remap = [0; 256];
    let mut registers = 0;
    for (r, present) in used.iter().enumerate() {
        if *present {
            remap[r] = registers;
            registers += 1;
        }
    }
    let mut msl = String::from(
        "#include <metal_stdlib>\nusing namespace metal;\nstruct GwsInst {uint op,dst,src,value,rid;};\nconstant GwsInst code[]={\n",
    );
    for [op, dst, src, value, rid] in code {
        let _ = writeln!(
            msl,
            "{{{op}u,{}u,{}u,{value}u,{rid}u}},",
            remap[dst as usize], remap[src as usize]
        );
    }
    msl.push_str("};\n");
    let _ = writeln!(
        msl,
        "constant uint starts[3]={{{},{},{}}};",
        starts[0], starts[1], starts[2]
    );
    let _ = writeln!(
        msl,
        "constant uint lengths[3]={{{},{},{}}};",
        lengths[0], lengths[1], lengths[2]
    );
    msl.push_str(
        &include_str!("gws.metal")
            .replace("REGISTER_COUNT", &registers.to_string())
            .replace("STEP_BUDGET", &config.step_budget.to_string()),
    );
    Ok(CompiledGwsProgram {
        msl,
        lengths,
        budget: config.step_budget,
    })
}
