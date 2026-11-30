// SPDX-License-Identifier: GPL-3.0-or-later

//! Verified compilation for Xenora's synthetic compute and graphics ABIs.

use std::fmt::{self, Write};

mod addtid_memory;
mod bvh;
mod clock;
mod image_lod;
pub use bvh::{BvhConfig, BvhLane, CompiledBvh, compile_bvh};
pub use clock::{ClockConfig, CompiledClock, compile_clock};
pub use image_lod::{CompiledImageLod, ImageLodClamp, ImageLodConfig, compile_image_lod};
mod division;
mod fp64_arithmetic;
mod fused_extra;
mod fused_math;
pub mod global_addtid;
mod graphics;
mod gws;
mod ordered_count;
pub use global_addtid::{CompiledGlobalAddtid, GlobalAddtidConfig, compile_global_addtid};
pub use ordered_count::{
    CompiledOrderedCount, OrderedCountConfig, OrderedCountError, OrderedCountReport,
    OrderedCountStatus, compile_ordered_count,
};
mod memory;
mod memory_guard;
mod sampled_memory;
pub use gws::{
    CompiledGwsProgram, GwsCompileError, GwsConfig, GwsReport, GwsResourceState, GwsStatus,
    GwsWaveState, compile_gws,
};
mod parameter_interpolation;
pub use parameter_interpolation::{
    CompiledParameterInterpolation, InterpolationLane, ParameterBankMode,
    ParameterInterpolationConfig, ParameterInterpolationError, ParameterLds,
    compile_parameter_interpolation,
};
mod shared_memory;
pub use shared_memory::{
    CompiledSharedMemory, SharedMemoryConfig, SharedMemoryError, compile_shared_memory,
};
pub const SHARED_ENTRY_POINT: &str = shared_memory::ENTRY_POINT;
mod wide_math;
pub use graphics::{
    CompiledGraphics, CompiledGraphics4, GraphicsArrayLayer, GraphicsExportType,
    GraphicsPipelineTypes, GraphicsPipelineTypes4, GraphicsSampleType, GraphicsStorageType,
    PIXEL_ENTRY_POINT, VERTEX_ENTRY_POINT, compile_graphics, compile_graphics_pipeline,
    compile_graphics_pipeline_typed, compile_graphics_pipeline_typed4,
};

pub use xenora_decoder::Architecture;
use xenora_decoder::{
    BufferLoadKind, DecodeError, DecodedInstruction, Instruction, PackedBinaryOp, ScalarSource,
    TypedVectorCompareOp, VectorBinary, VectorBinaryOp, VectorBitBinaryOp, VectorClampOp,
    VectorCompareOp, VectorMadSadOp, VectorProductOp, VectorSource, VectorTernaryOp, VectorUnaryOp,
};

/// SGPR index of `vcc_lo`.
const VCC_LO: usize = 106;
/// SGPR index of `vcc_hi`.
const VCC_HI: usize = 107;

/// Entry point of all kernels produced by this compiler.
pub const ENTRY_POINT: &str = "xenora_compute";
const MAX_CODE_BYTES: usize = 1024;

/// Dispatch population available to guest wave operations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaveLaunch {
    #[default]
    PartialAllowed,
    FullWavesRequired,
}

/// Compatibility re-export, including variant imports.
pub use WaveLaunch as Wave32Launch;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaveSize {
    #[default]
    Wave32,
    Wave64,
}
impl WaveSize {
    fn lanes(self) -> u32 {
        if self == Self::Wave64 { 64 } else { 32 }
    }
    fn full_mask(self) -> u64 {
        if self == Self::Wave64 {
            u64::MAX
        } else {
            u32::MAX as u64
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaveConfig {
    pub size: WaveSize,
    pub launch: WaveLaunch,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CompileOptions {
    pub wave32_launch: Wave32Launch,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LaunchError(pub &'static str);
impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for LaunchError {}

#[derive(Debug)]
pub struct CompiledShader {
    config: WaveConfig,
    frame_words: usize,
    memory_guard: Vec<memory_guard::Step>,
    pub disassembly: String,
    pub ir: String,
    pub msl: String,
}

impl CompiledShader {
    /// Validate immutable launch metadata and numerical input restrictions.
    pub fn validate_input(&self, input: &[u32]) -> Result<(), LaunchError> {
        self.validate_launch(input.len())?;
        memory_guard::validate(&self.memory_guard, input, self.frame_words)
    }
    pub fn validate_launch(&self, word_count: usize) -> Result<(), LaunchError> {
        let limit = if self.frame_words == memory::LARGE_LOCAL_FRAME_WORDS {
            128 * self.frame_words
        } else {
            4096
        };
        if !(1..=limit).contains(&word_count) {
            return Err(LaunchError(
                if self.frame_words == memory::LARGE_LOCAL_FRAME_WORDS {
                    "large local input must contain 1..=33792 words"
                } else {
                    "input word count must be in 1..=4096"
                },
            ));
        }
        if !word_count.is_multiple_of(self.frame_words) {
            return Err(LaunchError("input must contain complete memory frames"));
        }
        let lane_count = word_count / self.frame_words;
        if self.config.launch == WaveLaunch::FullWavesRequired
            && !lane_count.is_multiple_of(self.config.size.lanes() as usize)
        {
            return Err(LaunchError(if self.frame_words != 1 {
                "full memory wave launch requires a multiple of the wave size in logical frames"
            } else if self.config.size == WaveSize::Wave64 {
                "full Wave64 launch requires a multiple of 64 words"
            } else {
                "full Wave32 launch requires a multiple of 32 words"
            }));
        }
        Ok(())
    }
    /// Input/output words per logical lane (24 normally; 264 for wide-stride local memory).
    pub fn memory_frame_words(&self) -> usize {
        self.frame_words
    }
    pub fn wave_config(&self) -> WaveConfig {
        self.config
    }
    pub fn launch_policy(&self) -> WaveLaunch {
        self.config.launch
    }
    pub fn wave32_launch(&self) -> Wave32Launch {
        self.config.launch
    }
}

#[derive(Debug)]
pub enum CompileError {
    InvalidLength {
        bytes: usize,
    },
    Decode(DecodeError),
    GraphicsStage {
        stage: &'static str,
        error: Box<CompileError>,
    },
    GraphicsLink {
        reason: &'static str,
    },
    Verify {
        offset: usize,
        reason: &'static str,
    },
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { bytes } => write!(
                formatter,
                "fixture length must be a nonzero multiple of four up to {MAX_CODE_BYTES} bytes, got {bytes}"
            ),
            Self::Decode(error) => error.fmt(formatter),
            Self::GraphicsStage { stage, error } => write!(formatter, "{stage} shader: {error}"),
            Self::GraphicsLink { reason } => write!(formatter, "graphics linking: {reason}"),
            Self::Verify { offset, reason } => {
                write!(
                    formatter,
                    "shader verification at byte 0x{offset:x}: {reason}"
                )
            }
        }
    }
}

impl std::error::Error for CompileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Decode(error) => Some(error),
            Self::GraphicsStage { error, .. } => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Value(usize);

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "t{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MaskCondition {
    Zero,
    NonZero,
}

impl MaskCondition {
    fn suffix(self) -> &'static str {
        match self {
            Self::Zero => "vccz",
            Self::NonZero => "vccnz",
        }
    }

    fn fallthrough_test(self) -> &'static str {
        match self {
            Self::Zero => "!=",
            Self::NonZero => "==",
        }
    }
}

#[derive(Clone, Copy)]
// hi=None means the Wave32 zero test ignores HI, never an unknown Wave64 half.
struct MaskValue {
    lo: Value,
    hi: Option<Value>,
}
impl MaskValue {
    fn expression(self, name: &dyn Fn(Value) -> String) -> String {
        match self.hi {
            Some(hi) => format!("({} | {})", name(self.lo), name(hi)),
            None => name(self.lo),
        }
    }
}
impl fmt::Display for MaskValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.expression(&|v| v.to_string()))
    }
}
fn mask_test(mask: u64, lane: &str, wave: WaveSize) -> String {
    if wave == WaveSize::Wave32 {
        format!("((0x{mask:08x}u >> {lane}) & 1u) != 0u")
    } else {
        format!(
            "(((({lane}) < 32u ? 0x{:08x}u : 0x{:08x}u) >> (({lane}) & 31u)) & 1u) != 0u",
            mask as u32,
            (mask >> 32) as u32
        )
    }
}

#[derive(Clone, Copy)]
enum GatherSelection {
    Address { value: Value, offset: u16 },
    Table([u8; 32]),
}

fn swizzle_table(offset: u16) -> [u8; 32] {
    std::array::from_fn(|i| {
        let i = i as u32;
        let o = u32::from(offset);
        let mask = o & 31;
        let selected = if o >= 0xe000 {
            ((i.reverse_bits() >> 27) >> mask.count_ones()) | (i & mask)
        } else if o >= 0xc000 {
            let rotate = (o >> 5) & 31;
            let rotated = if o & 0x400 == 0 {
                i.wrapping_add(rotate)
            } else {
                i.wrapping_sub(rotate)
            };
            (i & mask) | (rotated & !mask)
        } else if o & 0x8000 != 0 {
            (i & !3) | ((o >> (2 * (i & 3))) & 3)
        } else {
            ((i & mask) | ((o >> 5) & 31)) ^ ((o >> 10) & 31)
        };
        (selected & 31) as u8
    })
}

#[derive(Clone, Copy)]
enum Op {
    Scatter {
        address: Value,
        data: Value,
        offset: u16,
        exec: u64,
    },
    Gather {
        source: Value,
        selection: GatherSelection,
        exec: u64,
    },
    Load(Option<BufferLoadKind>),
    ReadLane {
        source: Value,
        selector: Value,
    },
    /// Captured scalar selector/data; only the selected guest lane changes.
    WriteLane {
        selector: Value,
        data: Value,
        old: Value,
    },
    // Parts: 0 select, 1 sum, 2 carry, 3 difference, 4 borrow.
    MaskArithmetic {
        part: u8,
        a: Value,
        b: Value,
        vcc: u64,
    },
    Constant(u32),
    Binary(Binary, Value, Value),
    Unary(VectorUnaryOp, Value),
    Product(VectorProductOp, Value, Value),
    BitBinary(VectorBitBinaryOp, Value, Value),
    Ternary(VectorTernaryOp, Value, Value, Value),
    Fp64Part(u16, bool, [Value; 6]),
    DivisionPart(u16, usize, [Value; 8]),
    MadSad(VectorMadSadOp, bool, Value, Value, Value),
    SadPart(u16, usize, [Value; 4]),
    Mad64Part(bool, usize, [Value; 4]),
    MergeExec {
        mask: MaskValue,
        active: Value,
        inactive: Value,
    },
    MergeLanes {
        mask: u64,
        active: Value,
        inactive: Value,
    },
    Store(Value),
    ScalarBranch {
        target: usize,
        taken: bool,
    },
    /// One 32-bit projection of VOPC: bit n tests guest lane half+n.
    /// The value is wave-uniform; every thread computes it for its own wave.
    LaneMask {
        op: TypedVectorCompareOp,
        src0: Value,
        src1: Value,
        src0_hi: Option<Value>,
        src1_hi: Option<Value>,
        exec: u64,
        half: u32,
    },
    /// Conditional branch on the configured-width VCC pair (IR annotation only).
    RuntimeBranch {
        condition: MaskCondition,
        mask: MaskValue,
        target: usize,
    },
    /// Select fall-through or pre-branch state according to the branch polarity.
    JoinVcc {
        condition: MaskCondition,
        mask: MaskValue,
        fallthrough: Value,
        taken: Value,
    },
}

impl Op {
    fn operands(self) -> Vec<Value> {
        match self {
            Self::Scatter { address, data, .. } => vec![address, data],
            Self::Gather {
                source, selection, ..
            } => match selection {
                GatherSelection::Address { value, .. } => vec![source, value],
                GatherSelection::Table(_) => vec![source],
            },
            Self::Load(_) | Self::Constant(_) | Self::ScalarBranch { .. } => Vec::new(),
            Self::MaskArithmetic { a, b, .. } => vec![a, b],
            Self::Binary(_, left, right) => vec![left, right],
            Self::ReadLane { source, selector } => vec![source, selector],
            Self::WriteLane {
                selector,
                data,
                old,
            } => vec![selector, data, old],
            Self::Unary(_, source) => vec![source],
            Self::Product(_, a, b) => vec![a, b],
            Self::BitBinary(_, a, b) => vec![a, b],
            Self::DivisionPart(_, _, args) => args.to_vec(),
            Self::Fp64Part(_, _, args) => args.to_vec(),
            Self::Ternary(_, a, b, c) => vec![a, b, c],
            Self::SadPart(_, _, values) | Self::Mad64Part(_, _, values) => values.to_vec(),
            Self::MadSad(_, _, a, b, c) => vec![a, b, c],
            Self::MergeLanes {
                active, inactive, ..
            } => vec![active, inactive],
            Self::MergeExec {
                mask,
                active,
                inactive,
            } => [active, inactive, mask.lo]
                .into_iter()
                .chain(mask.hi)
                .collect(),
            Self::Store(value) => vec![value],
            Self::LaneMask {
                src0,
                src1,
                src0_hi,
                src1_hi,
                ..
            } => [src0, src1]
                .into_iter()
                .chain(src0_hi)
                .chain(src1_hi)
                .collect(),
            Self::RuntimeBranch { mask, .. } => std::iter::once(mask.lo).chain(mask.hi).collect(),
            Self::JoinVcc {
                mask,
                fallthrough,
                taken,
                ..
            } => [fallthrough, taken, mask.lo]
                .into_iter()
                .chain(mask.hi)
                .collect(),
        }
    }

    /// The MSL expression of a per-thread value, with operand names, the
    /// dispatch index and the lane given by the caller.
    fn expression(
        self,
        name: &dyn Fn(Value) -> String,
        index: &str,
        lane: &str,
        wave: WaveSize,
    ) -> String {
        match self {
            Self::Load(kind) => {
                let word = format!("input[{index}]");
                // The synthetic ABI keeps a four-byte stride for every load kind.
                // Unsigned subtraction sign-extends without signed overflow or narrowing casts.
                match kind {
                    None => word,
                    Some(BufferLoadKind::Ubyte) => format!("({word} & 0xffu)"),
                    Some(BufferLoadKind::Sbyte) => format!("(({word} & 0xffu) ^ 0x80u) - 0x80u"),
                    Some(BufferLoadKind::Ushort) => format!("({word} & 0xffffu)"),
                    Some(BufferLoadKind::Sshort) => {
                        format!("(({word} & 0xffffu) ^ 0x8000u) - 0x8000u")
                    }
                }
            }
            Self::MaskArithmetic { part, a, b, vcc } => {
                let (a, b) = (name(a), name(b));
                let bit = mask_test(vcc, lane, wave);
                match part {
                    0 => format!("(({bit}) ? ({b}) : ({a}))"),
                    1 => format!("(({a}) + ({b}) + uint({bit}))"),
                    2 => format!("uint((ulong({a}) + ulong({b}) + ulong({bit})) > 0xfffffffful)"),
                    3 => format!("(({a}) - ({b}) - uint({bit}))"),
                    4 => format!("uint((ulong({b}) + ulong({bit})) > ulong({a}))"),
                    _ => unreachable!(),
                }
            }
            Self::Constant(value) => format!("0x{value:08x}u"),
            Self::Unary(op, source) => vector_unary_expression(op, &name(source)),
            Self::Product(op, a, b) => vector_product_expression(op, &name(a), &name(b)),
            Self::BitBinary(op, a, b) => {
                let (a, b) = (name(a), name(b));
                if wave == WaveSize::Wave64 {
                    match op {
                        VectorBitBinaryOp::MbcntLoU32B32 => {
                            return format!(
                                "popcount(({a}) & (({lane}) >= 32u ? 0xffffffffu : ((1u << (({lane}) & 31u)) - 1u))) + ({b})"
                            );
                        }
                        VectorBitBinaryOp::MbcntHiU32B32 => {
                            return format!(
                                "popcount(({a}) & (({lane}) <= 32u ? 0u : ((1u << (({lane}) & 31u)) - 1u))) + ({b})"
                            );
                        }
                        _ => {}
                    }
                }
                vector_bit_binary_expression(op, &a, &b, lane)
            }
            Self::DivisionPart(op, part, args) => {
                let args = args.map(name);
                let pair =
                    |i: usize| format!("ulong({}) | (ulong({}) << 32u)", args[i], args[i + 1]);
                let carry = if op >= 367 {
                    format!(
                        "(((({lane}) < 32u ? {} : {}) >> (({lane}) & 31u)) & 1u) != 0u",
                        args[6], args[7]
                    )
                } else {
                    "false".into()
                };
                let field = if part == 2 { ".y" } else { ".x" };
                format!(
                    "uint(xenora_division({op}u, {}, {}, {}, {carry}){field}{})",
                    pair(0),
                    pair(2),
                    pair(4),
                    if part == 1 { " >> 32u" } else { "" }
                )
            }
            Self::Fp64Part(op, high, args) => fp64_expression(op, high, args.map(name)),
            Self::Ternary(op, a, b, c) => {
                vector_ternary_expression(op, &name(a), &name(b), &name(c))
            }
            Self::Mad64Part(signed, part, values) => {
                let [a, b, lo, hi] = values.map(name);
                // The 32x32 signed product fits in long. Add in ulong to avoid
                // signed overflow; explicitly recover bit 64 of the extended sum.
                let product = if signed {
                    format!("ulong(long(as_type<int>({a})) * long(as_type<int>({b})))")
                } else {
                    format!("(ulong({a}) * ulong({b}))")
                };
                let acc = format!("(ulong({lo}) | (ulong({hi}) << 32u))");
                let sum = format!("({product} + {acc})");
                match part {
                    0 => format!("uint({sum})"),
                    1 => format!("uint({sum} >> 32u)"),
                    _ if signed => format!(
                        "(uint({sum} < {product}) ^ uint({product} >> 63u) ^ ({hi} >> 31u))"
                    ),
                    _ => format!("uint({sum} < {product})"),
                }
            }
            Self::SadPart(opcode, part, values) => {
                let [lo, hi, reference, acc] = values.map(&name);
                let sum = |window: usize, initial: String| {
                    let mut terms = vec![initial];
                    for byte in 0..4 {
                        let shift = (window + byte) * 8;
                        let source = if shift < 32 { &lo } else { &hi };
                        let a = format!("(({source} >> {}u) & 255u)", shift % 32);
                        let b = format!("(({reference} >> {}u) & 255u)", byte * 8);
                        let diff = format!("(max({a}, {b}) - min({a}, {b}))");
                        terms.push(if opcode == 370 {
                            diff
                        } else {
                            format!("({b} == 0u ? 0u : {diff})")
                        });
                    }
                    format!("({})", terms.join(" + "))
                };
                if opcode == 373 {
                    sum(part, acc)
                } else {
                    let low = sum(part * 2, format!("({acc} & 65535u)"));
                    let high = sum(part * 2 + 1, format!("({acc} >> 16u)"));
                    format!("(({low} & 65535u) | (({high} & 65535u) << 16u))")
                }
            }
            Self::MadSad(op, clamp, a, b, c) => {
                mad_sad_expression(op, clamp, &name(a), &name(b), &name(c))
            }
            Self::Binary(operator, left, right) => {
                let (left, right) = (name(left), name(right));
                let (_, symbol) = operator.operator();
                match operator {
                    Binary::FloatAdd | Binary::FloatMul => format!(
                        "as_type<uint>(as_type<float>({left}) {symbol} as_type<float>({right}))"
                    ),
                    Binary::ArithmeticShiftRight => {
                        format!("as_type<uint>(as_type<int>({left}) {symbol} ({right} & 31u))")
                    }
                    Binary::ShiftLeft | Binary::ShiftRight => {
                        format!("{left} {symbol} ({right} & 31u)")
                    }
                    Binary::Vector(operation) => vector_expression(operation, &left, &right),
                    Binary::Packed(op) => packed_expression(op, &left, &right),
                    Binary::Clamped(op) => clamped_expression(op, &left, &right),
                    _ => format!("{left} {symbol} {right}"),
                }
            }
            Self::WriteLane {
                selector,
                data,
                old,
            } => format!(
                "({lane}) == ({} & {}u) ? {} : {}",
                name(selector),
                wave.lanes() - 1,
                name(data),
                name(old)
            ),
            Self::MergeLanes {
                mask,
                active,
                inactive,
            } => format!(
                "{} ? {} : {}",
                mask_test(mask, lane, wave),
                name(active),
                name(inactive)
            ),
            Self::MergeExec {
                mask,
                active,
                inactive,
            } => {
                let bits = match mask.hi {
                    Some(hi) => format!("(({lane}) < 32u ? {} : {})", name(mask.lo), name(hi)),
                    None => name(mask.lo),
                };
                format!(
                    "((({bits}) >> (({lane}) & 31u)) & 1u) != 0u ? {} : {}",
                    name(active),
                    name(inactive)
                )
            }
            Self::JoinVcc {
                condition,
                mask,
                fallthrough,
                taken,
            } => format!(
                "{} {} 0u ? {} : {}",
                mask.expression(name),
                condition.fallthrough_test(),
                name(fallthrough),
                name(taken)
            ),
            Self::Scatter { .. }
            | Self::Gather { .. }
            | Self::ReadLane { .. }
            | Self::Store(_)
            | Self::ScalarBranch { .. }
            | Self::LaneMask { .. }
            | Self::RuntimeBranch { .. } => unreachable!("not a per-thread expression"),
        }
    }
}

