# Final shader-memory forms

At the start of this work, S3.5 contains 464/509 decoded encoding forms.
The remaining 45 are listed below. This is an encoding inventory, not a
measure of full instruction semantics, independent acceptance or Xbox compatibility.
An instruction is not complete merely because its operands can be decoded.

S3.5 currently has **487/509 bounded encoding forms**, with **22 remaining**.
This inventory began with 45 unsupported forms at 464/509. Twenty-three now have
bounded implementations; the exact table retains all 45 for traceability.
The latest continuation adds [fragment LOD and realtime clock execution](lod-clock.md)
with native readback and independent raw-byte references. The
[deeper research review](../research/s3-final24-deep-review.md) records the source
evidence and mechanisms that preceded these implementations.
Implementation and local native tests do not establish full semantics,
independent formal acceptance or Xbox compatibility.

| Remaining group | Forms | Required work and evidence |
| --- | ---: | --- |
| Horizontal image transfers | 16 | Establish BY2/BY4 and PCK2/PCK4 address selection, component packing, result spans and store ordering. |
| Horizontal gathers | 3 | Establish GATHER4H footprint origin/order and packed GATHER4H/GATHER8H result layout. |
| Multisample image load | 1 | Establish fragment-ID selection and sample/result order for MSAA_LOAD. |
| Conditional paired exchange | 1 | Resolve RDNA2 enabled-write payload, address/result semantics and independent word predicates. |
| Shader core-cycle clock | 1 | Establish S_MEMTIME cycle-count behavior; the realtime continuation does not provide it. |
| **Total** | **22** | These forms remain rejected; research findings are not counted as execution support. |

The [five-form horizontal experiment package](../testing/horizontal-image-experiments.md)
now prepares exact instruction payloads and discriminating readback analysis for
LOAD_BY2, LOAD_BY4, both mip-load variants and STORE_BY2. It is offline tooling;
no AMD execution has occurred and none of these five is counted as implemented.

