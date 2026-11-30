// SPDX-License-Identifier: GPL-3.0-or-later
//! Original exact, box-only BVH execution over an immutable byte arena.
//! AMD RDNA2 70648 §8.2.10 Tables48–49 define operands and descriptor fields.
//! Node field offsets (facts only): AMD GPURT gfx10 Float32BoxNode declarations:
//! https://github.com/GPUOpen-Drivers/gpurt/blob/7b226d48b46b7e92fec3b9ecc5712e5bf2bf3dd9/src/shadersClean/common/gfx10/BoxNode1_0.hlsli
//! No traversal, high-address mapping, hardware bounds or triangle compatibility claim.
use crate::{CompileError, LaunchError};
use std::fmt::Write;
use xenora_decoder::{Architecture, Instruction, MemoryControlOp, VectorSource};
const DESCRIPTOR: [u32; 4] = [0, 0x80000000, 0xffffffff, 0x800003ff];
#[derive(Clone, Copy, Debug)]
pub struct BvhConfig {
    pub lane_count: usize,
    pub arena_bytes: usize,
    pub readback: [u8; 4],
}
#[derive(Clone, Copy, Debug)]
pub struct BvhLane {
    pub words: [u32; 12],
}
#[derive(Debug)]
pub struct CompiledBvh {
    msl: String,
    config: BvhConfig,
    wide: bool,
    before: Vec<Instruction>,
}
fn require(ok: bool, reason: &'static str) -> Result<(), LaunchError> {
    if ok { Ok(()) } else { Err(LaunchError(reason)) }
}
fn integer(bits: u32, low: i32, high: i32) -> Result<i32, LaunchError> {
    let x = f32::from_bits(bits);
    require(
        x.is_finite() && x >= low as f32 && x <= high as f32 && x.trunc() == x,
        "BVH numeric input outside exact integer domain",
    )?;
    Ok(x as i32)
}
fn word(arena: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(arena[at..at + 4].try_into().expect("validated node span"))
}
impl CompiledBvh {
    pub fn msl(&self) -> &str {
        &self.msl
    }
    pub const fn lane_count(&self) -> usize {
        self.config.lane_count
    }
    pub const fn arena_bytes(&self) -> usize {
        self.config.arena_bytes
    }
    pub const fn readback(&self) -> [u8; 4] {
        self.config.readback
    }
    pub const fn wide(&self) -> bool {
        self.wide
    }
    pub fn validate_input(
        &self,
        descriptor: &[u32; 4],
        arena: &[u8],
        lanes: &[BvhLane],
    ) -> Result<(), LaunchError> {
        require(
            *descriptor == DESCRIPTOR,
            "BVH descriptor differs from canonical zero-base binding",
        )?;
        require(
            arena.len() == self.config.arena_bytes && lanes.len() == self.config.lane_count,
            "BVH binding size differs from compiled geometry",
        )?;
        for lane in lanes {
            require(
                self.wide || lane.words[11] == 0,
                "BVH32 unused input word must be zero",
            )?;
            let mut regs = [0u32; 256];
            regs[2..14].copy_from_slice(&lane.words);
            // Replay only raw pre-query MOVs, never compute query answers for upload.
            for i in &self.before {
                if let Instruction::MoveB32 { dst, src } = *i {
                    regs[usize::from(dst)] = match src {
                        VectorSource::Register(r) => regs[usize::from(r)],
                        VectorSource::Immediate(v) => v,
                        _ => unreachable!("verified source"),
                    };
                }
            }
            let q = &regs[2..14];
            let b = usize::from(self.wide);
            require(
                !self.wide || q[1] == 0,
                "BVH64 high pointer word unsupported",
            )?;
            require(
                q[0] & 7 == 5,
                "BVH root must be a full-precision box pointer",
            )?;
            let node = (q[0] as usize >> 3)
                .checked_mul(64)
                .ok_or(LaunchError("BVH pointer overflow"))?;
            require(
                node.checked_add(128).is_some_and(|end| end <= arena.len()),
                "BVH full node span outside arena",
            )?;
            require(
                arena[node + 112..node + 128].iter().all(|v| *v == 0),
                "BVH node reserved tail must be zero",
            )?;
            let extent = integer(q[b + 1], 1, 128)?;
            let mut origin = [0; 3];
            let mut inverse = [0; 3];
            for axis in 0..3 {
                origin[axis] = integer(q[b + 2 + axis], -64, 64)?;
                let d = integer(q[b + 5 + axis], -1, 1)?;
                inverse[axis] = integer(q[b + 8 + axis], -1, 1)?;
                require(
                    d != 0 && inverse[axis] == d,
                    "BVH direction and inverse must agree at +/-1",
                )?;
            }
            let mut hit_nears = Vec::with_capacity(4);
            for child in 0..4 {
                require(
                    word(arena, node + child * 4) != u32::MAX,
                    "BVH invalid child inputs excluded",
                )?;
                let mut near = 0;
                let mut far = extent;
                for axis in 0..3 {
                    let low = integer(word(arena, node + 16 + child * 24 + axis * 4), -64, 64)?;
                    let high = integer(word(arena, node + 28 + child * 24 + axis * 4), -64, 64)?;
                    require(low < high, "BVH boxes require strict per-axis bounds")?;
                    let a = (low - origin[axis]) * inverse[axis];
                    let z = (high - origin[axis]) * inverse[axis];
                    near = near.max(a.min(z));
                    far = far.min(a.max(z));
                }
                require(near != far, "BVH tangency or extent boundary excluded")?;
                if near < far {
                    require(
                        !hit_nears.contains(&near),
                        "BVH clamped hit-distance ties excluded",
                    )?;
                    hit_nears.push(near);
                }
            }
        }
        Ok(())
    }
    pub fn pack_input(
        &self,
        descriptor: &[u32; 4],
        arena: &[u8],
        lanes: &[BvhLane],
    ) -> Result<Vec<u32>, LaunchError> {
        self.validate_input(descriptor, arena, lanes)?;
        let mut words = Vec::with_capacity(4 + arena.len() / 4 + 16 * lanes.len());
        words.extend_from_slice(descriptor);
        words.extend(
            arena
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes(*c)),
        );
        for lane in lanes {
            words.extend_from_slice(&lane.words);
            words.extend([0; 4]);
        }
        Ok(words)
    }
    /// Check only shape and preserved raw inputs; do not derive expected intersections.
    pub fn read_output(
        &self,
        descriptor: &[u32; 4],
        arena: &[u8],
        lanes: &[BvhLane],
        words: &[u32],
    ) -> Result<Vec<[u32; 4]>, LaunchError> {
        require(
            arena.len() == self.config.arena_bytes && lanes.len() == self.config.lane_count,
            "BVH readback bindings differ from geometry",
        )?;
        let prefix = 4 + arena.len() / 4;
        require(
            words.len() == prefix + lanes.len() * 16,
            "BVH readback length mismatch",
        )?;
        require(words[..4] == *descriptor, "BVH descriptor prefix changed")?;
        for (i, c) in arena.as_chunks::<4>().0.iter().enumerate() {
            require(
                words[4 + i] == u32::from_le_bytes(*c),
                "BVH arena prefix changed",
            )?;
        }
        let mut out = Vec::with_capacity(lanes.len());
        for (i, lane) in lanes.iter().enumerate() {
            let base = prefix + i * 16;
            require(
                words[base..base + 12] == lane.words,
                "BVH original ray words changed",
            )?;
            out.push(words[base + 12..base + 16].try_into().unwrap());
        }
        Ok(out)
    }
}
/// Compile one real BVH instruction plus raw moves and explicit completion waits.
pub fn compile_bvh(
    architecture: Architecture,
    bytes: &[u8],
    config: BvhConfig,
) -> Result<CompiledBvh, CompileError> {
    let fail = |offset, reason| CompileError::Verify { offset, reason };
    if !(32..=128).contains(&config.lane_count)
        || !config.lane_count.is_multiple_of(32)
        || !(128..=4096).contains(&config.arena_bytes)
        || !config.arena_bytes.is_multiple_of(64)
    {
        return Err(fail(0, "BVH geometry outside bounded full-wave arena ABI"));
    }
    if bytes.len() > 2048 {
        return Err(fail(0, "BVH program exceeds 2048 bytes"));
    }
    let decoded = xenora_decoder::decode(architecture, bytes).map_err(CompileError::Decode)?;
    if decoded.len() > 256 {
        return Err(fail(0, "BVH program exceeds 256 instructions"));
    }
    let mut initialized = [false; 256];
    initialized[2..14].fill(true);
    let mut used = initialized;
    let mut pending = [false; 256];
    let mut queried = false;
    let mut wide = false;
    let mut ended = false;
    let mut before = vec![];
    let mut body = String::new();
    for line in decoded {
        let err = |reason| fail(line.offset, reason);
        if ended {
            return Err(err("instruction after BVH END"));
        }
        let read = |r: u8| {
            if r >= 2 && initialized[usize::from(r)] && !pending[usize::from(r)] {
                Ok(())
            } else {
                Err(err("BVH source reserved, uninitialized or VM-pending"))
            }
        };
        match line.instruction {
            Instruction::MoveB32 { dst, src } => {
                let raw =
                    u32::from_le_bytes(bytes[line.offset..line.offset + 4].try_into().unwrap());
                if dst < 2 || pending[usize::from(dst)] || raw & 0xfe01fe00 != 0x7e000200 {
                    return Err(err(
                        "BVH MOV destination reserved/pending or nonplain encoding",
                    ));
                }
                let value = match src {
                    VectorSource::Immediate(v) => format!("{v}u"),
                    VectorSource::Register(r) => {
                        read(r)?;
                        used[usize::from(r)] = true;
                        format!("v{r}")
                    }
                    _ => return Err(err("BVH scalar MOV unsupported")),
                };
                writeln!(body, "v{dst}={value};").unwrap();
                initialized[usize::from(dst)] = true;
                used[usize::from(dst)] = true;
                if !queried {
                    before.push(line.instruction);
                }
            }
            Instruction::ImageBvh {
                wide: w,
                address,
                data,
                resource,
            } => {
                if queried || address != 2 || resource != 0 || data < 2 {
                    return Err(err("BVH requires one query at v2 with s[0:3] and dst>=2"));
                }
                wide = w;
                let count = if wide { 12 } else { 11 };
                for r in 2..2 + count {
                    read(r)?;
                }
                body.push_str("{ uint q[12]={");
                for r in 2..14 {
                    write!(body, "v{r}{}", if r == 13 { "" } else { "," }).unwrap();
                }
                body.push_str("};\n");
                let b = usize::from(wide);
                writeln!(body,"uint node=4u+(q[0]>>3)*16u; float distance[4]; uint result[4];\nfor(uint c=0;c<4;c++) {{ float near=0.0f; float far=as_type<float>(q[{}]);\nfor(uint a=0;a<3;a++) {{ float origin=as_type<float>(q[{}+a]); float inverse=as_type<float>(q[{}+a]);\nfloat t0=(as_type<float>(input[node+4+c*6+a])-origin)*inverse;\nfloat t1=(as_type<float>(input[node+7+c*6+a])-origin)*inverse;\nnear=max(near,min(t0,t1)); far=min(far,max(t0,t1)); }}\nbool hit=near<far; distance[c]=hit?near:as_type<float>(0x7f800000u); result[c]=hit?input[node+c]:0xffffffffu; }}",b+1,b+2,b+8).unwrap();
                body.push_str("for(uint pass=0;pass<3;pass++) for(uint j=0;j<3-pass;j++) if(distance[j]>distance[j+1]) { float d=distance[j];distance[j]=distance[j+1];distance[j+1]=d;uint p=result[j];result[j]=result[j+1];result[j+1]=p;}\n");
                for j in 0..4 {
                    let r = usize::from(data) + j;
                    writeln!(body, "v{r}=result[{j}];").unwrap();
                    initialized[r] = true;
                    pending[r] = true;
                    used[r] = true;
                }
                body.push_str("}\n");
                queried = true;
            }
            Instruction::WaitLoad | Instruction::WaitVmcnt => pending.fill(false),
            Instruction::WaitStore
            | Instruction::WaitLgkm
            | Instruction::MemoryControl {
                op: MemoryControlOp::WaitLgkm | MemoryControlOp::WaitExp,
                ..
            } => {}
            Instruction::EndProgram => {
                if pending.iter().any(|p| *p) {
                    return Err(err("BVH END requires VM-zero"));
                }
                ended = true;
            }
            _ => return Err(err("instruction outside dedicated BVH subset")),
        }
    }
    if !ended || !queried {
        return Err(fail(0, "BVH requires exactly one query and final END"));
    }
    for r in config.readback {
        if !initialized[usize::from(r)] {
            return Err(fail(0, "uninitialized BVH readback"));
        }
    }
    let prefix = 4 + config.arena_bytes / 4;
    let mut msl = format!(
        "#include <metal_stdlib>\nusing namespace metal;\nkernel void xenora_bvh(device const uint* input [[buffer(0)]],device uint* output [[buffer(1)]],uint gid [[thread_position_in_grid]]) {{\nif(gid<{prefix}u) output[gid]=input[gid];\nif(gid>={}u) return;\nuint base={prefix}u+16u*gid;for(uint i=0;i<12;i++) output[base+i]=input[base+i];\n",
        config.lane_count
    );
    for r in 2..14 {
        writeln!(msl, "uint v{r}=input[base+{}u];", r - 2).unwrap();
    }
    for (r, yes) in used.iter().enumerate().skip(14) {
        if *yes {
            writeln!(msl, "uint v{r};").unwrap();
        }
    }
    msl.push_str(&body);
    for (j, r) in config.readback.iter().enumerate() {
        writeln!(msl, "output[base+{}u]=v{r};", 12 + j).unwrap();
    }
    msl.push_str("}\n");
    Ok(CompiledBvh {
        msl,
        config,
        wide,
        before,
    })
}