fn compare_expression(op: TypedVectorCompareOp, left: &str, right: &str) -> String {
    let opcode = op.comparison_opcode();
    if matches!(opcode, 136 | 143 | 168) {
        let (magnitude, infinity, normal, quiet, sign) = if opcode == 143 {
            ("0x7fffu", "0x7c00u", "0x400u", "0x200u", "0x8000u")
        } else if opcode == 168 {
            (
                "0x7ffffffffffffffful",
                "0x7ff0000000000000ul",
                "0x10000000000000ul",
                "0x8000000000000ul",
                "0x8000000000000000ul",
            )
        } else {
            (
                "0x7fffffffu",
                "0x7f800000u",
                "0x800000u",
                "0x400000u",
                "0x80000000u",
            )
        };
        let abs = format!("(({left}) & {magnitude})");
        let negative = format!("((({left}) & {sign}) != 0u)");
        let class = format!(
            "({abs} > {infinity} ? ((({left}) & {quiet}) != 0u ? 1u : 0u) : \
             {abs} == {infinity} ? ({negative} ? 2u : 9u) : \
             {abs} == 0u ? ({negative} ? 5u : 6u) : \
             {abs} < {normal} ? ({negative} ? 4u : 7u) : ({negative} ? 3u : 8u))"
        );
        return format!("((({right}) >> {class}) & 1u) != 0u");
    }
    if op.is_pair() {
        let float = (32..=47).contains(&opcode);
        let predicate = if float { opcode - 32 } else { opcode & 7 };
        if predicate == 0 {
            return "false".into();
        }
        if predicate == (if float { 15 } else { 7 }) {
            return "true".into();
        }
        if float {
            let ordered = format!(
                "((({left}) & 0x7ffffffffffffffful) <= 0x7ff0000000000000ul && \
                 (({right}) & 0x7ffffffffffffffful) <= 0x7ff0000000000000ul)"
            );
            if predicate == 7 {
                return ordered;
            }
            if predicate == 8 {
                return format!("!{ordered}");
            }
            let relation = if predicate > 8 {
                15 - predicate
            } else {
                predicate
            };
            let symbol = ["", "<", "==", "<=", ">", "!=", ">="][relation as usize];
            let key = |v: &str| {
                let v = format!("((({v}) & 0x7ffffffffffffffful) == 0ul ? 0ul : ({v}))");
                format!(
                    "(({v}) ^ ((({v}) & 0x8000000000000000ul) != 0ul ? 0xfffffffffffffffful : 0x8000000000000000ul))"
                )
            };
            let comparison = format!("({ordered} && {} {symbol} {})", key(left), key(right));
            return if predicate > 8 {
                format!("!{comparison}")
            } else {
                comparison
            };
        }
        let symbol = ["", "<", "==", "<=", ">", "!=", ">="][predicate as usize];
        return if (160..=167).contains(&opcode) {
            format!("as_type<long>({left}) {symbol} as_type<long>({right})")
        } else {
            format!("{left} {symbol} {right}")
        };
    }
    if !(16..200).contains(&opcode) {
        let half = opcode >= 200;
        let predicate = if half {
            if opcode < 208 {
                opcode - 200
            } else {
                opcode - 224
            }
        } else {
            opcode
        };
        if predicate == 0 {
            return "false".into();
        }
        if predicate == 15 {
            return "true".into();
        }
        // Compare IEEE bit patterns, retaining subnormals and treating signed
        // zeros equally regardless of the host floating-point execution mode.
        let widen = |v: &str| {
            if half {
                format!("(({v}) << 16u)")
            } else {
                format!("({v})")
            }
        };
        let left = widen(left);
        let right = widen(right);
        // Binary16 has five exponent bits; after shifting, infinity is 0x7c000000.
        let infinity = if half { "0x7c000000u" } else { "0x7f800000u" };
        let ordered = format!(
            "(({left} & 0x7fffffffu) <= {infinity} && ({right} & 0x7fffffffu) <= {infinity})"
        );
        if predicate == 7 {
            return ordered;
        }
        if predicate == 8 {
            return format!("!{ordered}");
        }
        let relation = if predicate > 8 {
            15 - predicate
        } else {
            predicate
        };
        let symbol = ["", "<", "==", "<=", ">", "!=", ">="][relation as usize];
        let canonical = |v: &str| format!("((({v}) & 0x7fffffffu) == 0u ? 0u : ({v}))");
        let key = |v: &str| {
            let v = canonical(v);
            format!("(({v}) ^ ((({v}) & 0x80000000u) != 0u ? 0xffffffffu : 0x80000000u))")
        };
        let comparison = format!("({ordered} && {} {symbol} {})", key(&left), key(&right));
        return if predicate > 8 {
            format!("!{comparison}")
        } else {
            comparison
        };
    }
    let predicate = opcode & 7;
    if predicate == 0 {
        return "false".into();
    }
    if predicate == 7 {
        return "true".into();
    }
    let symbol = ["", "<", "==", "<=", ">", "!=", ">="][predicate as usize];
    if (137..=142).contains(&opcode) {
        format!("as_type<int>({left} << 16u) {symbol} as_type<int>({right} << 16u)")
    } else if (169..=174).contains(&opcode) {
        format!("({left} & 0xffffu) {symbol} ({right} & 0xffffu)")
    } else if opcode < 136 {
        format!("as_type<int>({left}) {symbol} as_type<int>({right})")
    } else {
        format!("{left} {symbol} {right}")
    }
}

#[derive(Clone, Copy)]
enum Binary {
    Add,
    ShiftLeft,
    ShiftRight,
    ArithmeticShiftRight,
    And,
    Or,
    Xor,
    FloatAdd,
    FloatMul,
    /// A registry VOP2 integer operation, lowered by its typed template.
    Vector(VectorBinary),
    Clamped(VectorClampOp),
    Packed(PackedBinaryOp),
}

impl Binary {
    fn operator(self) -> (&'static str, &'static str) {
        match self {
            Self::Add => ("add.u32", "+"),
            Self::ShiftLeft => ("lshl.b32", "<<"),
            Self::ShiftRight => ("lshr.b32", ">>"),
            Self::ArithmeticShiftRight => ("ashr.i32", ">>"),
            Self::And => ("and.b32", "&"),
            Self::Or => ("or.b32", "|"),
            Self::Xor => ("xor.b32", "^"),
            Self::FloatAdd => ("add.f32", "+"),
            Self::FloatMul => ("mul.f32", "*"),
            Self::Packed(op) => (op.mnemonic(), ""),
            Self::Clamped(op) => (op.mnemonic(), ""),
            Self::Vector(operation) => (
                match operation {
                    VectorBinary::Add => "add.u32",
                    VectorBinary::Sub => "sub.u32",
                    VectorBinary::Xnor => "xnor.b32",
                    VectorBinary::MinSigned => "min.i32",
                    VectorBinary::MinUnsigned => "min.u32",
                    VectorBinary::MaxSigned => "max.i32",
                    VectorBinary::MaxUnsigned => "max.u32",
                    VectorBinary::Mul24Signed => "mul24.i32",
                    VectorBinary::Mul24Unsigned => "mul24.u32",
                    VectorBinary::MulHi24Signed => "mulhi24.i32",
                    VectorBinary::MulHi24Unsigned => "mulhi24.u32",
                },
                "",
            ),
        }
    }
}

/// The MSL template of each per-lane registry operation. Integer arithmetic is
/// on `uint` (wrapping); signed forms reinterpret with `as_type`, and the
/// 24-bit forms sign-extend bit 23 with a shift pair or mask to 24 bits first.
fn vector_expression(operation: VectorBinary, left: &str, right: &str) -> String {
    let int = |value: &str| format!("as_type<int>({value})");
    let i24 = |value: &str| format!("(as_type<int>({value} << 8u) >> 8)");
    let u24 = |value: &str| format!("({value} & 0x00ffffffu)");
    match operation {
        VectorBinary::Add => format!("{left} + {right}"),
        VectorBinary::Sub => format!("{left} - {right}"),
        VectorBinary::Xnor => format!("~({left} ^ {right})"),
        VectorBinary::MinSigned => format!("as_type<uint>(min({}, {}))", int(left), int(right)),
        VectorBinary::MinUnsigned => format!("min({left}, {right})"),
        VectorBinary::MaxSigned => format!("as_type<uint>(max({}, {}))", int(left), int(right)),
        VectorBinary::MaxUnsigned => format!("max({left}, {right})"),
        // The low 32 bits of a product do not depend on signedness, so the
        // sign-extended factors multiply as wrapping uint.
        VectorBinary::Mul24Signed => format!(
            "as_type<uint>({}) * as_type<uint>({})",
            i24(left),
            i24(right)
        ),
        VectorBinary::Mul24Unsigned => format!("{} * {}", u24(left), u24(right)),
        VectorBinary::MulHi24Signed => {
            format!("as_type<uint>(mulhi({}, {}))", i24(left), i24(right))
        }
        VectorBinary::MulHi24Unsigned => format!("mulhi({}, {})", u24(left), u24(right)),
    }
}

// Integer saturation is applied to the mathematical result before narrowing.
// Products use low/high32 words instead of requiring Metal64-bit arithmetic.
// AMD RDNA2 12.10: mask each lane before packing; no carry crosses bit15.
fn packed_expression(op: PackedBinaryOp, a: &str, b: &str) -> String {
    use PackedBinaryOp::*;
    [0, 16]
        .into_iter()
        .map(|shift| {
            let x = format!("((({a}) >> {shift}u) & 65535u)");
            let y = format!("((({b}) >> {shift}u) & 65535u)");
            let sx = format!("(as_type<int>({x} << 16u) >> 16u)");
            let sy = format!("(as_type<int>({y} << 16u) >> 16u)");
            let value = match op {
                MulU16 => format!("{x} * {y}"),
                AddI16 | AddU16 => format!("{x} + {y}"),
                SubI16 | SubU16 => format!("{x} - {y}"),
                LshlB16 => format!("{y} << ({x} & 15u)"),
                LshrB16 => format!("{y} >> ({x} & 15u)"),
                AshrI16 => format!("as_type<uint>({sy} >> ({x} & 15u))"),
                MaxI16 => format!("as_type<uint>(max({sx}, {sy}))"),
                MinI16 => format!("as_type<uint>(min({sx}, {sy}))"),
                MaxU16 => format!("max({x}, {y})"),
                MinU16 => format!("min({x}, {y})"),
            };
            format!("((({value}) & 65535u) << {shift}u)")
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

fn clamped_expression(op: VectorClampOp, a: &str, b: &str) -> String {
    match op {
        VectorClampOp::AddU32 => {
            format!("(({a}) > (0xffffffffu - ({b})) ? 0xffffffffu : (({a}) + ({b})))")
        }
        VectorClampOp::AddI32 => {
            // Signed addition overflows when equal operand signs change in the sum.
            let sum = format!("(({a}) + ({b}))");
            format!(
                "(((~(({a}) ^ ({b})) & (({a}) ^ {sum}) & 0x80000000u) != 0u) ? ((({a}) & 0x80000000u) != 0u ? 0x80000000u : 0x7fffffffu) : {sum})"
            )
        }
        VectorClampOp::SubI32 => {
            // Subtraction overflows iff the operands differ in sign and the
            // wrapped result differs in sign from the minuend. All math is uint.
            let difference = format!("(({a}) - ({b}))");
            format!(
                "((((({a}) ^ ({b})) & (({a}) ^ {difference}) & 0x80000000u) != 0u) ? ((({a}) & 0x80000000u) != 0u ? 0x80000000u : 0x7fffffffu) : {difference})"
            )
        }
        VectorClampOp::SubU32 => format!("(({a}) < ({b}) ? 0u : (({a}) - ({b})))"),
        VectorClampOp::SubrevU32 => format!("(({b}) < ({a}) ? 0u : (({b}) - ({a})))"),
        VectorClampOp::MulU24 => {
            let low = vector_expression(VectorBinary::Mul24Unsigned, a, b);
            let high = vector_expression(VectorBinary::MulHi24Unsigned, a, b);
            format!("(({high}) != 0u ? 0xffffffffu : ({low}))")
        }
        VectorClampOp::MulI24 => {
            let low = vector_expression(VectorBinary::Mul24Signed, a, b);
            let high = vector_expression(VectorBinary::MulHi24Signed, a, b);
            let limit =
                format!("(((({a}) ^ ({b})) & 0x00800000u) != 0u ? 0x80000000u : 0x7fffffffu)");
            format!("(({high}) == (0u - (({low}) >> 31u)) ? ({low}) : {limit})")
        }
    }
}

// AMD RDNA2 section 12.8: integer unary results preserve all condition/mask state.
// Signed FFBH counts leading sign bits including the sign bit itself.
fn vector_unary_expression(op: VectorUnaryOp, source: &str) -> String {
    use VectorUnaryOp::*;
    match op {
        NotB32 => format!("~({source})"),
        BfrevB32 => format!("reverse_bits({source})"),
        FfbhU32 => format!("(({source}) == 0u) ? 0xffffffffu : clz({source})"),
        FfblB32 => format!("(({source}) == 0u) ? 0xffffffffu : ctz({source})"),
        FfbhI32 => {
            let differing = format!("(({source}) ^ (0u - (({source}) >> 31u)))");
            format!("({differing} == 0u) ? 0xffffffffu : clz({differing})")
        }
    }
}

// Return the existing arithmetic primitive and whether assembly sources reverse.
fn alias_binary(op: VectorBinaryOp) -> (Binary, bool) {
    match op {
        VectorBinaryOp::Packed(op) => (Binary::Packed(op), false),
        VectorBinaryOp::Alu(op) => (Binary::Vector(op.lowering()), op.swaps_sources()),
        // RDNA2 pp185,187: signed add/subtract without carry. Unsigned math preserves wrapping bits.
        VectorBinaryOp::AddNcI32 => (Binary::Vector(VectorBinary::Add), false),
        VectorBinaryOp::SubNcI32 => (Binary::Vector(VectorBinary::Sub), false),
        VectorBinaryOp::AndB32 => (Binary::And, false),
        VectorBinaryOp::OrB32 => (Binary::Or, false),
        VectorBinaryOp::XorB32 => (Binary::Xor, false),
        VectorBinaryOp::LshlrevB32 => (Binary::ShiftLeft, true),
        VectorBinaryOp::LshrrevB32 => (Binary::ShiftRight, true),
        VectorBinaryOp::AshrrevI32 => (Binary::ArithmeticShiftRight, true),
    }
}

fn vector_product_expression(op: VectorProductOp, a: &str, b: &str) -> String {
    match op {
        VectorProductOp::MulLoU32 => format!("({a}) * ({b})"),
        VectorProductOp::MulHiU32 => format!("mulhi({a}, {b})"),
        VectorProductOp::MulHiI32 => {
            format!("as_type<uint>(mulhi(as_type<int>({a}), as_type<int>({b})))")
        }
    }
}
fn vector_bit_binary_expression(op: VectorBitBinaryOp, a: &str, b: &str, lane: &str) -> String {
    match op {
        VectorBitBinaryOp::BfmB32 => format!("((1u << (({a}) & 31u)) - 1u) << (({b}) & 31u)"),
        VectorBitBinaryOp::BcntU32B32 => format!("popcount({a}) + ({b})"),
        // AMD RDNA2 ISA §12.12: EXEC gates writes, not the counted SRC0 bits.
        // Callers supply a logical Wave32 lane, so this never shifts by 32.
        VectorBitBinaryOp::MbcntLoU32B32 => {
            format!("popcount(({a}) & ((1u << ({lane})) - 1u)) + ({b})")
        }
        VectorBitBinaryOp::MbcntHiU32B32 => format!("({b})"),
    }
}
// Bit-exact FP32 integral rounding: preserved subnormals, signed zero and infinity;
// IEEE NaNs retain sign/payload and are quieted. No host floating-point mode dependence.
fn float_round_helper(decoded: &[DecodedInstruction]) -> &'static str {
    if decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::VectorTernary {
                op: VectorTernaryOp::TruncF32 { .. }
                    | VectorTernaryOp::CeilF32 { .. }
                    | VectorTernaryOp::RoundEvenF32 { .. }
                    | VectorTernaryOp::FloorF32 { .. },
                ..
            }
        )
    }) {
        FLOAT_ROUND_MSL
    } else {
        ""
    }
}
const FLOAT_ROUND_MSL: &str = r#"
inline uint xenora_round_f32(uint x, uint mode) {
    uint sign = x & 0x80000000u, mag = x & 0x7fffffffu;
    if (mag > 0x7f800000u) return x | 0x00400000u;
    if (mag >= 0x4b000000u) return x;
    if (mag < 0x3f800000u) {
        bool one = (mode == 1u && sign == 0u && mag != 0u)
                || (mode == 3u && sign != 0u && mag != 0u)
                || (mode == 2u && mag > 0x3f000000u);
        return sign | (one ? 0x3f800000u : 0u);
    }
    uint step = 1u << (150u - (mag >> 23u));
    uint fraction = mag & (step - 1u), base = mag & ~(step - 1u);
    bool up = (mode == 1u && sign == 0u && fraction != 0u)
           || (mode == 3u && sign != 0u && fraction != 0u)
           || (mode == 2u && (fraction > step / 2u
               || (fraction == step / 2u && (base & step) != 0u)));
    return sign | (base + (up ? step : 0u));
}
"#;

fn half_round_helper(decoded: &[DecodedInstruction]) -> &'static str {
    if decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::VectorTernary {
                op: VectorTernaryOp::FrexpExpI16F16 { .. }
                    | VectorTernaryOp::TruncF16 { .. }
                    | VectorTernaryOp::CeilF16 { .. }
                    | VectorTernaryOp::RoundEvenF16 { .. }
                    | VectorTernaryOp::FloorF16 { .. },
                ..
            }
        )
    }) {
        HALF_ROUND_MSL
    } else {
        ""
    }
}
const HALF_ROUND_MSL: &str = r#"
inline uint xenora_frexp_exp_f16(uint x) {
    uint mag = x & 0x7fffu;
    if (mag == 0u || mag >= 0x7c00u) return 0u;
    if (mag >= 0x400u) return uint(int(mag >> 10u) - 14) & 65535u;
    int exponent = -14;
    while (mag < 0x400u) { mag <<= 1u; --exponent; }
    return uint(exponent + 1) & 65535u;
}
inline uint xenora_round_f16(uint x, uint mode) {
    x &= 65535u;
    uint sign = x & 0x8000u, mag = x & 0x7fffu;
    if (mag > 0x7c00u) return x | 0x0200u;
    if (mag >= 0x6400u) return x;
    if (mag < 0x3c00u) {
        bool one = (mode == 1u && sign == 0u && mag != 0u)
                || (mode == 3u && sign != 0u && mag != 0u)
                || (mode == 2u && mag > 0x3800u);
        return sign | (one ? 0x3c00u : 0u);
    }
    uint step = 1u << (25u - (mag >> 10u));
    uint fraction = mag & (step - 1u), base = mag & ~(step - 1u);
    bool up = (mode == 1u && sign == 0u && fraction != 0u)
           || (mode == 3u && sign != 0u && fraction != 0u)
           || (mode == 2u && (fraction > step / 2u
               || (fraction == step / 2u && (base & step) != 0u)));
    return sign | (base + (up ? step : 0u));
}
"#;

fn float_convert_helper(decoded: &[DecodedInstruction]) -> &'static str {
    if decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::VectorTernary {
                op: VectorTernaryOp::FloatMath { .. }
                    | VectorTernaryOp::CvtRpiI32F32 { .. }
                    | VectorTernaryOp::CvtU16F16 { .. }
                    | VectorTernaryOp::CvtI16F16 { .. }
                    | VectorTernaryOp::FrexpMantF16 { .. }
                    | VectorTernaryOp::CvtF32I32 { .. }
                    | VectorTernaryOp::CvtF32U32 { .. }
                    | VectorTernaryOp::CvtU32F32 { .. }
                    | VectorTernaryOp::CvtI32F32 { .. }
                    | VectorTernaryOp::CvtF16F32 { .. }
                    | VectorTernaryOp::CvtF32F16 { .. }
                    | VectorTernaryOp::FrexpExpI32F32 { .. }
                    | VectorTernaryOp::FrexpMantF32 { .. }
                    | VectorTernaryOp::CvtF16U16 { .. }
                    | VectorTernaryOp::CvtF16I16 { .. },
                ..
            }
        )
    }) {
        FLOAT_CONVERT_MSL
    } else {
        ""
    }
}
const FLOAT_CONVERT_MSL: &str = r#"
// Fixed nearest-even conversions implemented over integer register bits.
inline uint xenora_uint_f32(uint x) {
    if (x == 0u) return 0u;
    uint exponent = 31u - clz(x), significand;
    if (exponent <= 23u) significand = x << (23u - exponent);
    else {
        uint shift = exponent - 23u, step = 1u << shift;
        significand = x >> shift;
        uint remainder = x & (step - 1u);
        if (remainder > step / 2u || (remainder == step / 2u && (significand & 1u))) ++significand;
        if (significand == 0x1000000u) { significand >>= 1u; ++exponent; }
    }
    return ((exponent + 127u) << 23u) | (significand & 0x7fffffu);
}
inline uint xenora_int_f32(uint x) {
    bool negative = (x & 0x80000000u) != 0u;
    return (negative ? 0x80000000u : 0u) | xenora_uint_f32(negative ? 0u - x : x);
}
inline uint xenora_f32_int(uint x, bool signed_result) {
    uint mag = x & 0x7fffffffu;
    bool negative = (x & 0x80000000u) != 0u;
    if (mag > 0x7f800000u || mag < 0x3f800000u) return 0u;
    if (signed_result && mag >= 0x4f000000u) return negative ? 0x80000000u : 0x7fffffffu;
    if (!signed_result && negative) return 0u;
    if (!signed_result && mag >= 0x4f800000u) return 0xffffffffu;
    uint exponent = (mag >> 23u) - 127u, significand = 0x800000u | (mag & 0x7fffffu);
    uint result = exponent >= 23u ? significand << (exponent - 23u) : significand >> (23u - exponent);
    return negative ? 0u - result : result;
}
inline uint xenora_cvt_rpi(uint x) {
    uint mag=x & 0x7fffffffu;
    bool negative=(x & 0x80000000u)!=0u;
    if (mag >= 0x4b000000u) return xenora_f32_int(x,true);
    if (mag < 0x3f000000u) return 0u;
    if (mag < 0x3f800000u) return negative ? (mag == 0x3f000000u ? 0u : 0xffffffffu) : 1u;
    uint step=1u << (150u-(mag>>23u));
    uint fraction=mag & (step-1u);
    uint base=xenora_f32_int(x,true);
    return negative ? base - uint(fraction > step/2u) : base + uint(fraction >= step/2u);
}
inline uint xenora_frexp_mant_f16(uint x) {
    x &= 65535u;
    uint mag=x&0x7fffu;
    if (mag==0u || mag>=0x7c00u) return x;
    if (mag<1024u) {while (mag<1024u) mag<<=1u;}
    return (x&0x8000u) | 0x3800u | (mag&1023u);
}
inline uint xenora_f32_half(uint x) {
    uint sign = (x >> 16u) & 0x8000u, exponent = (x >> 23u) & 255u, fraction = x & 0x7fffffu;
    if (exponent == 255u) return sign | 0x7c00u | (fraction == 0u ? 0u : (fraction >> 13u) | 0x200u);
    if (exponent >= 143u) return sign | 0x7c00u;
    if (exponent < 102u) return sign;
    uint significand = exponent >= 113u ? fraction : fraction | 0x800000u;
    uint shift = exponent >= 113u ? 13u : 126u - exponent;
    uint result = (exponent >= 113u ? (exponent - 112u) << 10u : 0u) | (significand >> shift);
    uint step = 1u << shift, remainder = significand & (step - 1u);
    if (remainder > step / 2u || (remainder == step / 2u && (result & 1u))) ++result;
    return sign | result;
}
inline uint xenora_half_f32(uint x) {
    uint sign = (x & 0x8000u) << 16u, exponent = (x >> 10u) & 31u, fraction = x & 1023u;
    if (exponent == 31u) return sign | 0x7f800000u | (fraction == 0u ? 0u : (fraction << 13u) | 0x400000u);
    if (exponent != 0u) return sign | ((exponent + 112u) << 23u) | (fraction << 13u);
    if (fraction == 0u) return sign;
    int power = -14;
    while (fraction < 1024u) {fraction <<= 1u; --power;}
    return sign | (uint(power + 127) << 23u) | ((fraction & 1023u) << 13u);
}
inline uint xenora_frexp_f32(uint x, bool mantissa) {
    uint mag = x & 0x7fffffffu, exponent = mag >> 23u, fraction = mag & 0x7fffffu;
    if (mag == 0u || exponent == 255u) return mantissa ? x : 0u;
    int power = int(exponent) - 126;
    if (exponent == 0u) {
        power = -125;
        while (fraction < 0x800000u) {fraction <<= 1u; --power;}
    }
    return mantissa ? ((x & 0x80000000u) | 0x3f000000u | (fraction & 0x7fffffu)) : uint(power);
}
"#;