See the [memory contracts](../shader-memory.md),
[local validation checkpoints](../testing/local-graphics-checkpoint.md#stage-35-gws-virtual-wave-scheduler)
and [generated coverage map](shader-checklist.md) for implemented scope and evidence.

## Exact inventory at entry

| Encoding | Opcode | Instruction | Current status |
| --- | ---: | --- | --- |
| DS | 24 | `DS_GWS_SEMA_RELEASE_ALL` | Bounded GPU scheduler; acceptance pending |
| DS | 25 | `DS_GWS_INIT` | Bounded GPU scheduler; acceptance pending |
| DS | 26 | `DS_GWS_SEMA_V` | Bounded GPU scheduler; acceptance pending |
| DS | 27 | `DS_GWS_SEMA_BR` | Bounded GPU scheduler; acceptance pending |
| DS | 28 | `DS_GWS_SEMA_P` | Bounded GPU scheduler; acceptance pending |
| DS | 29 | `DS_GWS_BARRIER` | Bounded GPU scheduler; acceptance pending |
| DS | 61 | `DS_CONSUME` | Bounded implementation; acceptance pending |
| DS | 62 | `DS_APPEND` | Bounded implementation; acceptance pending |
| DS | 63 | `DS_ORDERED_COUNT` | Bounded single-active-lane ordered domain; acceptance pending |
| DS | 126 | `DS_CONDXCHG32_RTN_B64` | Unsupported |
| GLOBAL | 22 | `GLOBAL_LOAD_DWORD_ADDTID` | Bounded wave-frame implementation; acceptance pending |
| GLOBAL | 23 | `GLOBAL_STORE_DWORD_ADDTID` | Bounded wave-frame implementation; acceptance pending |
| MIMG | 66 | `IMAGE_LOAD_BY2` | Unsupported |
| MIMG | 67 | `IMAGE_LOAD_BY4` | Unsupported |
| MIMG | 74 | `IMAGE_LOAD_MIP_BY2` | Unsupported |
| MIMG | 75 | `IMAGE_LOAD_MIP_BY4` | Unsupported |
| MIMG | 82 | `IMAGE_STORE_BY2` | Unsupported |
| MIMG | 83 | `IMAGE_STORE_BY4` | Unsupported |
| MIMG | 90 | `IMAGE_STORE_MIP_BY2` | Unsupported |
| MIMG | 91 | `IMAGE_STORE_MIP_BY4` | Unsupported |
| MIMG | 96 | `IMAGE_GET_LOD` | Bounded affine fragment policy; acceptance pending |
| MIMG | 97 | `IMAGE_GATHER4H` | Unsupported |
| MIMG | 98 | `IMAGE_GATHER4H_PCK` | Unsupported |
| MIMG | 99 | `IMAGE_GATHER8H_PCK` | Unsupported |
| MIMG | 112 | `IMAGE_LOAD_PCK2` | Unsupported |
| MIMG | 113 | `IMAGE_LOAD_PCK4` | Unsupported |
| MIMG | 115 | `IMAGE_LOAD_MIP_PCK2` | Unsupported |
| MIMG | 116 | `IMAGE_LOAD_MIP_PCK4` | Unsupported |
| MIMG | 118 | `IMAGE_STORE_PCK2` | Unsupported |
| MIMG | 119 | `IMAGE_STORE_PCK4` | Unsupported |
| MIMG | 121 | `IMAGE_STORE_MIP_PCK2` | Unsupported |
| MIMG | 122 | `IMAGE_STORE_MIP_PCK4` | Unsupported |
| MIMG | 128 | `IMAGE_MSAA_LOAD` | Unsupported |
| MIMG | 230 | `IMAGE_BVH_INTERSECT_RAY` | Bounded FP32 box-only arena; acceptance pending |
| MIMG | 231 | `IMAGE_BVH64_INTERSECT_RAY` | Bounded FP32 box-only arena; acceptance pending |
| SMEM | 36 | `S_MEMTIME` | Unsupported |
| SMEM | 37 | `S_MEMREALTIME` | Bounded GPU timestamp continuation; acceptance pending |
| SOPP | 10 | `S_BARRIER` | Bounded implementation; acceptance pending |
| VINTRP | 2 | `V_INTERP_MOV_F32` | Bounded explicit-parameter implementation; acceptance pending |
| VOP3 | 512 | `V_INTERP_P1_F32` | Bounded implementation; acceptance pending |
| VOP3 | 513 | `V_INTERP_P2_F32` | Bounded implementation; acceptance pending |
| VOP3 | 514 | `V_INTERP_MOV_F32` | Bounded explicit-parameter implementation; acceptance pending |
| VOP3 | 834 | `V_INTERP_P1LL_F16` | Bounded explicit-parameter implementation; acceptance pending |
| VOP3 | 835 | `V_INTERP_P1LV_F16` | Bounded explicit-parameter implementation; acceptance pending |
| VOP3 | 858 | `V_INTERP_P2_F16` | Bounded explicit-parameter implementation; acceptance pending |

## Evidence and implementation rules

Primary references are AMD's [RDNA2 ISA guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf)
and [machine-readable ISA](https://gpuopen.com/machine-readable-isa/).
The pinned inventory establishes identity and encoding, but generic operand
widths do not establish actual image result counts. LLVM assembly checks
establish encoding agreement, not execution semantics.

The existing private memory frames do not provide shared workgroup storage.
A barrier inserted around their early-return guards does not establish guest
wave convergence. Shared-counter work needs a separate dispatch contract.
Similarly, fixed host timestamps or instruction-count counters must not be
reported as native shader-clock implementations.

For each implementation, record the admitted operands and resource contract,
independently derived expected results, negative tests and native Metal results.
Keep unresolved forms rejected and retain independent acceptance separately.
See the [current memory contracts](../shader-memory.md) and
[generated form checklist](shader-checklist.md) for current implementation status.

## Research findings for the final batch

The initial image review did not establish a complete executable contract for
the 23 then-remaining MIMG forms. Subsequent primary AMD research established
the [bounded BVH box contract](bvh.md), implementing two of those forms. This describes the sources inspected, not a claim
that public evidence cannot exist elsewhere.

- BY2/BY4 and PCK2/PCK4 descriptions establish horizontal element counts and
  some format restrictions, but do not settle anchoring, packing and register
  order. Restricting to R32 does not prove those mappings.
- Horizontal gathers need their own footprint and result-order evidence;
  the existing 2×2 gather contract does not establish it.
- GET_LOD returns clamped and raw LOD separately. Constant coordinates do not
  establish that both are zero. The current compute ABI lacks an implicit
  derivative contract.
- LLVM gfx1030 MSAA tests establish address operands and DMASK-dependent
  result counts, but not the sample-selection equation. Later-generation
  fixed-four result behavior must not be assumed for RDNA2.
- The initial BVH review lacked node layouts and pointer interpretation.
  Pinned AMD GPURT and PAL evidence now resolves these for the bounded FP32
  box contract. Triangles, FP16 nodes, wider pointers, ties and arbitrary
  floating-point behavior remain outside that implementation.

Sources include AMD RDNA2 §§8.2.3–8.2.4, 8.2.10 and 12.16, and LLVM's
[pinned image definitions](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Target/AMDGPU/MIMGInstructions.td)
and [MSAA tests](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/test/CodeGen/AMDGPU/llvm.amdgcn.image.msaa.load.x.ll).
The official RDNA2 XML hash matches the repository pin:
`d671ecbc36543674ab59e9b2feffd56718fd2137e7ad913c314f2e2508b9f4f7`.

Apple's [MSL specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf)
and documented command/device timestamp APIs did not establish a
shader-callable instruction-time clock in this review. Encoder counter sampling
cannot be substituted for a clock read inside a running shader. AMD's guide
also lists MEMTIME while its change list says SHADER_CYCLES replaced it.
LLVM's [gfx1030 restoration](https://lists.llvm.org/pipermail/llvm-commits/Week-of-Mon-20210301/890036.html)
resolves the availability question: SHADER_CYCLES did not remove S_MEMTIME.
Its [pinned code-generation test](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/test/CodeGen/AMDGPU/llvm.amdgcn.s.memtime.ll)
includes gfx1030. The bounded realtime continuation now uses the documented Apple system-time
domain. MEMTIME cycle mapping and a direct in-shader Metal clock remain
unresolved; instruction availability is no longer a blocker.

AMD's [RDNA4 guide](https://gpuopen.com/download/rdna4-instruction-set-architecture.pdf)
§16.15 specifies conditional paired exchange in more detail: independent high-bit
write enables, cleared enable bits in stored values, aligned/masked addressing
and both old words returned. That is evidence for RDNA4. Applying it to RDNA2
would remain an unverified cross-generation inference.

## Evidence behind the implementation routes

The following findings explain the implemented subsets and their remaining
limits. Current status is recorded above; research by itself does not change it.

### Global ADDTID addressing

RDNA2 §12.18.3 (printed page 230) explicitly specifies both GLOBAL ADDTID
forms as a 64-bit scalar base plus a signed 12-bit instruction byte offset
plus four times the thread ID. No VGPR supplies an address. Table 51
(§9.1, pages 83–84) specifies the offset sign and limits implicit M0 use to
LDS=1. The proposed LDS=0 path therefore needs a scalar base uniform within
each guest wave; the existing per-lane private allocations cannot stand in
for that base. Tests must cover signed offsets, lane boundaries, multiple
waves, bounds and distinct VM-load/VS-store completion obligations.

### Parameter loads and half interpolation

RDNA2 §§10.4.2 and 12.11 establish MOV selectors 0=P10, 1=P20 and 2=P0.
Both encodings need access to the individual parameter words. The renderer's
completed interpolated varying does not provide those words. A dedicated
immutable synthetic parameter block is a possible implementation route.

P1LL_F16 takes both parameter operands from LDS; P1LV_F16 takes its addend
from an explicitly selected half of SRC2. P2_F16 uses an explicit full-width
SRC2 intermediate. Parameter-half selection and destination-half selection
are different fields. An initial exact numerical domain would still need to
exercise nonconstant results and retained destination halves; general rounding,
exceptional values and parameter allocation remain separate work.

### GWS execution architecture

RDNA2 §12.13 (pages 191–193) supplies resource-state transitions for all six
GWS operations. A bounded GPU-executed scheduler can keep separate guest PCs,
registers, resource queues and completion state. Queued P operations consume
credits on completion; barrier arrivals capture a generation flag and wait for
it to change. Repeated generations must be tested. An ordinary native barrier
cannot replace these guest operations.

An initial isolated domain can restrict INIT to zero or one, excluding its
unspecified counter-width boundary, and explicitly exclude resource-mode
changes, reinitialization with queued work and counter overflow. Deadlock and
execution-budget exhaustion must be observable errors. Deterministic scheduling
is a synthetic execution policy, not a claim about AMD queue fairness.

### Conditional paired exchange remains unresolved

The pinned RDNA2 XML confirms two separate 32-bit write predicates, taken from
the high bit of each source word, and 64-bit input/output spans. It does not
settle whether enabled writes retain or clear those predicate bits. General
LDS addressing and returning-atomic descriptions also do not fully settle this
instruction's alignment and result pairing. The more detailed RDNA4 equation
remains cross-generation evidence. Testing only disabled writes would not
establish conditional-exchange support.


### GFX10 multisample-load format restriction

LLVM's [merged image optimizer](https://github.com/llvm/llvm-project/blob/d85d143ad99006a5500b375bd199c087adf7778f/llvm/lib/Target/AMDGPU/AMDGPUImageIntrinsicOptimizer.cpp)
explicitly identifies a GFX10 restriction to single-channel textures. This
supports investigating an R32 resource contract, but does not establish one.
The optimizer's four-sample grouping and output extraction apply only to GFX11
and later, with another hardware restriction on GFX11.0. Its mapping must not
be imported into RDNA2 without further evidence. GFX10's DMASK-dependent output
width still requires a generation-specific fragment-ID/result mapping.

LLVM's GFX10-era [intrinsic rename](https://github.com/llvm/llvm-project/commit/2ddac69f983ffd2829a140b78bca1a8b6e6953f7)
explicitly requires an X-only resource. Its [dimension correction](https://github.com/llvm/llvm-project/commit/c07f2025e402510e72dbddfd7444599cb6db4f4d)
restricts the instruction to 2D MSAA and 2D MSAA-array surfaces. Neither defines
the sample-selection equation: for each ascending set DMASK bit `b[j]`, which
sample does `F(fragment_id, b[j])` place in `VDATA[j]`? Output register counts
alone cannot answer this, even for mask1 and fragment0.

The [native multisample probe](../testing/metal-msaa-probe.md) tests Metal's
ability to write and read distinct samples. It supplies target-side evidence,
not the missing RDNA2 selection equation.


### Evidence needed to unblock the unresolved mappings

A useful RDNA2 hardware experiment must use independently authored shaders and
nonuniform data, and retain the original instruction bytes and complete outputs.
It must not use a candidate translator to generate expected answers.

| Question | Discriminating experiment |
| --- | --- |
| Horizontal transfer anchor/order | Distinct texels and components, adjacent aligned/unaligned X coordinates, BY2/BY4 and PCK2/PCK4, each supported mask, and sentinel destination registers. Read back complete store regions as well as load registers. |
| Horizontal gather footprint | Distinct columns around fractional coordinates on both sides of texel boundaries; capture every result register for each component and packed form. |
| RDNA2 MSAA sample selection | R32 data distinct for every sample and pixel, multiple fragment IDs and DMASK values; capture all destination sentinels. Four- and eight-sample resources distinguish aligned groups from indexed windows. |
| Conditional exchange payload | All four combinations of the two source high-bit predicates, distinct lower payloads and initial memory, complete old-value returns and resulting memory. Begin with aligned, in-bounds LDS and zero offset. |
| LOD numerical agreement | Match the nonzero affine cases in the [Metal probe](../testing/metal-lod-probe.md) on RDNA2, recording raw and clamped results and complete descriptor state. Exact Metal-only results do not settle guest output tolerances. |
| Shader clocks | Establish a direct shader clock or a suspended-guest continuation contract, including units, width, ordering, pending state and availability. Ordinary command timing alone does not establish guest clock support. |

These are evidence requirements, not completed hardware tests. No RDNA2 or Xbox
hardware validation is claimed.


## Initial completion feasibility review — 2026-11-30

The clock-architecture and universal-exactness conclusions below were narrowed
by the subsequent [deep review](../research/s3-final24-deep-review.md). In
particular, a guest continuation can consume a supported GPU timestamp, and
an explicit bounded LOD compatibility policy is consistent with existing
project practice. Both candidates subsequently gained the bounded guest
implementations documented in [LOD and realtime continuations](lod-clock.md).

At that source-only review checkpoint, all 24 forms remained unsupported at
485/509. The current count and unresolved groups are recorded at the top of
this page; the historical findings below explain why semantic evidence is
needed alongside implementation.

### New routes checked

- **Horizontal operations:** relevant source/test searches in PAL
  `c5e800072a32f68b6ccc4422936d96167c6e0728` and LLPC
  `40cb8d95ad8d6f7f1652e3fd47d39667594cce08` did not find executable usage that
  supplies the missing coordinate/result equation. PAL's
  [descriptor construction](https://github.com/GPUOpen-Drivers/pal/blob/c5e800072a32f68b6ccc4422936d96167c6e0728/src/core/hw/gfxip/gfx9/gfx9Device.cpp#L4585)
  maps view channel swizzles into destination selectors. That does not establish
  horizontal texel order. These bounded searches do not prove that no public
  evidence exists elsewhere.
- **MSAA:** LLVM's [original gfx1030 introduction](https://github.com/llvm/llvm-project/commit/9ee272f13d88f090817235ef4f91e56bb2a153d6)
  and [review discussion](https://reviews.llvm.org/D81886) provide encoding and
  code-generation evidence, not the fragment-ID/DMASK selection equation.
  The tests include resource dimensions corrected by the later restriction
  linked above. They are not a hardware result oracle.
- **Conditional exchange:** the RDNA2 XML in AMD's
  [2026-08-06 archive](https://gpuopen.com/download/AMD_GPU_MR_ISA_XML_2026_08_06.zip)
  still has SHA-256 `d671ecbc36543674ab59e9b2feffd56718fd2137e7ad913c314f2e2508b9f4f7`.
  It establishes two high-bit predicates but no enabled-write payload equation.
  The older GCN3 and Vega manuals do not resolve it either. CDNA3 explicitly
  clears the high bit, but that is not RDNA2 evidence. For source `0x80000005`,
  the unresolved result is `0x00000005` versus `0x80000005`; an experiment must
  observe the complete stored word, not mask away the disputed bit.
- **Clocks:** Metal 4's
  [command-buffer timestamp](https://developer.apple.com/documentation/metal/mtl4commandbuffer/writetimestamp(counterheap:index:))
  records time after earlier command work completes; later work may already
  have started. The
  [precision setting](https://developer.apple.com/documentation/metal/mtl4timestampgranularity)
  requests encoder timestamp accuracy. Neither is a shader-callable instruction-time
  clock. The public MSL 4.1 specification review did not identify one.
- **LOD:** the native fragment probe demonstrates a useful Metal capability.
  The AMD/LLPC/API evidence still does not determine exact RDNA2 numerical
  outputs. A separate approximate compatibility policy would require review;
  it cannot silently replace the existing exact guest checks.

### What would permit implementation

For the 21 forms with unresolved discrete mappings, the most direct next evidence
is a public RDNA2-specific semantic clarification or independently authored RDNA2 hardware
experiments matching the discriminating cases above. Hardware results must
record device identity, raw instruction bytes, resource descriptors, inputs,
complete outputs and reproducible commands. A desktop RDNA2 result would still
not establish Xbox-specific behavior or unrestricted instruction semantics.

For the two clocks, a supported host mechanism and a documented guest clock-domain
policy are both required. The subsequent realtime implementation integrates
the host-scheduled continuation with guest scheduling and pending-state checks.
The separate MEMTIME domain remains unresolved. Do not treat ordinary command profiling, constant uploaded times or
instruction counters as completed guest clock support.

That initial source-only review ran no native tests. The subsequent deep review
records new native clock-continuation and LOD experiments separately. These
remain research evidence, not guest acceptance tests.
