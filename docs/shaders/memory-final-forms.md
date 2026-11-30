# Final shader-memory forms

At the start of this work, S3.5 contains 464/509 decoded encoding forms.
The remaining 45 are listed below. This is an encoding inventory, not a
measure of full instruction semantics, independent acceptance or Xbox compatibility.
An instruction is not complete merely because its operands can be decoded.

S3.5 currently has **483/509 bounded encoding forms**, with **26 remaining**.
This inventory began with 45 unsupported forms at 464/509. Nineteen now have
bounded implementations; the exact table retains all 45 for traceability.
The latest continuation adds fourteen forms to the prior 469/509 checkpoint.
Implementation and local native tests do not establish full semantics,
independent formal acceptance or Xbox compatibility.

| Remaining group | Forms | Required work and evidence |
| --- | ---: | --- |
| Horizontal image transfers | 16 | Establish BY2/BY4 and PCK2/PCK4 address selection, component packing, result spans and store ordering. |
| Horizontal gathers | 3 | Establish GATHER4H footprint origin/order and packed GATHER4H/GATHER8H result layout. |
| Image LOD query | 1 | Define derivative participation, raw/clamped LOD and sampler state. |
| Multisample image load | 1 | Establish fragment-ID selection and sample/result order for MSAA_LOAD. |
| BVH intersection | 2 | Establish node representation, pointer decoding, intersection and result semantics. |
| Conditional paired exchange | 1 | Resolve RDNA2 enabled-write payload, address/result semantics and independent word predicates. |
| Shader clocks | 2 | Establish clock domains and execution-time reads, including a usable runtime implementation. |
| **Total** | **26** | These forms remain rejected; research findings are not counted as execution support. |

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
| MIMG | 96 | `IMAGE_GET_LOD` | Unsupported |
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
| MIMG | 230 | `IMAGE_BVH_INTERSECT_RAY` | Unsupported |
| MIMG | 231 | `IMAGE_BVH64_INTERSECT_RAY` | Unsupported |
| SMEM | 36 | `S_MEMTIME` | Unsupported |
| SMEM | 37 | `S_MEMREALTIME` | Unsupported |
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

The image review did not establish a complete executable contract for any of
the 23 remaining MIMG forms. This describes the sources inspected, not a claim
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
- BVH descriptions establish input/result spans and descriptor fields, but
  the inspected evidence does not establish fetched node layouts, pointer
  interpretation and numerical intersection behavior.

Sources include AMD RDNA2 §§8.2.3–8.2.4, 8.2.10 and 12.16, and LLVM's
[pinned image definitions](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Target/AMDGPU/MIMGInstructions.td)
and [MSAA tests](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/test/CodeGen/AMDGPU/llvm.amdgcn.image.msaa.load.x.ll).
The official RDNA2 XML hash matches the repository pin:
`d671ecbc36543674ab59e9b2feffd56718fd2137e7ad913c314f2e2508b9f4f7`.

Apple's [MSL specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf)
and documented command/device timestamp APIs did not establish a
shader-callable instruction-time clock in this review. Encoder counter sampling
cannot be substituted for a clock read inside a running shader. AMD's guide
also lists MEMTIME while its change list says SHADER_CYCLES replaced it; this
availability/clock-domain inconsistency remains unresolved.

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