fn extra_math_helpers(decoded: &[DecodedInstruction]) -> String {
    let mut result = String::new();
    let division = decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::VectorDivision { .. }));
    if division
        || decoded
            .iter()
            .any(|i| matches!(i.instruction, Instruction::VectorFp64 { .. }))
    {
        result.push_str(fp64_arithmetic::MSL);
    }
    if decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::VectorWide { .. } | Instruction::VectorDivision { .. }
        )
    }) {
        result.push_str(wide_math::WIDE_MSL);
    }
    if decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::VectorTernary {
                op: VectorTernaryOp::Fused { .. },
                ..
            }
        )
    }) {
        result.push_str(fused_math::FUSED_MSL);
        result.push_str(fused_extra::EXTRA_MSL);
    }
    if division {
        result.push_str(division::MSL);
    }
    result
}

fn float_math_helper(decoded: &[DecodedInstruction]) -> &'static str {
    if decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::VectorTernary {
                op: VectorTernaryOp::FloatMath { .. },
                ..
            }
        )
    }) {
        FLOAT_MATH_MSL
    } else {
        ""
    }
}

fn float_select_helper(decoded: &[DecodedInstruction]) -> &'static str {
    if decoded.iter().any(|i| {
        matches!(
            i.instruction,
            Instruction::VectorTernary {
                op: VectorTernaryOp::Fused { .. }
                    | VectorTernaryOp::FloatMath { .. }
                    | VectorTernaryOp::FloatMinMax { .. },
                ..
            }
        )
    }) {
        FLOAT_SELECT_MSL
    } else {
        ""
    }
}
const FLOAT_SELECT_MSL: &str = r#"
inline uint xenora_float_select(uint a, uint b, bool half_width, bool maximum) {
    uint sign = half_width ? 0x8000u : 0x80000000u;
    uint infinity = half_width ? 0x7c00u : 0x7f800000u;
    uint quiet = half_width ? 0x200u : 0x400000u;
    uint mask = half_width ? 65535u : 0xffffffffu;
    a &= mask; b &= mask;
    uint am = a & (sign - 1u), bm = b & (sign - 1u);
    if (am > infinity && (a & quiet) == 0u) return a | quiet;
    if (bm > infinity && (b & quiet) == 0u) return b | quiet;
    if (am > infinity) return b;
    if (bm > infinity) return a;
    if (am == 0u && bm == 0u) return maximum ? (a & b) : (a | b);
    uint ak = (a & sign) != 0u ? (~a & mask) : (a | sign);
    uint bk = (b & sign) != 0u ? (~b & mask) : (b | sign);
    return maximum ? (ak >= bk ? a : b) : (ak < bk ? a : b);
}
"#;
const FLOAT_MATH_MSL: &str = r#"
inline uint xenora_scale_f32(uint a, int exponent) {
    uint magnitude=a&0x7fffffffu, sign=a&0x80000000u;
    if (magnitude==0u || magnitude>=0x7f800000u) return magnitude>0x7f800000u ? a|0x400000u : a;
    int e=int(magnitude>>23u)-127;
    uint significand=(magnitude&0x7fffffu)|0x800000u;
    if ((magnitude>>23u)==0u) {e=-126;significand=magnitude;while(significand<0x800000u){significand<<=1u;--e;}}
    e+=clamp(exponent,-512,512);
    if(e>127) return sign|0x7f800000u;
    if(e>=-126) return sign|(uint(e+127)<<23u)|(significand&0x7fffffu);
    int shift=-126-e;
    if(shift>24) return sign;
    uint q=significand>>uint(shift), rest=significand&((1u<<uint(shift))-1u), midpoint=1u<<uint(shift-1);
    q+=uint(rest>midpoint || (rest==midpoint && (q&1u)!=0u));
    return sign|q;
}
inline uint xenora_flush_f32(uint a) {return (a&0x7fffffffu)<0x800000u ? a&0x80000000u:a;}
// Compensated arithmetic keeps rounding error below the public FP32 bound
// near exp2(0) and log2(1), where native library approximations lose bits.
inline float2 xenora_ds_add(float2 a,float2 b) {
    float s=a.x+b.x, t=s-a.x;
    float e=(a.x-(s-t))+(b.x-t)+a.y+b.y;
    float hi=s+e;
    return float2(hi,e-(hi-s));
}
inline float2 xenora_ds_mul(float2 a,float2 b) {
    float p=a.x*b.x;
    float e=fma(a.x,b.x,-p)+a.x*b.y+a.y*b.x;
    float hi=p+e;
    return float2(hi,e-(hi-p));
}
// log2 via normalized significand and the rapidly converging atanh series.
inline float xenora_log2_fixed(float x) {
    uint bits=as_type<uint>(x), mag=bits&0x7fffffffu;
    if(mag==0u)return as_type<float>(0xff800000u);
    if(bits>=0x80000000u || mag>0x7f800000u)return as_type<float>(0xffc00000u);
    if(mag==0x7f800000u)return x;
    int exponent=int(bits>>23u)-127;
    float m=as_type<float>((bits&0x7fffffu)|0x3f800000u);
    if(m>1.4142135623730951f){m*=0.5f;++exponent;}
    float numerator=m-1.0f,denominator=m+1.0f;
    float denominator_low=m-(denominator-1.0f);
    float q=numerator/denominator;
    float residual=fma(-q,denominator,numerator)-q*denominator_low;
    float2 y=float2(q,residual/denominator), u=xenora_ds_mul(y,y);
    float2 p=float2(5.882352963089942932e-02f,-2.191347242552765806e-10f);
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(6.666667014360427856e-02f,-3.476937612822972312e-09f));
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(7.692307978868484497e-02f,-2.865607917623691492e-09f));
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(9.090909361839294434e-02f,-2.709302032721794262e-09f));
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(1.111111119389533997e-01f,-8.278422947149977063e-10f));
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(1.428571492433547974e-01f,-6.386211948150588569e-09f));
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(2.000000029802322388e-01f,-2.980232227667301004e-09f));
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(3.333333432674407959e-01f,-9.934107481068821244e-09f));
    p=xenora_ds_add(xenora_ds_mul(u,p),float2(1.000000000000000000e+00f,0.000000000000000000e+00f));
    p=xenora_ds_mul(xenora_ds_mul(y,p),float2(2.885390043258666992e+00f,3.851925978182180188e-08f));
    p=xenora_ds_add(p,float2(float(exponent),0.0f));
    return p.x+p.y;
}

// Range reduction and a degree-ten exp2 polynomial; fused evaluation avoids
// losing the decrement from one seen in the platform exp2 implementation.
inline float xenora_exp2_fixed(float x) {
    if(isnan(x)) return x;
    if(x>=128.0f) return as_type<float>(0x7f800000u);
    if(x<=-150.0f) return 0.0f;
    int n=int(rint(x));
    float r=x-float(n);
    float p=0.000000007054911620801123f;
    p=fma(r,p,0.00000010178086009239699f);
    p=fma(r,p,0.0000013215486790144305f);
    p=fma(r,p,0.00001525273380405984f);
    p=fma(r,p,0.0001540353039338161f);
    p=fma(r,p,0.0013333558146428443f);
    p=fma(r,p,0.009618129107628477f);
    p=fma(r,p,0.05550410866482158f);
    p=fma(r,p,0.2402265069591007f);
    p=fma(r,p,0.6931471805599453f);
    p=fma(r,p,1.0f);
    return as_type<float>(xenora_scale_f32(as_type<uint>(p),n));
}
// Round the exact 48-bit product before applying the fixed output flush policy.
inline uint xenora_mul_legacy(uint a,uint b) {
    a=xenora_flush_f32(a);b=xenora_flush_f32(b);
    uint am=a&0x7fffffffu,bm=b&0x7fffffffu,sign=(a^b)&0x80000000u;
    if(am==0u||bm==0u)return 0u;
    if(am>0x7f800000u||bm>0x7f800000u)return 0xffc00000u;
    if(am==0x7f800000u||bm==0x7f800000u)return sign|0x7f800000u;
    ulong p=ulong((am&0x7fffffu)|0x800000u)*ulong((bm&0x7fffffu)|0x800000u);
    uint shift=(p&(1ul<<47u))!=0ul?24u:23u;
    int e=int(am>>23u)+int(bm>>23u)-254+int(shift-23u);
    if(e>127)return sign|0x7f800000u;
    if(e< -127)return sign;
    if(e== -127)++shift;
    ulong q=p>>shift,rest=p&((1ul<<shift)-1ul),mid=1ul<<(shift-1u);
    q+=ulong(rest>mid||(rest==mid&&(q&1ul)!=0ul));
    if(e== -127)return q>=0x800000ul?sign|0x800000u:sign;
    if(q==0x1000000ul){q>>=1u;++e;}
    if(e>127)return sign|0x7f800000u;
    return sign|(uint(e+127)<<23u)|(uint(q)&0x7fffffu);
}
// Fixed RNE normalized conversion: exact integer product avoids double rounding.
inline uint xenora_norm16(uint bits, bool signed_result) {
    uint magnitude=bits&0x7fffffffu, sign=bits>>31u;
    uint scale=signed_result?32767u:65535u;
    if(magnitude>0x7f800000u || (sign!=0u && !signed_result)) return 0u;
    if(magnitude>=0x3f800000u) return (sign!=0u ? (0u-scale):scale)&65535u;
    uint exponent=magnitude>>23u;
    if(exponent==0u) return 0u;
    ulong product=ulong((magnitude&0x7fffffu)|0x800000u)*ulong(scale);
    uint shift=150u-exponent;
    if(shift>=64u) return 0u;
    ulong q=product>>shift, remainder=product&((1ul<<shift)-1ul), midpoint=1ul<<(shift-1u);
    q+=ulong(remainder>midpoint || (remainder==midpoint && (q&1ul)!=0ul));
    return (sign!=0u ? 0u-uint(q):uint(q))&65535u;
}
inline uint xenora_half_rtz(uint bits) {
    uint magnitude=bits&0x7fffffffu;
    uint h=xenora_f32_half(bits);
    if(magnitude>=0x7f800000u) return h;
    if((xenora_half_f32(h)&0x7fffffffu)>magnitude) --h;
    return h;
}
// Quarter-turn reduction is exact for finite binary32 inputs.
inline uint xenora_trig(uint bits,bool cosine) {
    uint magnitude=bits&0x7fffffffu;
    if(magnitude>0x7f800000u) return bits|0x00400000u;
    if(magnitude==0x7f800000u) return 0xffc00000u;
    if(magnitude==0u) return cosine?0x3f800000u:bits;
    if(magnitude>=0x4b000000u) return cosine?0x3f800000u:0u;
    if(magnitude<0x00800000u) {
        if(cosine) return 0x3f800000u;
        float scaled=as_type<float>(xenora_uint_f32(magnitude))*6.2831853071795864769f;
        return xenora_scale_f32(as_type<uint>(scaled),-149)|(bits&0x80000000u);
    }
    float x=as_type<float>(bits);
    int quadrant=int(rint(x*4.0f));
    float reduced=x-float(quadrant)*0.25f;
    int q=(quadrant+(cosine?1:0))&3;
    if(reduced==0.0f) return (q&1)==0?0u:(q==1?0x3f800000u:0xbf800000u);
    float2 theta=xenora_ds_mul(float2(reduced,0.0f),float2(6.2831854820251464844f,-1.748455600074497029e-7f));
    float2 square=xenora_ds_mul(theta,theta);
    float2 sine_series=float2(2.8114573589663703623e-15f,-1.0462084976421929361e-22f);
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(-7.6471636098127127035e-13f,-1.2200710370204091864e-20f));
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(1.6059044372074282592e-10f,-5.3525266925084846222e-18f));
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(-2.5052107943679402524e-08f,-4.4176231769972644720e-16f));
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(2.7557318844628753141e-06f,3.7935713937038186006e-14f));
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(-1.9841270113829523325e-04f,2.7255968207233471912e-12f));
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(8.3333337679505348206e-03f,-4.3461720160287153902e-10f));
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(-1.6666667163372039795e-01f,4.9670537405344106219e-09f));
    sine_series=xenora_ds_add(xenora_ds_mul(square,sine_series),float2(1.0000000000000000000e+00f,0.0000000000000000000e+00f));
    float2 cosine_series=float2(4.7794772561329454397e-14f,7.6254439813775574153e-22f);
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(-1.1470745360508960431e-11f,-2.3722076407636240380e-19f));
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(2.0876755879584152353e-09f,1.1082839478332097329e-16f));
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(-2.7557319981497130357e-07f,7.5751124208094317361e-15f));
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(2.4801587642286904156e-05f,-3.4069960259041839890e-13f));
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(-1.3888889225199818611e-03f,3.3631092919220173521e-11f));
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(4.1666667908430099487e-02f,-1.2417634351336026555e-09f));
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(-5.0000000000000000000e-01f,0.0000000000000000000e+00f));
    cosine_series=xenora_ds_add(xenora_ds_mul(square,cosine_series),float2(1.0000000000000000000e+00f,0.0000000000000000000e+00f));
    float sine=xenora_ds_mul(theta,sine_series).x;
    float cosine_value=cosine_series.x;
    float result=(q&1)==0?sine:cosine_value;
    if(q>=2)result=-result;
    return as_type<uint>(result);
}
inline uint xenora_float_math(uint op,uint a,uint b,uint c) {
    bool h=(op>=468u && op<=479u)||(op>=306u&&op<=315u)||op==855u;
    if(op==785u) return (a&65535u)|(b<<16u);
    if(op==437u || op==438u) return xenora_trig(a,op==438u);
    if(op==480u || op==481u) return xenora_f32_half(xenora_trig(xenora_half_f32(a&65535u),op==481u));

    if(op==482u) return uint(clamp(int(short(a&65535u)),0,255)) | (uint(clamp(int(short(a>>16u)),0,255))<<8u);
    if(op==303u) return xenora_half_rtz(a)|(xenora_half_rtz(b)<<16u);
    if(op==483u || op==484u) return xenora_norm16(xenora_half_f32(a&65535u),op==483u);
    if(op==786u || op==787u) return xenora_norm16(xenora_half_f32(a&65535u),op==786u)|(xenora_norm16(xenora_half_f32(b&65535u),op==786u)<<16u);
    if(op==872u || op==873u) return xenora_norm16(a,op==872u)|(xenora_norm16(b,op==872u)<<16u);

    if(op==263u) return xenora_mul_legacy(a,b);
    if(h){a&=65535u;b&=65535u;c&=65535u;}
    if(op==343u || op==855u) {
        uint sign=h?32768u:0x80000000u, inf=h?31744u:0x7f800000u;
        if((a&(sign-1u))>inf || (b&(sign-1u))>inf || (c&(sign-1u))>inf)
            return xenora_float_select(xenora_float_select(a,b,h,false),c,h,false);
        uint m=xenora_float_select(xenora_float_select(a,b,h,true),c,h,true);
        if(m==a || ((m|a)&(sign-1u))==0u) return xenora_float_select(b,c,h,true);
        if(m==b || ((m|b)&(sign-1u))==0u) return xenora_float_select(a,c,h,true);
        return xenora_float_select(a,b,h,true);
    }
    if(op>=324u&&op<=327u) {
        uint am=a&0x7fffffffu,bm=b&0x7fffffffu,cm=c&0x7fffffffu;
        bool z=cm<=0x7f800000u && am<=0x7f800000u && bm<=0x7f800000u && cm>=am && cm>=bm;
        bool y=!z && bm<=0x7f800000u && am<=0x7f800000u && bm>=am;
        uint major=z?c:(y?b:a), mag=major&0x7fffffffu;
        bool negative=major>0x80000000u && mag<=0x7f800000u;
        if(op==324u) return as_type<uint>(float((z?4u:(y?2u:0u))+uint(negative)));
        if(op==325u) return z ? (negative ? a^0x80000000u:a) : (y ? a : (negative?c:c^0x80000000u));
        if(op==326u) return y ? (negative?c^0x80000000u:c) : b^0x80000000u;
        return xenora_scale_f32(major,1);
    }
    if(op==866u) return xenora_scale_f32(a,as_type<int>(b));
    if(op==315u) return xenora_f32_half(xenora_scale_f32(xenora_half_f32(a),int(short(b))));
    if(op==397u) {
        if((a&0x7fffffffu)<0x3f800000u) return a>0x80000000u?0xffffffffu:0u;
        return xenora_f32_int(as_type<uint>(floor(as_type<float>(a))),true);
    }
    if(op==416u) {
        uint mag=a&0x7fffffffu;
        if(mag>=0x7f800000u) return 0xffc00000u;
        if(mag==0u || mag>=0x4b000000u) return 0u;
        if(a<0x3f800000u) return a;
        if(mag<=0x33000000u) return 0x3f800000u;
    }
    bool ftz=(op==260u||op==261u||op==263u||op==421u||op==423u||op==426u||op==427u||op==430u||op==435u);
    uint aa=h?xenora_half_f32(a):(ftz?xenora_flush_f32(a):a);
    uint bb=h?xenora_half_f32(b):(ftz?xenora_flush_f32(b):b);
    float x=as_type<float>(aa),y=as_type<float>(bb), result=0.0f;
    switch(op) {
        case 416u:case 479u:result=x-floor(x);break;
        case 421u:case 472u:result=xenora_exp2_fixed(x);break;
        case 423u:case 471u:
            result=xenora_log2_fixed(x);
            break;
        case 426u:case 427u:case 468u:result=1.0f/x;break;
        case 430u:case 470u:result=precise::rsqrt(x);break;
        case 435u:case 469u:result=precise::sqrt(x);break;
        case 260u:case 307u:result=x-y;break;
        case 261u:case 308u:result=y-x;break;
        case 306u:result=x+y;break;
        case 309u:result=x*y;break;
        case 263u:result=(x==0.0f||y==0.0f)?0.0f:x*y;break;
    }
    uint bits=as_type<uint>(result);
    if((bits&0x7fffffffu)>0x7f800000u) bits=0xffc00000u;
    if(ftz) bits=xenora_flush_f32(bits);
    return h?xenora_f32_half(bits):bits;
}

"#;

fn fp64_expression(op: u16, high: bool, args: [String; 6]) -> String {
    let pair = |i: usize| format!("ulong({}) | (ulong({}) << 32u)", args[i], args[i + 1]);
    format!(
        "uint(xenora_fp64_arithmetic({op}u, {}, {}, {}){})",
        pair(0),
        pair(2),
        pair(4),
        if high { " >> 32u" } else { "" }
    )
}

fn vector_ternary_expression(op: VectorTernaryOp, a: &str, b: &str, c: &str) -> String {
    match op {
        VectorTernaryOp::WidePart {opcode,high} => { let args=if opcode>=767 {format!("ulong({a}), ulong({b}) | (ulong({c}) << 32u)")}else if matches!(opcode,360|372) {format!("ulong({a}) | (ulong({b}) << 32u), ulong({c})")}else{format!("ulong({a}) | (ulong({b}) << 32u), 0ul")}; format!("uint(xenora_wide_math({opcode}u, {args}){} )",if high {" >> 32u"}else{""}) },
        VectorTernaryOp::Fused {opcode: opcode @ (258 | 351 | 863 | 1014 | 1019 | 1032..=1034),..} => format!("extra_math({opcode}u, {a}, {b}, {c})"),
        VectorTernaryOp::Fused {opcode,..} => format!("xenora_fused_math({opcode}u, {a}, {b}, {c})"),
        VectorTernaryOp::FloatMath {op,..} => format!("xenora_float_math({}u, {a}, {b}, {c})",op.opcode()),
        VectorTernaryOp::FrexpExpI16F16 {..} => format!("xenora_frexp_exp_f16({a})"),
        VectorTernaryOp::FloorF16 {..} => format!("xenora_round_f16({a}, 3u)"),
        VectorTernaryOp::CeilF16 {..} => format!("xenora_round_f16({a}, 1u)"),
        VectorTernaryOp::TruncF16 {..} => format!("xenora_round_f16({a}, 0u)"),
        VectorTernaryOp::RoundEvenF16 {..} => format!("xenora_round_f16({a}, 2u)"),
        VectorTernaryOp::CvtF32I32 {..} => format!("xenora_int_f32({a})"),
        VectorTernaryOp::CvtF32U32 {..} => format!("xenora_uint_f32({a})"),
        VectorTernaryOp::CvtU32F32 {..} => format!("xenora_f32_int({a}, false)"),
        VectorTernaryOp::CvtI32F32 {..} => format!("xenora_f32_int({a}, true)"),
        VectorTernaryOp::CvtF16F32 {..} => format!("xenora_f32_half({a})"),
        VectorTernaryOp::CvtF32F16 {..} => format!("xenora_half_f32({a})"),
        VectorTernaryOp::FrexpExpI32F32 {..} => format!("xenora_frexp_f32({a}, false)"),
        VectorTernaryOp::FrexpMantF32 {..} => format!("xenora_frexp_f32({a}, true)"),
        VectorTernaryOp::CvtF16U16 {..} => format!("xenora_f32_half(xenora_uint_f32(({a}) & 65535u))"),
        VectorTernaryOp::CvtF16I16 {..} => format!("xenora_f32_half(xenora_int_f32(((({a}) & 65535u) ^ 32768u) - 32768u))"),
        VectorTernaryOp::FloatMinMax {half,maximum,three,..} => {
            let pair=format!("xenora_float_select({a}, {b}, {half}, {maximum})");
            if three {format!("xenora_float_select({pair}, {c}, {half}, {maximum})")}else{pair}
        },
        VectorTernaryOp::CvtRpiI32F32 {..} => format!("xenora_cvt_rpi({a})"),
        VectorTernaryOp::CvtU16F16 {..} => format!("min(xenora_f32_int(xenora_half_f32({a}), false), 65535u)"),
        VectorTernaryOp::CvtI16F16 {..} => format!("uint(clamp(as_type<int>(xenora_f32_int(xenora_half_f32({a}), true)), -32768, 32767)) & 65535u"),
        VectorTernaryOp::FrexpMantF16 {..} => format!("xenora_frexp_mant_f16({a})"),
        VectorTernaryOp::OffsetF32I4 {..} => format!("as_type<uint>(float(int(({a}) & 15u) - ((({a}) & 8u) != 0u ? 16 : 0)) * 0.0625f)"),
        VectorTernaryOp::TruncF32 {..} => format!("xenora_round_f32({a}, 0u)"),
        VectorTernaryOp::CeilF32 {..} => format!("xenora_round_f32({a}, 1u)"),
        VectorTernaryOp::RoundEvenF32 {..} => format!("xenora_round_f32({a}, 2u)"),
        VectorTernaryOp::FloorF32 {..} => format!("xenora_round_f32({a}, 3u)"),
        VectorTernaryOp::PackU16 => format!("min(({a}), 65535u) | (min(({b}), 65535u) << 16u)"),
        VectorTernaryOp::PackI16 => format!("(uint(clamp(as_type<int>({a}), -32768, 32767)) & 65535u) | ((uint(clamp(as_type<int>({b}), -32768, 32767)) & 65535u) << 16u)"),
        VectorTernaryOp::MadU16 | VectorTernaryOp::MadI16 => format!("((({a}) & 65535u) * (({b}) & 65535u) + (({c}) & 65535u)) & 65535u"),
        VectorTernaryOp::Min3I16 | VectorTernaryOp::Min3U16 | VectorTernaryOp::Max3I16 | VectorTernaryOp::Max3U16 | VectorTernaryOp::Med3I16 | VectorTernaryOp::Med3U16 => {
            let signed = matches!(op,VectorTernaryOp::Min3I16 | VectorTernaryOp::Max3I16 | VectorTernaryOp::Med3I16);
            let val=|v:&str| if signed {format!("as_type<int>(((({v}) & 65535u) ^ 32768u) - 32768u)")}else{format!("(({v}) & 65535u)")};
            let (x,y,z)=(val(a),val(b),val(c));
            let result=match op {
                VectorTernaryOp::Min3I16 | VectorTernaryOp::Min3U16 => format!("min(min({x},{y}),{z})"),
                VectorTernaryOp::Max3I16 | VectorTernaryOp::Max3U16 => format!("max(max({x},{y}),{z})"),
                _ => format!("max(min({x},{y}), min(max({x},{y}),{z}))"),
            };
            format!("uint({result}) & 65535u")
        }
        VectorTernaryOp::ByteToFloat {byte,..} => format!("as_type<uint>(float((({a}) >> {}u) & 255u))",u32::from(byte)*8),
        VectorTernaryOp::Halfword(op) => format!("(({}) & 65535u) | (({c}) & 4294901760u)", packed_expression(op,a,b)),
        VectorTernaryOp::DotI16 | VectorTernaryOp::DotU16 | VectorTernaryOp::DotI8 | VectorTernaryOp::DotU8 | VectorTernaryOp::DotI4 | VectorTernaryOp::DotU4 => {
            let width = match op {
                VectorTernaryOp::DotI16 | VectorTernaryOp::DotU16 => 16,
                VectorTernaryOp::DotI8 | VectorTernaryOp::DotU8 => 8,
                _ => 4,
            };
            let signed=matches!(op,VectorTernaryOp::DotI16 | VectorTernaryOp::DotI8 | VectorTernaryOp::DotI4);
            let mask=(1u32<<width)-1;
            let sign=1u32<<(width-1);
            // Sign extension in uint preserves modular products without signed overflow.
            let extract=|source:&str,shift:u32| {
                let bits=format!("((({source}) >> {shift}u) & {mask}u)");
                if signed {format!("(({bits} ^ {sign}u) - {sign}u)")}else{bits}
            };
            let mut terms=vec![format!("({c})")];
            for lane in 0..32/width {terms.push(format!("({} * {})",extract(a,lane*width),extract(b,lane*width)));}
            terms.join(" + ")
        }
        VectorTernaryOp::PackedMadI16 | VectorTernaryOp::PackedMadU16 => [0,16].into_iter().map(|shift| {
            // Signed/unsigned products have the same low16 bits; uint avoids signed overflow.
            format!("(((((({a}) >> {shift}u) & 65535u) * ((({b}) >> {shift}u) & 65535u) + ((({c}) >> {shift}u) & 65535u)) & 65535u) << {shift}u)")
        }).collect::<Vec<_>>().join(" | "),
        VectorTernaryOp::MadU32U16 => format!("((({a}) & 65535u) * (({b}) & 65535u)) + ({c})"),
        VectorTernaryOp::MadI32I16 => {
            // Sign-extend low16 into unsigned words. Both product and addition
            // then wrap in uint, without signed-overflow assumptions.
            let signed_word = |v: &str| format!("(((({v}) & 65535u) ^ 32768u) - 32768u)");
            format!("({} * {}) + ({c})", signed_word(a), signed_word(b))
        }
        VectorTernaryOp::PermB32 => (0..4).map(|i| {
            let selector = format!("((({c}) >> {}u) & 255u)", i * 8);
            let source = format!("({selector} < 4u ? ({b}) : ({a}))");
            let byte = format!("(({source} >> (({selector} & 3u) * 8u)) & 255u)");
            let sign_source = format!("({selector} < 10u ? ({b}) : ({a}))");
            let sign = format!("(({sign_source} >> (15u + ({selector} & 1u) * 16u)) & 1u) * 255u");
            format!("(({selector} < 8u ? {byte} : ({selector} < 12u ? ({sign}) : ({selector} == 12u ? 0u : 255u))) << {}u)", i * 8)
        }).collect::<Vec<_>>().join(" | "),
        VectorTernaryOp::XadU32 => format!("(({a}) ^ ({b})) + ({c})"),
        // AMD RDNA2 §12.12: SRC2 contributes only bits 0,8,16,24.
        // Each byte sum is at most511, so averaging cannot carry across bytes.
        VectorTernaryOp::LerpU8 => (0..4)
            .map(|byte| {
                let shift = byte * 8;
                format!("(((((({a}) >> {shift}u) & 255u) + ((({b}) >> {shift}u) & 255u) + ((({c}) >> {shift}u) & 1u)) >> 1u) << {shift}u)")
            })
            .collect::<Vec<_>>()
            .join(" | "),
        // Mask by the reference byte (SRC1), not SRC0. Unsigned addition
        // deliberately preserves wraparound of the complete accumulator.
        VectorTernaryOp::MsadU8 => {
            let mut terms = vec![format!("({c})")];
            for shift in [0, 8, 16, 24] {
                let x = format!("((({a}) >> {shift}u) & 255u)");
                let y = format!("((({b}) >> {shift}u) & 255u)");
                terms.push(format!("({y} == 0u ? 0u : (max({x}, {y}) - min({x}, {y})))"));
            }
            terms.join(" + ")
        }
        VectorTernaryOp::BfiB32 => format!("(({a}) & ({b})) | (~({a}) & ({c}))"),
        VectorTernaryOp::Add3U32 => format!("(({a}) + ({b})) + ({c})"),
        VectorTernaryOp::AndOrB32 => format!("(({a}) & ({b})) | ({c})"),
        VectorTernaryOp::BfeU32 => {
            format!("(({a}) >> (({b}) & 31u)) & ((1u << (({c}) & 31u)) - 1u)")
        }
        // Select the low word for count zero; every evaluated shift is at most31.
        VectorTernaryOp::AlignbitB32 => format!(
            "((({c}) & 31u) == 0u ? ({b}) : ((({b}) >> (({c}) & 31u)) | (({a}) << ((32u - (({c}) & 31u)) & 31u))))"
        ),
        VectorTernaryOp::AlignbyteB32 => {
            let n = format!("(({c}) & 31u)");
            let shift = format!("(({n} * 8u) & 31u)");
            // Split the 64-bit window without requiring native 64-bit shifts.
            // Mask every shift even in branches not selected by the result.
            format!("({n} >= 8u ? 0u : ({n} >= 4u ? (({a}) >> {shift}) : ({n} == 0u ? ({b}) : ((({b}) >> {shift}) | (({a}) << ((32u - {shift}) & 31u))))))")
        }
        VectorTernaryOp::Or3B32 => format!("({a}) | ({b}) | ({c})"),
        VectorTernaryOp::Xor3B32 => format!("({a}) ^ ({b}) ^ ({c})"),
        VectorTernaryOp::BfeI32 => {
            let offset = format!("(({b}) & 31u)");
            let width = format!("(({c}) & 31u)");
            // A zero-width field is zero. Crossing the word boundary sign-extends
            // bit31; narrower fields sign-extend their own highest selected bit.
            format!(
                "({width} == 0u ? 0u : ({offset} + {width} >= 32u ? as_type<uint>(as_type<int>({a}) >> {offset}) : as_type<uint>(as_type<int>(({a}) << ((32u - {offset} - {width}) & 31u)) >> ((32u - {width}) & 31u))))"
            )
        }
        VectorTernaryOp::LshlAddU32 => format!("(({a}) << (({b}) & 31u)) + ({c})"),
        VectorTernaryOp::AddLshlU32 => format!("(({a}) + ({b})) << (({c}) & 31u)"),
        VectorTernaryOp::LshlOrB32 => format!("(({a}) << (({b}) & 31u)) | ({c})"),
        VectorTernaryOp::Min3U32 => format!("min(min({a}, {b}), {c})"),
        VectorTernaryOp::Max3U32 => format!("max(max({a}, {b}), {c})"),
        VectorTernaryOp::Med3U32 => format!("max(min({a}, {b}), min(max({a}, {b}), {c}))"),
        VectorTernaryOp::Min3I32 => format!(
            "as_type<uint>(min(min(as_type<int>({a}), as_type<int>({b})), as_type<int>({c})))"
        ),
        VectorTernaryOp::Max3I32 => format!(
            "as_type<uint>(max(max(as_type<int>({a}), as_type<int>({b})), as_type<int>({c})))"
        ),
        VectorTernaryOp::Med3I32 => format!(
            "as_type<uint>(max(min(as_type<int>({a}), as_type<int>({b})), min(max(as_type<int>({a}), as_type<int>({b})), as_type<int>({c}))))"
        ),
    }
}

// Preserve the complete product through accumulator addition before saturation.
fn mad_sad_expression(op: VectorMadSadOp, clamp: bool, a: &str, b: &str, c: &str) -> String {
    use VectorMadSadOp::*;
    if matches!(op, MadI32I24 | MadU32U24) {
        let signed = matches!(op, MadI32I24);
        let low = vector_expression(
            if signed {
                VectorBinary::Mul24Signed
            } else {
                VectorBinary::Mul24Unsigned
            },
            a,
            b,
        );
        let sum = format!("(({low}) + ({c}))");
        if !clamp {
            return sum;
        }
        let high = vector_expression(
            if signed {
                VectorBinary::MulHi24Signed
            } else {
                VectorBinary::MulHi24Unsigned
            },
            a,
            b,
        );
        let carry = format!("uint(({sum}) < ({low}))");
        if signed {
            let high_sum = format!("(({high}) + (0u - (({c}) >> 31u)) + {carry})");
            format!(
                "(({high_sum}) == (0u - (({sum}) >> 31u)) ? ({sum}) : ((({high_sum}) & 0x80000000u) != 0u ? 0x80000000u : 0x7fffffffu))"
            )
        } else {
            format!("((({high}) + {carry}) != 0u ? 0xffffffffu : ({sum}))")
        }
    } else {
        let (bits, count, shift) = match op {
            SadU8 => (8, 4, 0),
            SadHiU8 => (8, 4, 16),
            SadU16 => (16, 2, 0),
            SadU32 => (32, 1, 0),
            _ => unreachable!("products handled above"),
        };
        let terms: Vec<_> = (0..count)
            .map(|lane| {
                let part = |value: &str| {
                    if bits == 32 {
                        format!("({value})")
                    } else {
                        format!(
                            "((({value}) >> {}u) & 0x{:x}u)",
                            lane * bits,
                            (1u32 << bits) - 1
                        )
                    }
                };
                let (left, right) = (part(a), part(b));
                format!("(max({left}, {right}) - min({left}, {right}))")
            })
            .collect();
        let sum = format!("(({}) << {shift}u)", terms.join(" + "));
        if clamp {
            clamped_expression(VectorClampOp::AddU32, &sum, c)
        } else {
            format!("({sum}) + ({c})")
        }
    }
}

fn scalar_bit_set(old: u32, index: u32, value: bool) -> u32 {
    let mask = 1u32 << (index & 31);
    if value { old | mask } else { old & !mask }
}
fn scalar_bit_test(word: u32, index: u32, value: bool) -> bool {
    ((word >> (index & 31)) & 1 != 0) == value
}

// Each bit is either known zero, known one or unconstrained.
#[derive(Clone, Copy)]
struct KnownBits {
    zero: u32,
    one: u32,
    values: Option<[u32; 2]>,
}

impl KnownBits {
    const UNKNOWN: Self = Self {
        zero: 0,
        one: 0,
        values: None,
    };

    fn constant(value: u32) -> Self {
        Self {
            zero: !value,
            one: value,
            values: Some([value; 2]),
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            zero: self.zero | other.zero,
            one: self.one & other.one,
            values: None,
        }
    }

    fn or(self, other: Self) -> Self {
        Self {
            zero: self.zero & other.zero,
            one: self.one | other.one,
            values: None,
        }
    }

    fn xor(self, other: Self) -> Self {
        Self {
            zero: (self.zero & other.zero) | (self.one & other.one),
            one: (self.zero & other.one) | (self.one & other.zero),
            values: None,
        }
    }

    fn positive_normal_candidates(self) -> Option<[f32; 2]> {
        let values = match self.values {
            Some(values) => values,
            None => {
                let unknown = !(self.zero | self.one);
                if unknown.count_ones() > 1 {
                    return None;
                }
                [self.one, self.one | unknown]
            }
        };
        let candidates = values.map(f32::from_bits);
        candidates
            .iter()
            .all(|n| n.is_normal() && n.is_sign_positive())
            .then_some(candidates)
    }
}

fn exact_float_result(operator: Binary, left: KnownBits, right: KnownBits) -> Option<KnownBits> {
    let left = left.positive_normal_candidates()?;
    let right = right.positive_normal_candidates()?;
    let mut zero = u32::MAX;
    let mut one = u32::MAX;
    let mut results = Vec::with_capacity(4);
    for a in left.map(f64::from) {
        for b in right.map(f64::from) {
            let exact = match operator {
                Binary::FloatAdd => a + b,
                Binary::FloatMul => a * b,
                _ => return None,
            };
            let value = exact as f32;
            if !value.is_normal() || f64::from(value) != exact {
                return None;
            }
            // Binary64 can round away the smaller operand of a widely separated
            // binary32 sum. Require that subtraction recovers the smaller input.
            if matches!(operator, Binary::FloatAdd) && exact - a.max(b) != a.min(b) {
                return None;
            }
            let bits = value.to_bits();
            zero &= !bits;
            one &= bits;
            if !results.contains(&bits) {
                results.push(bits);
            }
        }
    }
    let values = match results.as_slice() {
        [only] => Some([*only; 2]),
        [first, second] => Some([*first, *second]),
        _ => None,
    };
    Some(KnownBits { zero, one, values })
}

/// Compiles explicitly tagged raw machine code to a synthetic Metal compute kernel.
///
/// Bind equal-length disjoint input and output word buffers and dispatch one
/// invocation per word in a one-dimensional grid.
pub fn compile(architecture: Architecture, bytes: &[u8]) -> Result<CompiledShader, CompileError> {
    compile_with_options(architecture, bytes, CompileOptions::default())
}

pub fn compile_with_options(
    architecture: Architecture,
    bytes: &[u8],
    options: CompileOptions,
) -> Result<CompiledShader, CompileError> {
    compile_with_wave_config(
        architecture,
        bytes,
        WaveConfig {
            size: WaveSize::Wave32,
            launch: options.wave32_launch,
        },
    )
}

pub fn compile_with_wave_config(
    architecture: Architecture,
    bytes: &[u8],
    config: WaveConfig,
) -> Result<CompiledShader, CompileError> {
    if config.size == WaveSize::Wave64 && config.launch != WaveLaunch::FullWavesRequired {
        return Err(replay_error("Wave64 requires full waves"));
    }
    let decoded = decode_fixture(architecture, bytes)?;
    if let Some(line) = decoded.iter().find(|i| {
        matches!(
            i.instruction,
            Instruction::SharedCounter { .. }
                | Instruction::WorkgroupBarrier
                | Instruction::Gws { .. }
                | Instruction::OrderedCount { .. }
                | Instruction::ImageBvh { .. }
                | Instruction::ImageGetLod { .. }
                | Instruction::ScalarClock { .. }
                | Instruction::GlobalAddTid { .. }
                | Instruction::ParameterLoad { .. }
                | Instruction::InterpolateHalf { .. }
        )
    }) {
        return Err(CompileError::Verify {
            offset: line.offset,
            reason: if matches!(
                line.instruction,
                Instruction::ParameterLoad { .. } | Instruction::InterpolateHalf { .. }
            ) {
                "parameter instructions require compile_parameter_interpolation and its dedicated ABI"
            } else if matches!(line.instruction, Instruction::ImageGetLod { .. }) {
                "IMAGE_GET_LOD requires compile_image_lod and its dedicated fragment ABI"
            } else if matches!(line.instruction, Instruction::ScalarClock { .. }) {
                "clock instructions require their dedicated continuation ABI"
            } else if matches!(line.instruction, Instruction::ImageBvh { .. }) {
                "BVH instructions require compile_bvh and its dedicated arena ABI"
            } else {
                "shared LDS requires compile_shared_memory and its dedicated dispatch ABI"
            },
        });
    }

    if decoded
        .iter()
        .any(|i| matches!(i.instruction, Instruction::LocalAddTid { .. }))
    {
        return addtid_memory::compile(&decoded, bytes, config);
    }
    if decoded
        .iter()
        .any(|line| matches!(line.instruction, Instruction::ImageSampleMemory { .. }))
    {
        return sampled_memory::compile(&decoded, bytes, config);
    }
    if decoded.iter().any(|line| {
        matches!(
            line.instruction,
            Instruction::Memory { .. }
                | Instruction::MemoryControl { .. }
                | Instruction::AtomicMemory { .. }
                | Instruction::LocalMemory { .. }
                | Instruction::BufferMemory { .. }
                | Instruction::TypedBufferMemory { .. }
                | Instruction::ScalarMemory { .. }
                | Instruction::ImageMemory { .. }
        )
    }) {
        return memory::compile(&decoded, bytes, config);
    }
    let operations = lift(&decoded, bytes.len(), config)?;
    let lane = format!("(index & {}u)", config.size.lanes() - 1);

    let disassembly = decoded
        .iter()
        .map(|line| {
            let text = format!("{line}\n");
            if config.size == WaveSize::Wave64
                && matches!(
                    line.instruction,
                    Instruction::VectorCompare { .. } | Instruction::VectorCompareTyped { .. }
                )
            {
                // Only the comparison destination; source half names remain explicit.
                text.replacen(" vcc_lo,", " vcc,", 1)
            } else {
                text
            }
        })
        .collect();
    let mut ir = String::new();
    let has_mask = operations
        .iter()
        .any(|(_, operation)| matches!(operation, Op::LaneMask { .. }));
    let grid = if has_mask || config.launch == WaveLaunch::FullWavesRequired {
        ",\n    uint grid [[threads_per_grid]]"
    } else {
        ""
    };
    let float_round = float_round_helper(&decoded);
    let half_round = half_round_helper(&decoded);
    let float_convert = float_convert_helper(&decoded);
    let float_select = float_select_helper(&decoded);
    let float_math = float_math_helper(&decoded);
    let extra_math = extra_math_helpers(&decoded);
    let mut msl = format!(
        "#include <metal_stdlib>\nusing namespace metal;\n{float_round}{half_round}{float_convert}{float_select}{float_math}{extra_math}kernel void {ENTRY_POINT}(\n    device const uint* input [[buffer(0)]],\n    device uint* output [[buffer(1)]],\n    uint index [[thread_position_in_grid]]{grid}) {{\n"
    );
    if config.launch == WaveLaunch::FullWavesRequired {
        append_msl(
            &mut msl,
            &format!(
                "    if (grid == 0u || grid > 4096u || (grid & {}u) != 0u) {{ return; }}\n",
                config.size.lanes() - 1
            ),
        )?;
    }
    if operations.iter().any(|(_, operation)| {
        matches!(
            operation,
            Op::Binary(Binary::FloatAdd | Binary::FloatMul, _, _)
        )
    }) {
        append_msl(
            &mut msl,
            "    #pragma clang fp contract(off)\n    #pragma clang fp reassociate(off)\n",
        )?;
    }
    // Wave-uniform values: identical in every lane of an RDNA wave.
    let mut replay_nodes = ReplayBudget {
        wave: config.size,
        enforce_work: operations
            .iter()
            .any(|(_, op)| matches!(op, Op::Scatter { .. })),
        ..ReplayBudget::default()
    };
    for (i, &(_, op)) in operations.iter().enumerate() {
        if let Op::Gather {
            selection: GatherSelection::Table(table),
            ..
        } = op
        {
            // Count per-invocation table initialization, not GPU instructions or time.
            replay_nodes.charge(32, 1)?;
            let entries = table
                .iter()
                .map(|v| format!("{v}u"))
                .collect::<Vec<_>>()
                .join(", ");
            append_msl(
                &mut msl,
                &format!("    const uint gather_{i}[32] = {{{entries}}};\n"),
            )?;
        }
    }
    let mut uniform = Vec::with_capacity(operations.len());
    for (index, &(offset, operation)) in operations.iter().enumerate() {
        replay_nodes.charge(1, 1)?;
        let dest = Value(index);
        uniform.push(match operation {
            Op::Constant(_) | Op::LaneMask { .. } | Op::ReadLane { .. } => true,
            Op::MaskArithmetic { .. }
            | Op::DivisionPart(367 | 368, _, _)
            | Op::Load(_)
            | Op::Gather { .. }
            | Op::Scatter { .. }
            | Op::MergeExec { .. }
            | Op::MergeLanes { .. }
            | Op::WriteLane { .. }
            | Op::BitBinary(
                VectorBitBinaryOp::MbcntLoU32B32 | VectorBitBinaryOp::MbcntHiU32B32,
                _,
                _,
            ) => false,
            _ => operation.operands().iter().all(|value| uniform[value.0]),
        });
        let thread = |value: Value| value.to_string();
        let (step, statement) = match operation {
            Op::Gather { .. } | Op::Scatter { .. } => {
                let mut replay = Replay::new(
                    &mut msl,
                    &operations,
                    &uniform,
                    index,
                    &mut replay_nodes,
                    lane.clone(),
                    "index".into(),
                    true,
                );
                let value = replay.value(Value(index), 0, 0)?;
                append_msl(replay.msl, &format!("    uint {dest} = {value};\n"))?;
                let _ = writeln!(ir, "{offset:04x}: {dest} = gather.snapshot");
                continue;
            }
            Op::ReadLane { source, selector } => {
                let label = if matches!(operations[selector.0].1, Op::Constant(0)) {
                    "read.lane0"
                } else {
                    "read.lane"
                };
                let _ = writeln!(ir, "{offset:04x}: {dest} = {label} {source}, {selector}");
                emit_selected_lane(
                    &mut msl,
                    &operations,
                    &uniform,
                    index,
                    source,
                    selector,
                    &mut replay_nodes,
                )?;
                continue;
            }
            Op::Load(kind) => (
                match kind {
                    None => format!("{dest} = load.u32 input[index]"),
                    Some(kind) => format!("{dest} = {} input[index]", kind.mnemonic()),
                },
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "index", "", config.size)
                ),
            ),
            Op::MaskArithmetic { part, .. } => (
                format!("{dest} = mask.arithmetic.{part}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(
                        &thread,
                        "index",
                        &format!("(index & {}u)", config.size.lanes() - 1),
                        config.size
                    )
                ),
            ),
            Op::Constant(value) => (
                format!("{dest} = const.u32 0x{value:08x}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::Binary(operator, left, right) => (
                format!("{dest} = {} {left}, {right}", operator.operator().0),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::Unary(op, source) => (
                format!("{dest} = {} {source}", op.mnemonic()),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::Product(op, a, b) => (
                format!("{dest} = {} {a}, {b}", op.mnemonic()),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::BitBinary(op, a, b) => (
                format!("{dest} = {} {a}, {b}", op.mnemonic()),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", &lane, config.size)
                ),
            ),
            Op::DivisionPart(op, part, _) => (
                format!("{dest} = division.{op} part={part}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", &lane, config.size)
                ),
            ),
            Op::Fp64Part(op, high, _) => (
                format!("{dest} = fp64.{op} high={high}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::Ternary(op, a, b, c) => (
                format!("{dest} = {} {a}, {b}, {c}", op.mnemonic()),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::Mad64Part(signed, part, _) => (
                format!("{dest} = mad64 signed={signed} part={part}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::SadPart(opcode, part, _) => (
                format!("{dest} = multiword_sad {opcode} part={part}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::MadSad(op, clamp, a, b, c) => (
                format!("{dest} = {} clamp={clamp} {a}, {b}, {c}", op.mnemonic()),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::ScalarBranch { target, taken } => {
                let _ = writeln!(
                    ir,
                    "{offset:04x}: branch.uniform 0x{target:04x} taken={taken}"
                );
                continue;
            }
            Op::RuntimeBranch {
                condition,
                mask,
                target,
            } => {
                let suffix = condition.suffix();
                let _ = writeln!(ir, "{offset:04x}: branch.{suffix} {mask} -> 0x{target:04x}");
                continue;
            }
            Op::WriteLane {
                selector,
                data,
                old,
            } => (
                format!("{dest} = write.lane {selector}, {data}, {old}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", &lane, config.size)
                ),
            ),
            Op::MergeLanes {
                mask,
                active,
                inactive,
            } => (
                format!("{dest} = merge.lanes mask=0x{mask:08x}, {active}, {inactive}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", &lane, config.size)
                ),
            ),
            Op::MergeExec {
                mask,
                active,
                inactive,
            } => (
                format!("{dest} = merge.exec {mask}, {active}, {inactive}"),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", &lane, config.size)
                ),
            ),
            Op::JoinVcc {
                condition,
                mask,
                fallthrough,
                taken,
            } => (
                format!(
                    "{dest} = join.{} {mask}, {fallthrough}, {taken}",
                    condition.suffix()
                ),
                format!(
                    "uint {dest} = {};",
                    operation.expression(&thread, "", "", config.size)
                ),
            ),
            Op::LaneMask {
                op,
                src0,
                src1,
                src0_hi,
                src1_hi,
                exec,
                half,
            } => {
                let _ = writeln!(
                    ir,
                    "{offset:04x}: {dest} = wave.mask {} {src0}, {src1} exec=0x{exec:08x}",
                    op.mnemonic(false)
                );
                emit_lane_mask(
                    &mut msl,
                    &operations,
                    &uniform,
                    index,
                    op,
                    src0,
                    src1,
                    src0_hi,
                    src1_hi,
                    exec,
                    half,
                    &mut replay_nodes,
                )?;
                continue;
            }
            Op::Store(value) => (
                format!("store.u32 output[index], {value}"),
                format!("output[index] = {value};"),
            ),
        };
        // Writing to a String is infallible.
        let _ = writeln!(ir, "{offset:04x}: {step}");
        append_msl(&mut msl, &format!("    {statement}\n"))?;
    }
    append_msl(&mut msl, "}\n")?;
    Ok(CompiledShader {
        config,
        frame_words: 1,
        memory_guard: Vec::new(),
        disassembly,
        ir,
        msl,
    })
}

const MAX_MSL_BYTES: usize = 64 * 1024;
const MAX_REPLAY_NODES: usize = 8192;
const MAX_REPLAY_DEPTH: usize = 64;
const MAX_REPLAY_WORK: usize = 8192;
struct ReplayBudget {
    nodes: usize,
    work: usize,
    enforce_work: bool,
    wave: WaveSize,
}
impl Default for ReplayBudget {
    fn default() -> Self {
        Self {
            nodes: 0,
            work: 0,
            enforce_work: true,
            wave: WaveSize::Wave32,
        }
    }
}
impl ReplayBudget {
    fn charge(&mut self, operations: usize, multiplier: usize) -> Result<(), CompileError> {
        let total = operations
            .checked_mul(multiplier)
            .and_then(|cost| self.work.checked_add(cost))
            .filter(|&total| !self.enforce_work || total <= MAX_REPLAY_WORK)
            .ok_or_else(|| replay_error("replay weighted work exceeds 8192"))?;
        self.work = total;
        Ok(())
    }
}
fn replay_error(reason: &'static str) -> CompileError {
    CompileError::Verify { offset: 0, reason }
}
fn append_msl(msl: &mut String, text: &str) -> Result<(), CompileError> {
    if text.len() > MAX_MSL_BYTES.saturating_sub(msl.len()) {
        return Err(replay_error("generated MSL exceeds 64 KiB"));
    }
    msl.push_str(text);
    Ok(())
}

// One instance per lexical scope. Context IDs are interned; memo entries never
// escape a compare loop. Earlier uniform snapshots are reused, not re-evaluated.
struct Replay<'a> {
    msl: &'a mut String,
    operations: &'a [(usize, Op)],
    uniform: &'a [bool],
    root: usize,
    scope: String,
    budget: &'a mut ReplayBudget,
    multiplier: usize,
    scatter_depth: usize,
    contexts: Vec<(String, String)>,
    context_keys: std::collections::BTreeMap<String, usize>,
    memo: std::collections::BTreeMap<(usize, usize), String>,
    thread_context: bool,
}
impl<'a> Replay<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        msl: &'a mut String,
        operations: &'a [(usize, Op)],
        uniform: &'a [bool],
        root: usize,
        nodes: &'a mut ReplayBudget,
        lane: String,
        index: String,
        thread_context: bool,
    ) -> Self {
        Self {
            msl,
            operations,
            uniform,
            root,
            scope: root.to_string(),
            budget: nodes,
            multiplier: 1,
            scatter_depth: 0,
            contexts: vec![(lane, index)],
            context_keys: Default::default(),
            memo: Default::default(),
            thread_context,
        }
    }
    fn value(
        &mut self,
        value: Value,
        context: usize,
        depth: usize,
    ) -> Result<String, CompileError> {
        if value.0 < self.root && (self.uniform[value.0] || (context == 0 && self.thread_context)) {
            return Ok(value.to_string());
        }
        if let Some(name) = self.memo.get(&(value.0, context)) {
            return Ok(name.clone());
        }
        if depth > MAX_REPLAY_DEPTH {
            return Err(replay_error("replay depth exceeds 64"));
        }
        if self.budget.nodes >= MAX_REPLAY_NODES {
            return Err(replay_error("replay nodes exceed 8192"));
        }
        self.budget.charge(1, self.multiplier)?;
        self.budget.nodes += 1;
        let (lane, index) = self.contexts[context].clone();
        let operation = self.operations[value.0].1;
        let wave = self.budget.wave;
        let base_mask = wave.lanes() - 1;
        if depth >= MAX_REPLAY_DEPTH && matches!(operation, Op::Gather { .. } | Op::Scatter { .. })
        {
            return Err(replay_error("replay depth exceeds 64"));
        }
        if let Op::Scatter {
            address,
            data,
            offset,
            exec,
        } = operation
        {
            if self.scatter_depth != 0 {
                return Err(replay_error("nested scatter replay is unsupported"));
            }
            let multiplier = self
                .multiplier
                .checked_mul(32)
                .ok_or_else(|| replay_error("replay weighted work exceeds 8192"))?;
            // Fixed loop control, EXEC test, target calculation, comparison and assignment.
            self.budget.charge(6, multiplier)?;
            let name = format!("s{}_{}_{}", self.scope, value.0, context);
            let writer = format!("w{}_{}_{}", self.scope, value.0, context);
            append_msl(
                self.msl,
                &format!(
                    "    uint {name} = 0u;\n    for (uint {writer} = 0u; {writer} < 32u; ++{writer}) {{\n"
                ),
            )?;
            // A new lexical scope owns the writer's memoized expressions. No loop-local
            // temporary can escape, and both address/data paths carry the scatter depth.
            let writer_lane = if wave == WaveSize::Wave64 {
                format!("(({lane} & 32u) | {writer})")
            } else {
                writer.clone()
            };
            let mut body = Replay::new(
                self.msl,
                self.operations,
                self.uniform,
                self.root,
                self.budget,
                writer_lane.clone(),
                format!("((index & ~{base_mask}u) + {writer_lane})"),
                false,
            );
            body.scope = format!("{}_s{}_{}", self.scope, value.0, context);
            body.multiplier = multiplier;
            body.scatter_depth = self.scatter_depth + 1;
            let address = body.value(address, 0, depth + 1)?;
            let data = body.value(data, 0, depth + 1)?;
            let active = mask_test(exec, &writer_lane, wave);
            let destination = if wave == WaveSize::Wave64 {
                format!("({lane} & 31u)")
            } else {
                lane.clone()
            };
            append_msl(
                body.msl,
                &format!(
                    "        if ({active} && ((({address} + {offset}u) >> 2u) & 31u) == ({destination})) {{ {name} = {data}; }}\n    }}\n"
                ),
            )?;
            self.memo.insert((value.0, context), name.clone());
            return Ok(name);
        }
        let expression = if let Op::Gather {
            source,
            selection,
            exec,
        } = operation
        {
            let selected = match selection {
                GatherSelection::Address {
                    value: address,
                    offset,
                } => {
                    let address = self.value(address, context, depth)?;
                    format!("(({address} + {offset}u) >> 2u) & 31u")
                }
                GatherSelection::Table(_) => {
                    if wave == WaveSize::Wave64 {
                        format!("gather_{}[({lane}) & 31u]", value.0)
                    } else {
                        format!("gather_{}[{lane}]", value.0)
                    }
                }
            };
            let selected = if wave == WaveSize::Wave64 {
                format!("(({lane} & 32u) | ({selected}))")
            } else {
                selected
            };
            self.budget.charge(4, self.multiplier)?;
            let child = if let Some(&i) = self.context_keys.get(&selected) {
                i
            } else {
                let id = self.contexts.len();
                let name = format!("c{}_{}", self.scope, id);
                append_msl(self.msl, &format!("    uint {name} = {selected};\n"))?;
                self.context_keys.insert(selected, id);
                self.contexts
                    .push((name.clone(), format!("((index & ~{base_mask}u) + {name})")));
                id
            };
            let fetched = self.value(source, child, depth + 1)?;
            let selected_lane = &self.contexts[child].0;
            format!("{} ? {fetched} : 0u", mask_test(exec, selected_lane, wave))
        } else {
            let mut names = std::collections::BTreeMap::new();
            for operand in operation.operands() {
                names.insert(operand.0, self.value(operand, context, depth)?);
            }
            operation.expression(&|v| names[&v.0].clone(), &index, &lane, self.budget.wave)
        };
        let name = if context == 0 && lane == "lane" {
            format!("l{}", value.0)
        } else {
            format!("r{}_{}_{}", self.scope, value.0, context)
        };
        let indent = if self.contexts[0].0 == "lane" {
            "        "
        } else {
            "    "
        };
        append_msl(self.msl, &format!("{indent}uint {name} = {expression};\n"))?;
        self.memo.insert((value.0, context), name.clone());
        Ok(name)
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_selected_lane(
    msl: &mut String,
    operations: &[(usize, Op)],
    uniform: &[bool],
    index: usize,
    source: Value,
    selector: Value,
    nodes: &mut ReplayBudget,
) -> Result<(), CompileError> {
    let mask = nodes.wave.lanes() - 1;
    let zero = matches!(operations[selector.0].1, Op::Constant(0));
    let lane = if zero {
        "0u".into()
    } else {
        format!("({selector} & {mask}u)")
    };
    let source_index = if zero {
        format!("(index & ~{mask}u)")
    } else {
        format!("((index & ~{mask}u) + {lane})")
    };
    let mut replay = Replay::new(
        msl,
        operations,
        uniform,
        index,
        nodes,
        lane,
        source_index,
        false,
    );
    let source = replay.value(source, 0, 0)?;
    append_msl(
        replay.msl,
        &format!("    uint {} = {source};\n", Value(index)),
    )
}

#[allow(clippy::too_many_arguments)]
fn emit_lane_mask(
    msl: &mut String,
    operations: &[(usize, Op)],
    uniform: &[bool],
    index: usize,
    op: TypedVectorCompareOp,
    src0: Value,
    src1: Value,
    src0_hi: Option<Value>,
    src1_hi: Option<Value>,
    exec: u64,
    half: u32,
    nodes: &mut ReplayBudget,
) -> Result<(), CompileError> {
    let wave = nodes.wave;
    let base_mask = wave.lanes() - 1;
    let end = half + 32;
    nodes.charge(4, 32)?;
    let dest = Value(index);
    append_msl(
        msl,
        &format!(
            "    uint {dest} = 0u;\n    for (uint lane = {half}u; lane < {end}u; ++lane) {{\n        uint lane_index = (index & ~{base_mask}u) + lane;\n        if (lane_index >= grid) {{ break; }}\n"
        ),
    )?;
    let mut replay = Replay::new(
        msl,
        operations,
        uniform,
        index,
        nodes,
        "lane".into(),
        "lane_index".into(),
        false,
    );
    replay.multiplier = 32;
    let a = replay.value(src0, 0, 0)?;
    let b = replay.value(src1, 0, 0)?;
    let a = if let Some(high) = src0_hi {
        let high = replay.value(high, 0, 0)?;
        format!("((ulong({high}) << 32u) | ulong({a}))")
    } else {
        a
    };
    let b = if let Some(high) = src1_hi {
        let high = replay.value(high, 0, 0)?;
        format!("((ulong({high}) << 32u) | ulong({b}))")
    } else {
        b
    };
    let accumulation = if wave == WaveSize::Wave32 {
        format!("((0x{exec:08x}u >> lane) & pass) << lane")
    } else {
        format!(
            "((0x{:08x}u >> (lane & 31u)) & pass) << (lane & 31u)",
            (exec >> half) as u32
        )
    };
    append_msl(
        replay.msl,
        &format!(
            "        uint pass = ({}) ? 1u : 0u;\n        {dest} |= {accumulation};\n    }}\n",
            compare_expression(op, &a, &b)
        ),
    )
}

fn decode_fixture(
    architecture: Architecture,
    bytes: &[u8],
) -> Result<Vec<DecodedInstruction>, CompileError> {
    if bytes.is_empty() || bytes.len() > MAX_CODE_BYTES || !bytes.len().is_multiple_of(4) {
        return Err(CompileError::InvalidLength { bytes: bytes.len() });
    }
    xenora_decoder::decode(architecture, bytes).map_err(CompileError::Decode)
}

fn lift(
    decoded: &[DecodedInstruction],
    code_len: usize,
    config: WaveConfig,
) -> Result<Vec<(usize, Op)>, CompileError> {
    let launch = config.launch;
    let wave = config.size;
    let lane_mask = wave.lanes() - 1;
    let mut operations = Vec::new();
    let mut registers = [None::<Value>; 256];
    let mut facts = Vec::<KnownBits>::new();
    let mut pending_load = None;
    let mut pending_ds: Option<(usize, Value)> = None;
    let mut stored = false;
    let mut store_pending = false;
    let mut scalars = [None; 128];
    // Each half retains independent provenance: known in scalars, runtime here,
    // or unknown in both. A half write invalidates only that runtime slot.
    let mut lane_scalars = [None::<Value>; 128];
    scalars[126] = Some(u32::MAX);
    // Wave32 high EXEC has no established initial numeric value in this ABI.
    if wave == WaveSize::Wave64 {
        scalars[127] = Some(u32::MAX);
    }
    let mut scc = None;
    let mut skip_before = 0;
    // Open runtime VCC region: end, mask, polarity and pre-branch VGPRs.
    let mut region: Option<(usize, MaskValue, MaskCondition, [Option<Value>; 256])> = None;

    // Every decoded instruction must satisfy the fixture layout and binding
    // contract, even when a known branch skips it.
    for (index, instruction) in decoded.iter().enumerate() {
        let offset = instruction.offset;
        let reason = match instruction.instruction {
            Instruction::ScalarMask { op, .. }
                if !matches!(op.opcode(), 9 | 10 | 44 | 45)
                    && op.is_64() != (wave == WaveSize::Wave64) =>
            {
                "SAVEEXEC operand width must match the configured wave width"
            }

            Instruction::ReadLaneB32 { dst, lane, .. }
                if wave == WaveSize::Wave64 && dst == lane =>
            {
                "Wave64 READLANE scalar source/destination overlap"
            }
            Instruction::VectorCompare {
                src0: VectorSource::Scalar(106 | 107),
                ..
            }
            | Instruction::VectorCompareTyped {
                src0: VectorSource::Scalar(106 | 107),
                ..
            } if wave == WaveSize::Wave64 => {
                "Wave64 comparison explicit VCC source/destination overlap"
            }
            Instruction::DsSwizzleB32 {
                offset: immediate, ..
            } if (0xc000..0xe000).contains(&immediate) && immediate & 31 != 0 => {
                "DS_SWIZZLE masked rotate rejected: primary source conflict between AMD examples and pseudocode"
            }
            Instruction::Branch { target }
            | Instruction::BranchSccZero { target }
            | Instruction::BranchSccOne { target }
            | Instruction::BranchExecNonZero { target }
            | Instruction::BranchExecZero { target }
            | Instruction::BranchVccNonZero { target }
            | Instruction::BranchVccZero { target }
                if target <= offset
                    || decoded
                        .binary_search_by_key(&target, |instruction| instruction.offset)
                        .is_err() =>
            {
                "branch target must be a forward instruction boundary"
            }
            Instruction::BufferLoadDword {
                index, resource, ..
            }
            | Instruction::BufferLoadNarrow {
                index, resource, ..
            } if (index, resource) != (0, 0) => "unsupported resource or buffer index",
            Instruction::BufferStoreDword {
                index, resource, ..
            } if (index, resource) != (0, 4) => "unsupported resource or buffer index",
            Instruction::DsPermuteB32 { .. }
            | Instruction::DsBpermuteB32 { .. }
            | Instruction::DsSwizzleB32 { .. }
            | Instruction::Permlane16B32 { .. }
                if launch != Wave32Launch::FullWavesRequired =>
            {
                "gathers require full Wave32 launch"
            }
            Instruction::Export { .. }
            | Instruction::Interpolate { .. }
            | Instruction::ImageSampleLz { .. }
            | Instruction::ImageSampleLzArray { .. }
            | Instruction::ImageStore2D { .. } => {
                "graphics instruction is unsupported in a compute fixture"
            }
            Instruction::EndProgram if index + 1 != decoded.len() => {
                return Err(CompileError::Verify {
                    offset: decoded[index + 1].offset,
                    reason: "instruction follows program termination",
                });
            }
            _ => continue,
        };
        return Err(CompileError::Verify { offset, reason });
    }

    for instruction in decoded {
        let offset = instruction.offset;
        let error = |reason| CompileError::Verify { offset, reason };
        if let Some((end, mask, condition, before)) = region
            && offset >= end
        {
            region = None;
            for slot in 0..registers.len() {
                if let (Some(fallthrough), Some(taken)) = (registers[slot], before[slot])
                    && fallthrough.0 != taken.0
                {
                    let next = Value(operations.len());
                    operations.push((
                        end,
                        Op::JoinVcc {
                            condition,
                            mask,
                            fallthrough,
                            taken,
                        },
                    ));
                    let (left, right) = (facts[fallthrough.0], facts[taken.0]);
                    // Keep up to two candidate values when both edges have them.
                    let values = match (left.values, right.values) {
                        (Some([a, b]), Some([c, d])) => {
                            let mut union = vec![a, b, c, d];
                            union.sort_unstable();
                            union.dedup();
                            match union.as_slice() {
                                [only] => Some([*only; 2]),
                                [first, second] => Some([*first, *second]),
                                _ => None,
                            }
                        }
                        _ => None,
                    };
                    facts.push(KnownBits {
                        zero: left.zero & right.zero,
                        one: left.one & right.one,
                        values,
                    });
                    registers[slot] = Some(next);
                }
            }
        }
        // docs/shaders/vector-compare.md section 6: checked whatever EXEC is.
        if let Some((_, _, condition, before)) = &region {
            match instruction.instruction {
                Instruction::VectorLshlrevB32 { src0, .. }
                | Instruction::VectorLshrrevB32 { src0, .. }
                | Instruction::VectorAshrrevI32 { src0, .. }
                | Instruction::VectorAndB32 { src0, .. }
                | Instruction::VectorOrB32 { src0, .. }
                | Instruction::VectorXorB32 { src0, .. }
                    if !matches!(src0, VectorSource::Register(_)) =>
                {
                    return Err(error(if *condition == MaskCondition::Zero {
                        "runtime s_cbranch_vccz integer SRC0 must be a VGPR"
                    } else {
                        "runtime s_cbranch_vccnz integer SRC0 must be a VGPR"
                    }));
                }
                _ => {}
            }
            let dst = match instruction.instruction {
                Instruction::MoveB32 { dst, .. }
                | Instruction::AddNoCarryU32 { dst, .. }
                | Instruction::VectorLshlrevB32 { dst, .. }
                | Instruction::VectorLshrrevB32 { dst, .. }
                | Instruction::VectorAshrrevI32 { dst, .. }
                | Instruction::VectorAndB32 { dst, .. }
                | Instruction::VectorOrB32 { dst, .. }
                | Instruction::VectorXorB32 { dst, .. } => dst,
                _ => {
                    return Err(error(if *condition == MaskCondition::Zero {
                        "code skipped by a runtime s_cbranch_vccz may contain only v_mov_b32, v_add_nc_u32_e64 and the hand-written integer VOP2 forms"
                    } else {
                        "code skipped by a runtime s_cbranch_vccnz may contain only v_mov_b32, v_add_nc_u32_e64 and the hand-written integer VOP2 forms"
                    }));
                }
            };
            if before[usize::from(dst)].is_none() {
                return Err(error(if *condition == MaskCondition::Zero {
                    "a VGPR written under a runtime s_cbranch_vccz must be initialized before the branch"
                } else {
                    "a VGPR written under a runtime s_cbranch_vccnz must be initialized before the branch"
                }));
            }
        }
        let read = |register: u8| {
            registers[usize::from(register)].ok_or_else(|| {
                error("source register is uninitialized, pending a load wait, or reserved for indexing")
            })
        };
        if offset < skip_before {
            continue;
        }
        let runtime_exec = lane_scalars[126].is_some()
            || (wave == WaveSize::Wave64 && lane_scalars[127].is_some());
        if runtime_exec
            && !matches!(
                instruction.instruction,
                Instruction::MoveB32 { .. }
                    | Instruction::AddNoCarryU32 { .. }
                    | Instruction::VectorLshlrevB32 { .. }
                    | Instruction::VectorLshrrevB32 { .. }
                    | Instruction::VectorAshrrevI32 { .. }
                    | Instruction::VectorAndB32 { .. }
                    | Instruction::VectorOrB32 { .. }
                    | Instruction::VectorXorB32 { .. }
                    | Instruction::VectorCompare { .. }
                    | Instruction::VectorCompareTyped { .. }
                    | Instruction::ScalarMoveB32 { .. }
                    | Instruction::EndProgram
                    | Instruction::WaitLoad
                    | Instruction::WaitVmcnt
                    | Instruction::WaitStore
                    | Instruction::WaitLgkm
            )
        {
            return Err(error(
                "instruction unsupported under runtime EXEC; restore EXEC first",
            ));
        }
        // Static EXEC is an upper bound only for a half with runtime provenance.
        let exec_half = |slot: usize| match (scalars[slot], lane_scalars[slot]) {
            (_, Some(_)) => Ok(u32::MAX),
            (Some(bits), None) => Ok(bits),
            (None, None) => Err(error("EXEC half has no known or runtime value")),
        };
        let mut exec = u64::from(exec_half(126)?);
        if wave == WaveSize::Wave64 {
            exec |= u64::from(exec_half(127)?) << 32;
        }
        let exec_value = if runtime_exec {
            let mut projection = |slot: usize| {
                lane_scalars[slot].unwrap_or_else(|| {
                    constant(
                        &mut operations,
                        &mut facts,
                        offset,
                        (exec >> ((slot - 126) * 32)) as u32,
                    )
                })
            };
            Some(MaskValue {
                lo: projection(126),
                hi: if wave == WaveSize::Wave64 {
                    Some(projection(127))
                } else {
                    None
                },
            })
        } else {
            None
        };
        // Constant scalar writes invalidate any older lane-derived value. Untaken
        // conditional writes preserve both pieces of scalar state.
        let scalar_write = match instruction.instruction {
            Instruction::ScalarMoveB32 { dst, .. }
            | Instruction::ScalarUnary { dst, .. }
            | Instruction::ScalarAlu { dst, .. }
            | Instruction::ScalarBitSetB32 { dst, .. } => Some(dst),
            Instruction::ScalarConditionalMoveB32 { dst, .. }
            | Instruction::ScalarConditionalMoveImmediateI32 { dst, .. }
                if scc == Some(true) =>
            {
                Some(dst)
            }
            _ => None,
        };
        let scalar_sources = lane_scalars;
        if let Some(dst) = scalar_write.and_then(|dst| lane_scalars.get_mut(usize::from(dst))) {
            *dst = None;
        }
        let read_scalar = |source| match source {
            ScalarSource::Register(register) if scalar_sources[usize::from(register)].is_some() => {
                Err(error(
                    "scalar source has no known value; runtime scalar ALU unsupported",
                ))
            }
            ScalarSource::Immediate(value) => Ok(value),
            ScalarSource::Register(register) => scalars
                .get(usize::from(register))
                .copied()
                .flatten()
                .ok_or_else(|| error("scalar source has no known value")),
        };
        // Scalar instructions and waits still execute when all lanes are inactive.
        if exec == 0 {
            match instruction.instruction {
                Instruction::MoveB32 { .. }
                | Instruction::AddNoCarryU32 { .. }
                | Instruction::VectorLshlrevB32 { .. }
                | Instruction::VectorLshrrevB32 { .. }
                | Instruction::VectorAshrrevI32 { .. }
                | Instruction::VectorAndB32 { .. }
                | Instruction::VectorOrB32 { .. }
                | Instruction::VectorXorB32 { .. }
                | Instruction::VectorAddF32 { .. }
                | Instruction::VectorMulF32 { .. }
                | Instruction::VectorAlu { .. }
                | Instruction::VectorUnary { .. }
                | Instruction::VectorUnaryE64 { .. }
                | Instruction::VectorBinaryE64 { .. }
                | Instruction::VectorClampedE64 { .. }
                | Instruction::VectorProduct { .. }
                | Instruction::VectorBitBinary { .. }
                | Instruction::VectorMadSad { .. }
                | Instruction::MultiwordSad { .. }
                | Instruction::VectorFp64 { .. }
                | Instruction::VectorWide { .. }
                | Instruction::VectorTernary { .. } => continue,
                _ => {}
            }
        }
        if exec != wave.full_mask()
            && matches!(
                instruction.instruction,
                Instruction::BufferLoadDword { .. }
                    | Instruction::BufferLoadNarrow { .. }
                    | Instruction::BufferStoreDword { .. }
            )
        {
            return Err(error(if wave == WaveSize::Wave64 {
                "vector memory requires full Wave64 EXEC"
            } else {
                "vector memory requires full Wave32 EXEC"
            }));
        }
        let next = Value(operations.len());
        let normalized = match instruction.instruction {
            Instruction::VectorCompare { op, src0, src1 } => Instruction::VectorCompareTyped {
                op: op.into(),
                src0,
                src1,
                wide: false,
            },
            other => other,
        };
        let (dest, operation) = match normalized {
            Instruction::VectorMask {
                op,
                dst,
                src0,
                src1,
                ..
            } => {
                // This bounded contract accepts only compile-time EXEC/VCC inputs.
                // Carry output remains a runtime mask, available to existing readers.
                let mut vcc = if op.reads_vcc() {
                    u64::from(read_scalar(ScalarSource::Register(106))?)
                } else {
                    0
                };
                if op.reads_vcc() && wave == WaveSize::Wave64 {
                    vcc |= u64::from(read_scalar(ScalarSource::Register(107))?) << 32;
                }
                if exec == 0 {
                    if op.writes_vcc() {
                        scalars[106] = Some(0);
                        scalars[107] = if wave == WaveSize::Wave64 {
                            Some(0)
                        } else {
                            None
                        };
                        lane_scalars[106] = None;
                        lane_scalars[107] = None;
                    }
                    continue;
                }
                let (a, b) = (read(src0)?, read(src1)?);
                let (a, b) = if op.reverses() { (b, a) } else { (a, b) };
                if op.writes_vcc() {
                    let carry = Value(operations.len());
                    operations.push((
                        offset,
                        Op::MaskArithmetic {
                            part: if op.subtracts() { 4 } else { 2 },
                            a,
                            b,
                            vcc,
                        },
                    ));
                    facts.push(KnownBits::UNKNOWN);
                    let zero = constant(&mut operations, &mut facts, offset, 0);
                    for half in 0..if wave == WaveSize::Wave64 { 2 } else { 1 } {
                        let value = Value(operations.len());
                        operations.push((
                            offset,
                            Op::LaneMask {
                                op: TypedVectorCompareOp::from_opcode(197).unwrap(),
                                src0: carry,
                                src1: zero,
                                src0_hi: None,
                                src1_hi: None,
                                exec,
                                half: half * 32,
                            },
                        ));
                        facts.push(KnownBits::UNKNOWN);
                        scalars[106 + half as usize] = None;
                        lane_scalars[106 + half as usize] = Some(value);
                    }
                    if wave == WaveSize::Wave32 {
                        scalars[107] = None;
                        lane_scalars[107] = None;
                    }
                }
                (
                    Some(dst),
                    Op::MaskArithmetic {
                        part: if op.subtracts() {
                            3
                        } else {
                            u8::from(op.writes_vcc())
                        },
                        a,
                        b,
                        vcc,
                    },
                )
            }
            Instruction::DsPermuteB32 {
                dst,
                addr,
                data,
                offset: immediate,
            } => {
                let slot = usize::from(dst);
                if dst == 0 || pending_ds.is_some() || pending_load.is_some_and(|(r, _)| r == slot)
                {
                    return Err(error(
                        "scatter writes reserved/pending destination or overlaps DS",
                    ));
                }
                let address = read(addr)?;
                let data = read(data)?;
                let old = registers[slot];
                operations.push((
                    offset,
                    Op::Scatter {
                        address,
                        data,
                        offset: immediate,
                        exec,
                    },
                ));
                facts.push(KnownBits::UNKNOWN);
                let value =
                    merge_lanes(&mut operations, &mut facts, offset, exec, next, old, wave)?;
                registers[slot] = None;
                pending_ds = Some((slot, value));
                continue;
            }
            Instruction::DsBpermuteB32 { dst, .. }
            | Instruction::DsSwizzleB32 { dst, .. }
            | Instruction::Permlane16B32 { dst, .. } => {
                let slot = usize::from(dst);
                let is_ds = !matches!(instruction.instruction, Instruction::Permlane16B32 { .. });
                if dst == 0
                    || pending_load.is_some_and(|(r, _)| r == slot)
                    || pending_ds.is_some_and(|(r, _)| r == slot)
                    || (is_ds && pending_ds.is_some())
                {
                    return Err(error(
                        "gather writes reserved/pending destination or overlaps DS",
                    ));
                }
                let (source, selection) = match instruction.instruction {
                    Instruction::DsBpermuteB32 {
                        addr, data, offset, ..
                    } => (
                        read(data)?,
                        GatherSelection::Address {
                            value: read(addr)?,
                            offset,
                        },
                    ),
                    Instruction::DsSwizzleB32 { src, offset, .. } => {
                        if exec != wave.full_mask() {
                            return Err(error("swizzle requires full EXEC"));
                        }
                        (read(src)?, GatherSelection::Table(swizzle_table(offset)))
                    }
                    Instruction::Permlane16B32 {
                        src,
                        select_lo,
                        select_hi,
                        cross_row,
                        ..
                    } => {
                        if exec != wave.full_mask() {
                            return Err(error("permlane requires full EXEC"));
                        }
                        let lo = read_scalar(ScalarSource::Register(select_lo))?;
                        let hi = read_scalar(ScalarSource::Register(select_hi))?;
                        let table = std::array::from_fn(|i| {
                            let nibble = (if i & 15 < 8 { lo } else { hi } >> ((i & 7) * 4)) & 15;
                            (((i as u32 & 16) ^ if cross_row { 16 } else { 0 }) | nibble) as u8
                        });
                        (read(src)?, GatherSelection::Table(table))
                    }
                    _ => unreachable!(),
                };
                let old = registers[slot];
                operations.push((
                    offset,
                    Op::Gather {
                        source,
                        selection,
                        exec,
                    },
                ));
                facts.push(KnownBits::UNKNOWN);
                let value =
                    merge_lanes(&mut operations, &mut facts, offset, exec, next, old, wave)?;
                if is_ds {
                    registers[slot] = None;
                    pending_ds = Some((slot, value));
                } else {
                    registers[slot] = Some(value);
                }
                continue;
            }
            Instruction::WaitLgkm => {
                if let Some((slot, value)) = pending_ds.take() {
                    registers[slot] = Some(value);
                }
                continue;
            }
            Instruction::WriteLaneB32 { dst, src, lane } => {
                let selected = scalars[usize::from(lane)].map(|bits| bits & lane_mask);
                let runtime_selector = if selected.is_none() {
                    if launch != WaveLaunch::FullWavesRequired {
                        return Err(error("runtime lane write selector requires full waves"));
                    }
                    Some(
                        lane_scalars[usize::from(lane)]
                            .ok_or_else(|| error("lane write selector has no captured value"))?,
                    )
                } else {
                    None
                };
                let old = read(dst)?;
                let value = match src {
                    ScalarSource::Immediate(bits) => {
                        constant(&mut operations, &mut facts, offset, bits)
                    }
                    ScalarSource::Register(src @ 0..=105) => {
                        if let Some(bits) = scalars[usize::from(src)] {
                            constant(&mut operations, &mut facts, offset, bits)
                        } else {
                            lane_scalars[usize::from(src)]
                                .ok_or_else(|| error("scalar source has no known value"))?
                        }
                    }
                    ScalarSource::Register(_) => {
                        return Err(error(
                            "lane write data requires an ordinary SGPR or constant",
                        ));
                    }
                };
                let written = if let Some(selector) = runtime_selector {
                    let next = Value(operations.len());
                    operations.push((
                        offset,
                        Op::WriteLane {
                            selector,
                            data: value,
                            old,
                        },
                    ));
                    facts.push(KnownBits {
                        zero: facts[value.0].zero & facts[old.0].zero,
                        one: facts[value.0].one & facts[old.0].one,
                        values: None,
                    });
                    next
                } else {
                    merge_lanes(
                        &mut operations,
                        &mut facts,
                        offset,
                        1u64 << selected.unwrap(),
                        value,
                        Some(old),
                        wave,
                    )?
                };
                registers[usize::from(dst)] = Some(written);
                continue;
            }
            Instruction::ReadFirstLaneB32 { dst, src }
            | Instruction::ReadLaneB32 { dst, src, .. } => {
                if dst < 8 {
                    return Err(error("lane read would modify a resource descriptor"));
                }
                let source = read(src)?;
                let selector = match instruction.instruction {
                    Instruction::ReadFirstLaneB32 { .. } => {
                        let lane = if exec == 0 { 0 } else { exec.trailing_zeros() };
                        if lane != 0 && launch == Wave32Launch::PartialAllowed {
                            return Err(error(
                                "lane read requires selected lane zero for partial-wave safety",
                            ));
                        }
                        constant(&mut operations, &mut facts, offset, lane)
                    }
                    Instruction::ReadLaneB32 { lane, .. } => {
                        if let Some(bits) = scalars[usize::from(lane)] {
                            if bits & lane_mask != 0 && launch == Wave32Launch::PartialAllowed {
                                return Err(error(
                                    "lane read requires selected lane zero for partial-wave safety",
                                ));
                            }
                            constant(&mut operations, &mut facts, offset, bits & lane_mask)
                        } else if launch == Wave32Launch::FullWavesRequired {
                            lane_scalars[usize::from(lane)]
                                .ok_or_else(|| error("scalar source has no known value"))?
                        } else {
                            return Err(error("scalar source has no known value"));
                        }
                    }
                    _ => unreachable!(),
                };
                let next = Value(operations.len());
                operations.push((offset, Op::ReadLane { source, selector }));
                facts.push(KnownBits::UNKNOWN);
                scalars[usize::from(dst)] = None;
                lane_scalars[usize::from(dst)] = Some(next);
                continue;
            }
            Instruction::BufferLoadDword { data, .. }
            | Instruction::BufferLoadNarrow { data, .. } => {
                let slot = usize::from(data);
                if data == 0
                    || pending_load.is_some()
                    || pending_ds.is_some_and(|(dst, _)| dst == slot)
                {
                    return Err(error(
                        "load writes the index register or another load is outstanding",
                    ));
                }
                registers[slot] = None;
                pending_load = Some((slot, next));
                let kind = match instruction.instruction {
                    Instruction::BufferLoadNarrow { kind, .. } => Some(kind),
                    _ => None,
                };
                (None, Op::Load(kind))
            }
            Instruction::BufferStoreDword { data, .. } => {
                if stored {
                    return Err(error("only one output store is supported"));
                }
                stored = true;
                store_pending = true;
                (None, Op::Store(read(data)?))
            }
            Instruction::WaitLoad | Instruction::WaitVmcnt => {
                if let Some((register, value)) = pending_load.take() {
                    registers[register] = Some(value);
                }
                continue;
            }
            Instruction::WaitStore => {
                store_pending = false;
                continue;
            }
            Instruction::ScalarRelative { opcode, dst, src } => {
                let m0 = read_scalar(ScalarSource::Register(124))?;
                let pair = matches!(opcode, 47 | 49);
                if pair && m0 & 1 != 0 {
                    return Err(error("relative scalar pair requires even M0"));
                }
                let source_index = if opcode == 73 {
                    m0 & 1023
                } else if matches!(opcode, 46 | 47) {
                    m0
                } else {
                    0
                };
                let destination_index = if opcode == 73 {
                    (m0 >> 16) & 1023
                } else if matches!(opcode, 48 | 49) {
                    m0
                } else {
                    0
                };
                let resolve = |base: u8, index: u32| {
                    base.checked_add(
                        u8::try_from(index)
                            .map_err(|_| error("relative SGPR index out of range"))?,
                    )
                    .filter(|r| *r <= if pair { 104 } else { 105 })
                    .ok_or_else(|| error("relative SGPR address out of range"))
                };
                let src = resolve(src, source_index)?;
                let dst = resolve(dst, destination_index)?;
                if dst < 8 {
                    return Err(error("relative move writes a resource descriptor"));
                }
                // Snapshot the entire pair before either potentially aliased write.
                let low = read_scalar(ScalarSource::Register(src))?;
                let high = if pair {
                    Some(read_scalar(ScalarSource::Register(src + 1))?)
                } else {
                    None
                };
                scalars[usize::from(dst)] = Some(low);
                lane_scalars[usize::from(dst)] = None;
                if let Some(high) = high {
                    scalars[usize::from(dst) + 1] = Some(high);
                    lane_scalars[usize::from(dst) + 1] = None;
                }
                continue;
            }
            Instruction::VectorRelative {
                opcode, dst, src, ..
            } => {
                let m0 = if opcode == 101 {
                    0
                } else {
                    read_scalar(ScalarSource::Register(124))?
                };
                let split = matches!(opcode, 72 | 104);
                let si = if split {
                    m0 & 1023
                } else if matches!(opcode, 67 | 68) {
                    m0
                } else {
                    0
                };
                let di = if split {
                    (m0 >> 16) & 1023
                } else if matches!(opcode, 66 | 68) {
                    m0
                } else {
                    0
                };
                let resolve = |base: u8, index: u32| {
                    u32::from(base)
                        .checked_add(index)
                        .filter(|r| *r <= 255)
                        .map(|r| r as u8)
                        .ok_or_else(|| error("relative VGPR address out of range"))
                };
                let src = resolve(src, si)?;
                let dst = resolve(dst, di)?;
                if exec == 0 {
                    continue;
                }
                let swap = matches!(opcode, 101 | 104);
                for r in [Some(dst), swap.then_some(src)].into_iter().flatten() {
                    if r == 0
                        || pending_load.is_some_and(|(p, _)| p == usize::from(r))
                        || pending_ds.is_some_and(|(p, _)| p == usize::from(r))
                    {
                        return Err(error(
                            "relative write targets index register or pending load",
                        ));
                    }
                }
                let source = read(src)?;
                let old = if swap {
                    Some(read(dst)?)
                } else {
                    registers[usize::from(dst)]
                };
                let destination =
                    merge_lanes(&mut operations, &mut facts, offset, exec, source, old, wave)?;
                let swapped = if swap {
                    Some(merge_lanes(
                        &mut operations,
                        &mut facts,
                        offset,
                        exec,
                        old.unwrap(),
                        Some(source),
                        wave,
                    )?)
                } else {
                    None
                };
                registers[usize::from(dst)] = Some(destination);
                if let Some(value) = swapped {
                    registers[usize::from(src)] = Some(value);
                }
                continue;
            }
            Instruction::MoveB32 {
                dst,
                src: VectorSource::Register(src),
            } => {
                let value = read(src)?;
                let slot = usize::from(dst);
                if dst == 0
                    || (pending_load.is_some_and(|(register, _)| register == slot)
                        || pending_ds.is_some_and(|(register, _)| register == slot))
                {
                    return Err(error(
                        "move writes the index register or replaces a pending load",
                    ));
                }
                registers[slot] = Some(merge_exec(
                    &mut operations,
                    &mut facts,
                    offset,
                    exec,
                    value,
                    registers[slot],
                    wave,
                    exec_value,
                )?);
                continue;
            }
            Instruction::MoveB32 {
                dst,
                src: VectorSource::Immediate(value),
            } => (Some(dst), Op::Constant(value)),
            Instruction::MoveB32 {
                dst,
                src: VectorSource::Scalar(register),
            } if matches!(register, 106 | 107 | 126 | 127)
                && let Some(mask) = lane_scalars[usize::from(register)] =>
            {
                let slot = usize::from(dst);
                if dst == 0
                    || (pending_load.is_some_and(|(register, _)| register == slot)
                        || pending_ds.is_some_and(|(register, _)| register == slot))
                {
                    return Err(error(
                        "move writes the index register or replaces a pending load",
                    ));
                }
                registers[slot] = Some(merge_exec(
                    &mut operations,
                    &mut facts,
                    offset,
                    exec,
                    mask,
                    registers[slot],
                    wave,
                    exec_value,
                )?);
                continue;
            }
            Instruction::MoveB32 {
                dst,
                src: VectorSource::Scalar(register),
            } if register <= 105
                && scalars[usize::from(register)].is_none()
                && let Some(value) = lane_scalars[usize::from(register)] =>
            {
                let slot = usize::from(dst);
                if dst == 0
                    || (pending_load.is_some_and(|(pending, _)| pending == slot)
                        || pending_ds.is_some_and(|(pending, _)| pending == slot))
                {
                    return Err(error(
                        "move writes the index register or replaces a pending load",
                    ));
                }
                registers[slot] = Some(merge_exec(
                    &mut operations,
                    &mut facts,
                    offset,
                    exec,
                    value,
                    registers[slot],
                    wave,
                    exec_value,
                )?);
                continue;
            }
            // Other SGPR values must be known during translation.
            Instruction::MoveB32 {
                dst,
                src: VectorSource::Scalar(register),
            } => (
                Some(dst),
                Op::Constant(read_scalar(ScalarSource::Register(register))?),
            ),
            Instruction::AddNoCarryU32 { dst, src0, src1 } => {
                (Some(dst), Op::Binary(Binary::Add, read(src0)?, read(src1)?))
            }
            Instruction::VectorLshlrevB32 { dst, src0, src1 }
            | Instruction::VectorLshrrevB32 { dst, src0, src1 }
            | Instruction::VectorAshrrevI32 { dst, src0, src1 }
            | Instruction::VectorAndB32 { dst, src0, src1 }
            | Instruction::VectorOrB32 { dst, src0, src1 }
            | Instruction::VectorXorB32 { dst, src0, src1 } => {
                let left = match src0 {
                    VectorSource::Register(register) => read(register)?,
                    VectorSource::Scalar(register) if matches!(register, 106 | 107 | 126 | 127) => {
                        match (
                            lane_scalars[usize::from(register)],
                            scalars[usize::from(register)],
                        ) {
                            (Some(mask), _) => mask,
                            (None, Some(bits)) => {
                                constant(&mut operations, &mut facts, offset, bits)
                            }
                            (None, None) => {
                                return Err(error(if register >= 126 {
                                    "scalar source has no known value"
                                } else {
                                    "vector integer reads uninitialized VCC_LO"
                                }));
                            }
                        }
                    }
                    VectorSource::Scalar(register) => {
                        let bits = read_scalar(ScalarSource::Register(register))?;
                        constant(&mut operations, &mut facts, offset, bits)
                    }
                    VectorSource::Immediate(bits) => {
                        constant(&mut operations, &mut facts, offset, bits)
                    }
                };
                let right = read(src1)?;
                let (operator, left, right) = match instruction.instruction {
                    Instruction::VectorLshlrevB32 { .. } => (Binary::ShiftLeft, right, left),
                    Instruction::VectorLshrrevB32 { .. } => (Binary::ShiftRight, right, left),
                    Instruction::VectorAshrrevI32 { .. } => {
                        (Binary::ArithmeticShiftRight, right, left)
                    }
                    Instruction::VectorAndB32 { .. } => (Binary::And, left, right),
                    Instruction::VectorOrB32 { .. } => (Binary::Or, left, right),
                    _ => (Binary::Xor, left, right),
                };
                (Some(dst), Op::Binary(operator, left, right))
            }
            Instruction::ScalarWide {
                op,
                dst,
                src0,
                src1,
            } => {
                if !op.compares() && dst < 8 {
                    return Err(error(
                        "wide scalar write would modify a resource descriptor",
                    ));
                }
                let flag = if op.reads_scc() {
                    scc.ok_or_else(|| error("wide scalar instruction reads uninitialized SCC"))?
                } else {
                    false
                };
                if op.code() == 6 && !flag {
                    continue;
                }
                let pair = |reg: u8, wide: bool| -> Result<u64, CompileError> {
                    let low = u64::from(read_scalar(ScalarSource::Register(reg))?);
                    Ok(low
                        | if wide {
                            u64::from(read_scalar(ScalarSource::Register(reg + 1))?) << 32
                        } else {
                            0
                        })
                };
                let a = pair(src0, op.first_pair())?;
                let b = if op.binary() {
                    pair(src1, op.second_pair())?
                } else {
                    0
                };
                let old = if op.reads_destination() {
                    pair(dst, true)?
                } else {
                    0
                };
                let (value, condition) = op.evaluate(a, b, old, flag);
                if !op.compares() {
                    scalars[usize::from(dst)] = Some(value as u32);
                    lane_scalars[usize::from(dst)] = None;
                    if op.destination_pair() {
                        scalars[usize::from(dst) + 1] = Some((value >> 32) as u32);
                        lane_scalars[usize::from(dst) + 1] = None;
                    }
                }
                if let Some(flag) = condition {
                    scc = Some(flag);
                }
                continue;
            }
            Instruction::ScalarMoveB32 { dst, src } => {
                let value = read_scalar(src)?;
                if dst < 8 {
                    return Err(error("scalar move would modify a resource descriptor"));
                }
                let slot = scalars
                    .get_mut(usize::from(dst))
                    .ok_or_else(|| error("scalar destination exceeds the fixture register file"))?;
                *slot = Some(value);
                continue;
            }
            Instruction::ScalarBitSetB32 { dst, index, value } => {
                if dst < 8 {
                    return Err(error(
                        "scalar bit update would modify a resource descriptor",
                    ));
                }
                let old = read_scalar(ScalarSource::Register(dst))?;
                let index = read_scalar(index)?;
                scalars[usize::from(dst)] = Some(scalar_bit_set(old, index, value));
                continue;
            }
            Instruction::ScalarBitCompareB32 { src, index, value } => {
                scc = Some(scalar_bit_test(
                    read_scalar(src)?,
                    read_scalar(index)?,
                    value,
                ));
                continue;
            }
            Instruction::ScalarConditionalMoveB32 { dst, .. }
            | Instruction::ScalarConditionalMoveImmediateI32 { dst, .. } => {
                if dst < 8 {
                    return Err(error(
                        "scalar conditional move would modify a resource descriptor",
                    ));
                }
                let take =
                    scc.ok_or_else(|| error("scalar conditional move reads uninitialized SCC"))?;
                if take {
                    let value = match instruction.instruction {
                        Instruction::ScalarConditionalMoveB32 { src, .. } => read_scalar(src)?,
                        Instruction::ScalarConditionalMoveImmediateI32 { immediate, .. } => {
                            immediate as i32 as u32
                        }
                        _ => unreachable!(),
                    };
                    scalars[usize::from(dst)] = Some(value);
                }
                continue;
            }
            Instruction::ScalarMask { op, dst, src } => {
                if region.is_some() {
                    return Err(error("scalar mask operation in runtime branch region"));
                }
                let low = read_scalar(ScalarSource::Register(src))?;
                let source = if op.is_64() {
                    u64::from(low)
                        | (u64::from(read_scalar(ScalarSource::Register(src + 1))?) << 32)
                } else {
                    u64::from(low)
                };
                let (destination, new_exec, flag) = op.evaluate(source, exec);
                scalars[usize::from(dst)] = Some(destination as u32);
                lane_scalars[usize::from(dst)] = None;
                if op.is_64() {
                    scalars[usize::from(dst + 1)] = Some((destination >> 32) as u32);
                    lane_scalars[usize::from(dst + 1)] = None;
                }
                if !matches!(op.opcode(), 9 | 10 | 44 | 45) {
                    scalars[126] = Some(new_exec as u32);
                    lane_scalars[126] = None;
                    if wave == WaveSize::Wave64 {
                        scalars[127] = Some((new_exec >> 32) as u32);
                        lane_scalars[127] = None;
                    }
                }
                scc = Some(flag);
                continue;
            }
            Instruction::ScalarUnary { op, dst, src } => {
                let src = read_scalar(src)?;
                if dst < 8 {
                    return Err(error("scalar unary would modify a resource descriptor"));
                }
                let (value, flag) = op.evaluate(src);
                let slot = scalars
                    .get_mut(usize::from(dst))
                    .ok_or_else(|| error("scalar destination exceeds the fixture register file"))?;
                *slot = Some(value);
                if let Some(flag) = flag {
                    scc = Some(flag);
                }
                continue;
            }
            Instruction::ScalarAlu {
                op,
                dst,
                src0,
                src1,
            } => {
                let (src0, src1) = (read_scalar(src0)?, read_scalar(src1)?);
                let scc_in = if op.reads_scc() {
                    scc.ok_or_else(|| error("SOP2 SCC input reads uninitialized SCC"))?
                } else {
                    false
                };
                if dst < 8 {
                    return Err(error("scalar ALU would modify a resource descriptor"));
                }
                let (value, flag) = op.evaluate(src0, src1, scc_in);
                let slot = scalars
                    .get_mut(usize::from(dst))
                    .ok_or_else(|| error("scalar destination exceeds the fixture register file"))?;
                *slot = Some(value);
                if let Some(flag) = flag {
                    scc = Some(flag);
                }
                continue;
            }
            Instruction::ScalarCompare { op, src0, src1 } => {
                scc = Some(op.test(read_scalar(src0)?, read_scalar(src1)?));
                continue;
            }
            // docs/shaders/vector-compare.md sections 3 and 5.
            Instruction::VectorCompareTyped { op, src0, src1, .. } => {
                let (lo, hi) = if op.writes_exec() {
                    (126, 127)
                } else {
                    (VCC_LO, VCC_HI)
                };
                if exec == 0 {
                    if op.writes_exec() {
                        if wave == WaveSize::Wave32 {
                            scalars[127] = None;
                            lane_scalars[127] = None;
                        }
                        continue;
                    }
                    scalars[VCC_HI] = None;
                    scalars[VCC_LO] = Some(0);
                    lane_scalars[VCC_LO] = None;
                    lane_scalars[VCC_HI] = None;
                    if wave == WaveSize::Wave64 {
                        scalars[VCC_HI] = Some(0);
                    }
                    continue;
                }
                let constant =
                    |operations: &mut Vec<(usize, Op)>, facts: &mut Vec<KnownBits>, bits: u32| {
                        let value = Value(operations.len());
                        operations.push((offset, Op::Constant(bits)));
                        facts.push(KnownBits::constant(bits));
                        value
                    };
                // Capture both high words before publishing either VCC projection.
                // The same read check covers initialization and pending memory hazards.
                let (src0_hi, src1_hi) = if op.is_pair() {
                    let VectorSource::Register(start) = src0 else {
                        return Err(error("wide comparison requires VGPR sources"));
                    };
                    let high0 = start
                        .checked_add(1)
                        .ok_or_else(|| error("comparison source pair exceeds VGPR file"))?;
                    let high1 = if op.src1_is_pair() {
                        let high = src1
                            .checked_add(1)
                            .ok_or_else(|| error("comparison source pair exceeds VGPR file"))?;
                        Some(read(high)?)
                    } else {
                        None
                    };
                    (Some(read(high0)?), high1)
                } else {
                    (None, None)
                };
                let src0 = match src0 {
                    VectorSource::Register(register) => read(register)?,
                    VectorSource::Scalar(register) if matches!(register, 106 | 107 | 126 | 127) => {
                        match (
                            lane_scalars[usize::from(register)],
                            scalars[usize::from(register)],
                        ) {
                            (Some(mask), _) => mask,
                            (None, Some(bits)) => constant(&mut operations, &mut facts, bits),
                            (None, None) => {
                                return Err(error(if register >= 126 {
                                    "scalar source has no known value"
                                } else {
                                    "compare reads uninitialized VCC_LO"
                                }));
                            }
                        }
                    }
                    VectorSource::Scalar(register) => {
                        let bits = read_scalar(ScalarSource::Register(register))?;
                        constant(&mut operations, &mut facts, bits)
                    }
                    VectorSource::Immediate(bits) => constant(&mut operations, &mut facts, bits),
                };
                let src1 = read(src1)?;
                let mask = Value(operations.len());
                operations.push((
                    offset,
                    Op::LaneMask {
                        op,
                        src0,
                        src1,
                        src0_hi,
                        src1_hi,
                        exec,
                        half: 0,
                    },
                ));
                facts.push(KnownBits::UNKNOWN);
                let high = if wave == WaveSize::Wave64 {
                    let high = Value(operations.len());
                    operations.push((
                        offset,
                        Op::LaneMask {
                            op,
                            src0,
                            src1,
                            src0_hi,
                            src1_hi,
                            exec,
                            half: 32,
                        },
                    ));
                    facts.push(KnownBits::UNKNOWN);
                    Some(high)
                } else {
                    None
                };
                if op.writes_exec() && wave == WaveSize::Wave32 {
                    // Public RDNA2 documentation leaves the stored high half unspecified.
                    scalars[127] = None;
                    lane_scalars[127] = None;
                }
                let mut masks = [Some(mask), high];
                for (part, slot) in [lo, hi]
                    .into_iter()
                    .enumerate()
                    .take(if wave == WaveSize::Wave64 { 2 } else { 1 })
                {
                    if let Some(incoming) = scalar_sources[126 + part] {
                        let combined = Value(operations.len());
                        operations.push((
                            offset,
                            Op::Binary(Binary::And, masks[part].unwrap(), incoming),
                        ));
                        facts.push(KnownBits::UNKNOWN);
                        masks[part] = Some(combined);
                    }
                    scalars[slot] = None;
                    lane_scalars[slot] = masks[part];
                }
                if !op.writes_exec() && wave == WaveSize::Wave32 {
                    scalars[VCC_HI] = None;
                    lane_scalars[VCC_HI] = None;
                }
                continue;
            }
            Instruction::BranchVccZero { target } | Instruction::BranchVccNonZero { target }
                if lane_scalars[VCC_LO].is_some()
                    || (wave == WaveSize::Wave64 && lane_scalars[VCC_HI].is_some()) =>
            {
                let mut projection = |slot: usize| -> Result<Value, CompileError> {
                    if let Some(value) = lane_scalars[slot] {
                        Ok(value)
                    } else {
                        Ok(constant(
                            &mut operations,
                            &mut facts,
                            offset,
                            scalars[slot].ok_or_else(|| {
                                error("conditional branch reads uninitialized VCC half")
                            })?,
                        ))
                    }
                };
                let mask = MaskValue {
                    lo: projection(VCC_LO)?,
                    hi: if wave == WaveSize::Wave64 {
                        Some(projection(VCC_HI)?)
                    } else {
                        None
                    },
                };
                let condition =
                    if matches!(instruction.instruction, Instruction::BranchVccZero { .. }) {
                        MaskCondition::Zero
                    } else {
                        MaskCondition::NonZero
                    };
                if pending_load.is_some() || pending_ds.is_some() {
                    return Err(error(if condition == MaskCondition::Zero {
                        "a runtime s_cbranch_vccz requires no outstanding vector load"
                    } else {
                        "a runtime s_cbranch_vccnz requires no outstanding vector load"
                    }));
                }
                region = Some((target, mask, condition, registers));
                (
                    None,
                    Op::RuntimeBranch {
                        condition,
                        mask,
                        target,
                    },
                )
            }
            Instruction::BranchSccZero { target }
            | Instruction::BranchSccOne { target }
            | Instruction::BranchExecNonZero { target }
            | Instruction::BranchExecZero { target }
            | Instruction::BranchVccNonZero { target }
            | Instruction::BranchVccZero { target } => {
                let taken = match instruction.instruction {
                    Instruction::BranchSccZero { .. } => {
                        !scc.ok_or_else(|| error("conditional branch reads uninitialized SCC"))?
                    }
                    Instruction::BranchSccOne { .. } => {
                        scc.ok_or_else(|| error("conditional branch reads uninitialized SCC"))?
                    }
                    Instruction::BranchVccZero { .. } | Instruction::BranchVccNonZero { .. } => {
                        let lo = scalars[VCC_LO].ok_or_else(|| {
                            error("conditional branch reads uninitialized VCC_LO")
                        })?;
                        let hi = if wave == WaveSize::Wave64 {
                            scalars[VCC_HI].ok_or_else(|| {
                                error("conditional branch reads uninitialized VCC_HI")
                            })?
                        } else {
                            0
                        };
                        let zero = (lo | hi) == 0;
                        if matches!(instruction.instruction, Instruction::BranchVccZero { .. }) {
                            zero
                        } else {
                            !zero
                        }
                    }
                    Instruction::BranchExecNonZero { .. } => exec != 0,
                    _ => exec == 0,
                };
                if taken {
                    skip_before = target;
                }
                (None, Op::ScalarBranch { target, taken })
            }
            Instruction::Branch { target } => {
                skip_before = target;
                (
                    None,
                    Op::ScalarBranch {
                        target,
                        taken: true,
                    },
                )
            }
            Instruction::VectorProduct {
                op,
                dst,
                src0,
                src1,
            } => {
                let mut values = [Value(0); 2];
                for (slot, src) in values.iter_mut().zip([src0, src1]) {
                    *slot = match src {
                        VectorSource::Register(register) => read(register)?,
                        VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                            match (
                                lane_scalars[usize::from(register)],
                                scalars[usize::from(register)],
                            ) {
                                (Some(mask), _) => mask,
                                (None, Some(bits)) => {
                                    constant(&mut operations, &mut facts, offset, bits)
                                }
                                (None, None) => {
                                    return Err(error("VOP3 integer reads uninitialized VCC_LO"));
                                }
                            }
                        }
                        VectorSource::Scalar(register) => {
                            let bits = read_scalar(ScalarSource::Register(register))?;
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                        VectorSource::Immediate(bits) => {
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                    };
                }
                (Some(dst), Op::Product(op, values[0], values[1]))
            }
            Instruction::VectorClampedE64 {
                op,
                dst,
                src0,
                src1,
            } => {
                let mut values = [Value(0); 2];
                for (slot, src) in values.iter_mut().zip([src0, src1]) {
                    *slot = match src {
                        VectorSource::Register(register) => read(register)?,
                        VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                            match (
                                lane_scalars[usize::from(register)],
                                scalars[usize::from(register)],
                            ) {
                                (Some(mask), _) => mask,
                                (None, Some(bits)) => {
                                    constant(&mut operations, &mut facts, offset, bits)
                                }
                                (None, None) => {
                                    return Err(error("VOP3 integer reads uninitialized VCC_LO"));
                                }
                            }
                        }
                        VectorSource::Scalar(register) => {
                            let bits = read_scalar(ScalarSource::Register(register))?;
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                        VectorSource::Immediate(bits) => {
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                    };
                }
                (
                    Some(dst),
                    Op::Binary(Binary::Clamped(op), values[0], values[1]),
                )
            }
            Instruction::VectorBinaryE64 {
                op,
                dst,
                src0,
                src1,
            } => {
                let mut values = [Value(0); 2];
                for (slot, src) in values.iter_mut().zip([src0, src1]) {
                    *slot = match src {
                        VectorSource::Register(register) => read(register)?,
                        VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                            match (
                                lane_scalars[usize::from(register)],
                                scalars[usize::from(register)],
                            ) {
                                (Some(mask), _) => mask,
                                (None, Some(bits)) => {
                                    constant(&mut operations, &mut facts, offset, bits)
                                }
                                (None, None) => {
                                    return Err(error("VOP3 integer reads uninitialized VCC_LO"));
                                }
                            }
                        }
                        VectorSource::Scalar(register) => {
                            let bits = read_scalar(ScalarSource::Register(register))?;
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                        VectorSource::Immediate(bits) => {
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                    };
                }
                let (operator, reverse) = alias_binary(op);
                let [left, right] = if reverse {
                    [values[1], values[0]]
                } else {
                    values
                };
                (Some(dst), Op::Binary(operator, left, right))
            }
            Instruction::VectorBitBinary {
                op,
                dst,
                src0,
                src1,
            } => {
                let mut values = [Value(0); 2];
                for (slot, src) in values.iter_mut().zip([src0, src1]) {
                    *slot = match src {
                        VectorSource::Register(register) => read(register)?,
                        VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                            match (
                                lane_scalars[usize::from(register)],
                                scalars[usize::from(register)],
                            ) {
                                (Some(mask), _) => mask,
                                (None, Some(bits)) => {
                                    constant(&mut operations, &mut facts, offset, bits)
                                }
                                (None, None) => {
                                    return Err(error("VOP3 integer reads uninitialized VCC_LO"));
                                }
                            }
                        }
                        VectorSource::Scalar(register) => {
                            let bits = read_scalar(ScalarSource::Register(register))?;
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                        VectorSource::Immediate(bits) => {
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                    };
                }
                (Some(dst), Op::BitBinary(op, values[0], values[1]))
            }
            Instruction::VectorDivision {
                opcode,
                dst,
                sources,
            } => {
                let scale = opcode <= 366;
                let pair = matches!(opcode, 366 | 368);
                if exec == 0 {
                    if scale {
                        scalars[VCC_LO] = Some(0);
                        scalars[VCC_HI] = if wave == WaveSize::Wave64 {
                            Some(0)
                        } else {
                            None
                        };
                        lane_scalars[VCC_LO] = None;
                        lane_scalars[VCC_HI] = None;
                    }
                    continue;
                }
                let mut args = [Value(0); 8];
                for i in 0..3 {
                    args[2 * i] = read(sources[i])?;
                    if pair {
                        args[2 * i + 1] = read(sources[i] + 1)?;
                    }
                }
                let zero = constant(&mut operations, &mut facts, offset, 0);
                if !pair {
                    for i in 0..3 {
                        args[2 * i + 1] = zero;
                    }
                }
                args[6] = zero;
                args[7] = zero;
                if !scale {
                    for part in 0..if wave == WaveSize::Wave64 { 2 } else { 1 } {
                        let slot = VCC_LO + part;
                        args[6 + part] = if let Some(mask) = lane_scalars[slot] {
                            mask
                        } else if let Some(bits) = scalars[slot] {
                            constant(&mut operations, &mut facts, offset, bits)
                        } else {
                            return Err(error("FMAS reads uninitialized VCC"));
                        };
                    }
                }
                let count = if pair { 2 } else { 1 };
                let mut outputs = [None; 2];
                for (part, output) in outputs.iter_mut().enumerate().take(count) {
                    let d = usize::from(dst) + part;
                    if d == 0
                        || pending_load.is_some_and(|(r, _)| r == d)
                        || pending_ds.is_some_and(|(r, _)| r == d)
                    {
                        return Err(error("division replaces index or pending register"));
                    }
                    let value = Value(operations.len());
                    operations.push((offset, Op::DivisionPart(opcode, part, args)));
                    facts.push(KnownBits::UNKNOWN);
                    *output = Some(merge_lanes(
                        &mut operations,
                        &mut facts,
                        offset,
                        exec,
                        value,
                        registers[d],
                        wave,
                    )?);
                }
                if scale {
                    let flag = Value(operations.len());
                    operations.push((offset, Op::DivisionPart(opcode, 2, args)));
                    facts.push(KnownBits::UNKNOWN);
                    let mut masks = [None; 2];
                    for (part, mask) in masks
                        .iter_mut()
                        .enumerate()
                        .take(if wave == WaveSize::Wave64 { 2 } else { 1 })
                    {
                        *mask = Some(Value(operations.len()));
                        operations.push((
                            offset,
                            Op::LaneMask {
                                op: VectorCompareOp {
                                    signed: false,
                                    relation: xenora_decoder::CompareRelation::NotEqual,
                                }
                                .into(),
                                src0: flag,
                                src1: zero,
                                src0_hi: None,
                                src1_hi: None,
                                exec,
                                half: part as u32 * 32,
                            },
                        ));
                        facts.push(KnownBits::UNKNOWN);
                    }
                    scalars[VCC_LO] = None;
                    scalars[VCC_HI] = None;
                    lane_scalars[VCC_LO] = masks[0];
                    lane_scalars[VCC_HI] = masks[1];
                }
                registers[usize::from(dst)..usize::from(dst) + count]
                    .copy_from_slice(&outputs[..count]);
                continue;
            }
            Instruction::VectorFp64 {
                opcode,
                dst,
                sources,
            } => {
                // Capture every input before either destination word changes.
                let mut args = [Value(0); 6];
                for i in 0..if matches!(opcode, 332 | 352) { 3 } else { 2 } {
                    args[2 * i] = read(sources[i])?;
                    args[2 * i + 1] = read(sources[i] + 1)?;
                }
                if !matches!(opcode, 332 | 352) {
                    let zero = constant(&mut operations, &mut facts, offset, 0);
                    args[4] = zero;
                    args[5] = zero;
                }
                let mut outputs = [None; 2];
                for (part, output) in outputs.iter_mut().enumerate() {
                    let d = usize::from(dst) + part;
                    if d == 0
                        || pending_load.is_some_and(|(r, _)| r == d)
                        || pending_ds.is_some_and(|(r, _)| r == d)
                    {
                        return Err(error("FP64 pair replaces index or pending register"));
                    }
                    let value = Value(operations.len());
                    operations.push((offset, Op::Fp64Part(opcode, part == 1, args)));
                    facts.push(KnownBits::UNKNOWN);
                    *output = Some(merge_lanes(
                        &mut operations,
                        &mut facts,
                        offset,
                        exec,
                        value,
                        registers[d],
                        wave,
                    )?);
                }
                registers[usize::from(dst)..usize::from(dst) + 2].copy_from_slice(&outputs);
                continue;
            }
            Instruction::Mad64 {
                signed,
                dst,
                src0,
                src1,
                src2,
            } => {
                if exec == 0 {
                    scalars[VCC_LO] = Some(0);
                    scalars[VCC_HI] = if wave == WaveSize::Wave64 {
                        Some(0)
                    } else {
                        None
                    };
                    lane_scalars[VCC_LO] = None;
                    lane_scalars[VCC_HI] = None;
                    continue;
                }
                let inputs = [read(src0)?, read(src1)?, read(src2)?, read(src2 + 1)?];
                let mut outputs = [None; 2];
                for (part, output) in outputs.iter_mut().enumerate() {
                    let d = usize::from(dst) + part;
                    if d == 0
                        || pending_load.is_some_and(|(r, _)| r == d)
                        || pending_ds.is_some_and(|(r, _)| r == d)
                    {
                        return Err(error("MAD64 replaces index or pending register"));
                    }
                    let value = Value(operations.len());
                    operations.push((offset, Op::Mad64Part(signed, part, inputs)));
                    facts.push(KnownBits::UNKNOWN);
                    *output = Some(merge_lanes(
                        &mut operations,
                        &mut facts,
                        offset,
                        exec,
                        value,
                        registers[d],
                        wave,
                    )?);
                }
                let carry = Value(operations.len());
                operations.push((offset, Op::Mad64Part(signed, 2, inputs)));
                facts.push(KnownBits::UNKNOWN);
                let zero = constant(&mut operations, &mut facts, offset, 0);
                let mut masks = [None; 2];
                for (part, mask) in masks
                    .iter_mut()
                    .enumerate()
                    .take(if wave == WaveSize::Wave64 { 2 } else { 1 })
                {
                    *mask = Some(Value(operations.len()));
                    operations.push((
                        offset,
                        Op::LaneMask {
                            op: VectorCompareOp {
                                signed: false,
                                relation: xenora_decoder::CompareRelation::NotEqual,
                            }
                            .into(),
                            src0: carry,
                            src1: zero,
                            src0_hi: None,
                            src1_hi: None,
                            exec,
                            half: part as u32 * 32,
                        },
                    ));
                    facts.push(KnownBits::UNKNOWN);
                }
                // Publish the pair and flags only after all input/old-destination snapshots.
                registers[usize::from(dst)..usize::from(dst) + 2].copy_from_slice(&outputs);
                scalars[VCC_LO] = None;
                scalars[VCC_HI] = None;
                lane_scalars[VCC_LO] = masks[0];
                lane_scalars[VCC_HI] = masks[1];
                continue;
            }
            Instruction::MultiwordSad {
                opcode,
                dst,
                src0,
                src1,
                src2,
            } => {
                let count = if opcode == 373 { 4 } else { 2 };
                let a = read(src0)?;
                let hi = read(src0 + 1)?;
                let b = read(src1)?;
                let mut accumulators = Vec::new();
                for part in 0..count {
                    accumulators.push(read(src2 + part as u8)?);
                }
                let mut outputs = Vec::new();
                for (part, c) in accumulators.into_iter().enumerate() {
                    let d = usize::from(dst) + part;
                    if d == 0
                        || pending_load.is_some_and(|(r, _)| r == d)
                        || pending_ds.is_some_and(|(r, _)| r == d)
                    {
                        return Err(error("multiword SAD replaces index or pending register"));
                    }
                    let value = Value(operations.len());
                    operations.push((offset, Op::SadPart(opcode, part, [a, hi, b, c])));
                    facts.push(KnownBits::UNKNOWN);
                    outputs.push(Some(merge_lanes(
                        &mut operations,
                        &mut facts,
                        offset,
                        exec,
                        value,
                        registers[d],
                        wave,
                    )?));
                }
                registers[usize::from(dst)..usize::from(dst) + count].copy_from_slice(&outputs);
                continue;
            }
            Instruction::VectorWide {
                opcode,
                dst,
                src0,
                src1,
                ..
            } => {
                let a = read(src0)?;
                let b = if xenora_decoder::wide_input_pair(opcode) {
                    read(src0 + 1)?
                } else if opcode >= 767 {
                    read(src1)?
                } else {
                    constant(&mut operations, &mut facts, offset, 0)
                };
                let c = if matches!(opcode, 360 | 372) {
                    read(src1)?
                } else if opcode >= 767 {
                    read(src1 + 1)?
                } else {
                    constant(&mut operations, &mut facts, offset, 0)
                };
                if opcode == 372
                    && ((facts[c.0].zero | facts[c.0].one) & 31 != 31 || facts[c.0].one & 31 > 2)
                {
                    return Err(error(
                        "TRIG_PREOP requires a proven segment 0..2 after masking",
                    ));
                }
                let count = if xenora_decoder::wide_output_pair(opcode) {
                    2
                } else {
                    1
                };
                let mut outputs = [None; 2];
                for (part, output) in outputs.iter_mut().enumerate().take(count) {
                    let d = usize::from(dst) + part;
                    if d == 0
                        || pending_load.is_some_and(|(r, _)| r == d)
                        || pending_ds.is_some_and(|(r, _)| r == d)
                    {
                        return Err(error("pair replaces index or pending register"));
                    }
                    let value = Value(operations.len());
                    operations.push((
                        offset,
                        Op::Ternary(
                            VectorTernaryOp::WidePart {
                                opcode,
                                high: part == 1,
                            },
                            a,
                            b,
                            c,
                        ),
                    ));
                    facts.push(KnownBits::UNKNOWN);
                    *output = Some(merge_lanes(
                        &mut operations,
                        &mut facts,
                        offset,
                        exec,
                        value,
                        registers[d],
                        wave,
                    )?);
                }
                registers[usize::from(dst)..usize::from(dst) + count]
                    .copy_from_slice(&outputs[..count]);
                continue;
            }
            Instruction::VectorTernary {
                op,
                dst,
                src0,
                src1,
                src2,
            } => {
                let mut values = [Value(0); 3];
                for (slot, src) in values.iter_mut().zip([src0, src1, src2]) {
                    *slot = match src {
                        VectorSource::Register(register) => read(register)?,
                        VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                            match (
                                lane_scalars[usize::from(register)],
                                scalars[usize::from(register)],
                            ) {
                                (Some(mask), _) => mask,
                                (None, Some(bits)) => {
                                    constant(&mut operations, &mut facts, offset, bits)
                                }
                                (None, None) => {
                                    return Err(error("VOP3 integer reads uninitialized VCC_LO"));
                                }
                            }
                        }
                        VectorSource::Scalar(register) => {
                            let bits = read_scalar(ScalarSource::Register(register))?;
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                        VectorSource::Immediate(bits) => {
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                    };
                }
                if op.retains_high_half() || op.retains_low_half() {
                    // Snapshot the fourth logical input before committing aliased sources.
                    let old = read(dst)?;
                    let low = Value(operations.len());
                    operations.push((offset, Op::Ternary(op, values[0], values[1], values[2])));
                    facts.push(KnownBits::UNKNOWN);
                    let mask = constant(
                        &mut operations,
                        &mut facts,
                        offset,
                        if op.retains_low_half() {
                            0xffff0000
                        } else {
                            65535
                        },
                    );
                    (
                        Some(dst),
                        Op::Ternary(VectorTernaryOp::BfiB32, mask, low, old),
                    )
                } else {
                    (Some(dst), Op::Ternary(op, values[0], values[1], values[2]))
                }
            }
            Instruction::VectorMadSad {
                op,
                clamp,
                dst,
                src0,
                src1,
                src2,
            } => {
                let mut values = [Value(0); 3];
                for (slot, src) in values.iter_mut().zip([src0, src1, src2]) {
                    *slot = match src {
                        VectorSource::Register(register) => read(register)?,
                        VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                            match (
                                lane_scalars[usize::from(register)],
                                scalars[usize::from(register)],
                            ) {
                                (Some(mask), _) => mask,
                                (None, Some(bits)) => {
                                    constant(&mut operations, &mut facts, offset, bits)
                                }
                                (None, None) => {
                                    return Err(error("VOP3 integer reads uninitialized VCC_LO"));
                                }
                            }
                        }
                        VectorSource::Scalar(register) => {
                            let bits = read_scalar(ScalarSource::Register(register))?;
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                        VectorSource::Immediate(bits) => {
                            constant(&mut operations, &mut facts, offset, bits)
                        }
                    };
                }
                (
                    Some(dst),
                    Op::MadSad(op, clamp, values[0], values[1], values[2]),
                )
            }
            Instruction::VectorUnary { op, dst, src }
            | Instruction::VectorUnaryE64 { op, dst, src } => {
                let source = match src {
                    VectorSource::Register(register) => read(register)?,
                    VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                        match (
                            lane_scalars[usize::from(register)],
                            scalars[usize::from(register)],
                        ) {
                            (Some(mask), _) => mask,
                            (None, Some(bits)) => {
                                constant(&mut operations, &mut facts, offset, bits)
                            }
                            (None, None) => {
                                return Err(error("vector unary reads uninitialized VCC_LO"));
                            }
                        }
                    }
                    VectorSource::Scalar(register) => {
                        let bits = read_scalar(ScalarSource::Register(register))?;
                        constant(&mut operations, &mut facts, offset, bits)
                    }
                    VectorSource::Immediate(bits) => {
                        constant(&mut operations, &mut facts, offset, bits)
                    }
                };
                (Some(dst), Op::Unary(op, source))
            }
            Instruction::VectorAlu {
                op,
                dst,
                src0,
                src1,
            } => {
                let src0 = match src0 {
                    VectorSource::Register(register) => read(register)?,
                    VectorSource::Scalar(register) if matches!(register, 106 | 107) => {
                        match (
                            lane_scalars[usize::from(register)],
                            scalars[usize::from(register)],
                        ) {
                            (Some(mask), _) => mask,
                            (None, Some(bits)) => {
                                constant(&mut operations, &mut facts, offset, bits)
                            }
                            (None, None) => {
                                return Err(error("vector ALU reads uninitialized VCC_LO"));
                            }
                        }
                    }
                    VectorSource::Scalar(register) => {
                        let bits = read_scalar(ScalarSource::Register(register))?;
                        constant(&mut operations, &mut facts, offset, bits)
                    }
                    VectorSource::Immediate(bits) => {
                        constant(&mut operations, &mut facts, offset, bits)
                    }
                };
                let src1 = read(src1)?;
                let (left, right) = if op.swaps_sources() {
                    (src1, src0)
                } else {
                    (src0, src1)
                };
                (
                    Some(dst),
                    Op::Binary(Binary::Vector(op.lowering()), left, right),
                )
            }
            Instruction::VectorAddF32 { dst, src0, src1 } => (
                Some(dst),
                Op::Binary(Binary::FloatAdd, read(src0)?, read(src1)?),
            ),
            Instruction::VectorMulF32 { dst, src0, src1 } => (
                Some(dst),
                Op::Binary(Binary::FloatMul, read(src0)?, read(src1)?),
            ),
            Instruction::Export { .. }
            | Instruction::Interpolate { .. }
            | Instruction::ImageSampleLz { .. }
            | Instruction::ImageSampleLzArray { .. }
            | Instruction::ImageStore2D { .. } => {
                return Err(error(
                    "graphics instruction is unsupported in a compute fixture",
                ));
            }
            Instruction::EndProgram => {
                if !stored || store_pending || pending_load.is_some() || pending_ds.is_some() {
                    return Err(error(
                        "termination requires one completed store and no pending loads",
                    ));
                }
                return Ok(operations);
            }
            #[allow(unreachable_patterns)]
            _ => {
                return Err(error(
                    "instruction requires an unsupported compute execution contract",
                ));
            }
        };
        let value_bits = match operation {
            Op::Constant(bits) => KnownBits::constant(bits),
            Op::Binary(Binary::And, left, right) => facts[left.0].and(facts[right.0]),
            Op::Binary(Binary::Or, left, right) => facts[left.0].or(facts[right.0]),
            Op::Binary(Binary::Xor, left, right) => facts[left.0].xor(facts[right.0]),
            Op::Binary(operator @ (Binary::FloatAdd | Binary::FloatMul), left, right) => {
                exact_float_result(operator, facts[left.0], facts[right.0])
                    .ok_or_else(|| error("FP32 operation is not proven exact for positive normal operands and results"))?
            }
            _ => KnownBits::UNKNOWN,
        };
        // Arms may push operand constants first, so the result is the next slot
        // now rather than `next`.
        let produced = Value(operations.len());
        facts.push(value_bits);
        operations.push((offset, operation));
        if let Some(dest) = dest {
            let slot = usize::from(dest);
            if dest == 0
                || (pending_load.is_some_and(|(register, _)| register == slot)
                    || pending_ds.is_some_and(|(register, _)| register == slot))
            {
                return Err(error(
                    "instruction writes the index register or replaces a pending load",
                ));
            }
            registers[slot] = Some(merge_exec(
                &mut operations,
                &mut facts,
                offset,
                exec,
                produced,
                registers[slot],
                wave,
                exec_value,
            )?);
        }
    }
    Err(CompileError::Verify {
        offset: code_len,
        reason: "missing program termination",
    })
}

/// A wave-uniform constant operand at `offset`.
fn constant(
    operations: &mut Vec<(usize, Op)>,
    facts: &mut Vec<KnownBits>,
    offset: usize,
    bits: u32,
) -> Value {
    let value = Value(operations.len());
    operations.push((offset, Op::Constant(bits)));
    facts.push(KnownBits::constant(bits));
    value
}

// Runtime masks are captured before instruction writes and are replay dependencies.
#[allow(clippy::too_many_arguments)]
fn merge_exec(
    operations: &mut Vec<(usize, Op)>,
    facts: &mut Vec<KnownBits>,
    offset: usize,
    mask: u64,
    active: Value,
    inactive: Option<Value>,
    wave: WaveSize,
    runtime: Option<MaskValue>,
) -> Result<Value, CompileError> {
    let Some(mask) = runtime else {
        return merge_lanes(operations, facts, offset, mask, active, inactive, wave);
    };
    let inactive = inactive.ok_or(CompileError::Verify {
        offset,
        reason: "runtime EXEC requires an initialized vector destination",
    })?;
    let value = Value(operations.len());
    operations.push((
        offset,
        Op::MergeExec {
            mask,
            active,
            inactive,
        },
    ));
    facts.push(KnownBits::UNKNOWN);
    Ok(value)
}

// Keeping a value for inactive lanes requires a previously initialized destination.
fn merge_lanes(
    operations: &mut Vec<(usize, Op)>,
    facts: &mut Vec<KnownBits>,
    offset: usize,
    mask: u64,
    active: Value,
    inactive: Option<Value>,
    wave: WaveSize,
) -> Result<Value, CompileError> {
    if mask == wave.full_mask() {
        return Ok(active);
    }
    let inactive = inactive.ok_or(CompileError::Verify {
        offset,
        reason: "partial EXEC requires an initialized vector destination",
    })?;
    let next = Value(operations.len());
    operations.push((
        offset,
        Op::MergeLanes {
            mask,
            active,
            inactive,
        },
    ));
    facts.push(KnownBits {
        zero: facts[active.0].zero & facts[inactive.0].zero,
        one: facts[active.0].one & facts[inactive.0].one,
        values: None,
    });
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::{Binary, KnownBits, exact_float_result};

    #[test]
    fn propagates_known_bits_through_integer_operators() {
        let left = KnownBits::constant(0b1100);
        let right = KnownBits::constant(0b1010);
        let and = left.and(right);
        assert_eq!((and.zero, and.one), (!0b1000, 0b1000));
        let xor = left.xor(right);
        assert_eq!((xor.zero, xor.one), (!0b0110, 0b0110));
    }

    #[test]
    fn rejects_unbounded_or_invalid_float_operands() {
        let one = KnownBits::constant(1.0f32.to_bits());
        let varying = KnownBits::UNKNOWN
            .and(KnownBits::constant(0x0040_0000))
            .xor(one);
        assert_eq!(varying.positive_normal_candidates(), Some([1.0, 1.5]));
        assert_eq!(one.and(one).positive_normal_candidates(), Some([1.0; 2]));
        assert!(KnownBits::UNKNOWN.positive_normal_candidates().is_none());
        for invalid in [0x8000_0000, 0xbf80_0000, 1, 0x7f80_0000] {
            assert!(
                KnownBits::constant(invalid)
                    .positive_normal_candidates()
                    .is_none()
            );
        }
    }

    #[test]
    fn keeps_only_bits_shared_by_every_exact_result() {
        let operand = KnownBits::UNKNOWN
            .and(KnownBits::constant(0x0040_0000))
            .xor(KnownBits::constant(1.0f32.to_bits()));
        let sum = exact_float_result(Binary::FloatAdd, operand, operand).unwrap();
        // The sums 2, 2.5 and 3 differ only in the two highest fraction bits.
        assert_eq!(sum.zero, 0xbf9f_ffff);
        assert_eq!(sum.one, 0x4000_0000);
        assert!(sum.values.is_none());
    }
}

#[cfg(test)]
#[path = "gather_replay_tests.rs"]
mod gather_replay_tests;
