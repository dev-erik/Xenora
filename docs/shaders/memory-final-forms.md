# Final shader-memory forms

At the start of this work, S3.5 contains 464/509 decoded encoding forms.
The remaining 45 are listed below. This is an encoding inventory, not a
measure of full instruction semantics, independent acceptance or Xbox compatibility.
An instruction is not complete merely because its operands can be decoded.

The current implementation adds five bounded forms: VOP3 P1/P2 F32
interpolation, DS_APPEND, DS_CONSUME and S_BARRIER. S3.5 is now **469/509**,
with **40 remaining**. The table and exact inventory below retain the starting
45-form scope so the completed additions and unresolved work remain traceable.
Native results are recorded in the [checkpoint](../testing/local-graphics-checkpoint.md#stage-35-shared-counters-and-interpolation).

| Group | Forms | Required work and evidence |
| --- | ---: | --- |
| Horizontal image transfers | 16 | Establish BY2/BY4 and PCK2/PCK4 address selection, component packing, result spans and store ordering; then implement and test boundaries. |
| Horizontal gathers | 3 | Establish GATHER4H footprint origin/order and packed GATHER4H/GATHER8H result layout. |
| Image LOD query | 1 | Define derivative participation, raw/clamped LOD and sampler state before implementing GET_LOD. |
| Multisample image load | 1 | Establish fragment-ID selection and sample/result order for MSAA_LOAD. |
| BVH intersection | 2 | Establish node representation, pointer decoding, intersection and result semantics; validate original box and triangle fixtures. |
| Interpolation | 7 | Validate operand encodings and parameter sources, preserve phase dependencies, then test native rendered results. |
| Global ADDTID | 2 | Establish exact address calculation, scalar base and lane identity before extending memory access. |
| Shared LDS counters | 2 | Implement one APPEND/CONSUME update per guest wave, broadcasting the pre-update counter; test communication between waves. |
| Workgroup barrier | 1 | Map guest workgroups to native groups and preserve convergence and separate memory-completion obligations. |
| GWS semaphore/barrier | 6 | Model shared resources, queued waves, wakeups and generation state. |
| Ordered GDS counter | 1 | Preserve wave launch order and release/done protocol; ordinary atomic scheduling is insufficient. |
| Conditional paired exchange | 1 | Resolve address/result semantics for CONDXCHG32_RTN_B64, including independent word predicates. |
| Shader clocks | 2 | Provide execution-time reads with established clock domains and wave-uniform scalar results. Host submission timestamps are insufficient. |

## Exact inventory at entry

| Encoding | Opcode | Instruction | Current status |
| --- | ---: | --- | --- |
| DS | 24 | `DS_GWS_SEMA_RELEASE_ALL` | Unsupported |
| DS | 25 | `DS_GWS_INIT` | Unsupported |
| DS | 26 | `DS_GWS_SEMA_V` | Unsupported |
| DS | 27 | `DS_GWS_SEMA_BR` | Unsupported |
| DS | 28 | `DS_GWS_SEMA_P` | Unsupported |
| DS | 29 | `DS_GWS_BARRIER` | Unsupported |
| DS | 61 | `DS_CONSUME` | Bounded implementation; acceptance pending |
| DS | 62 | `DS_APPEND` | Bounded implementation; acceptance pending |
| DS | 63 | `DS_ORDERED_COUNT` | Unsupported |
| DS | 126 | `DS_CONDXCHG32_RTN_B64` | Unsupported |
| GLOBAL | 22 | `GLOBAL_LOAD_DWORD_ADDTID` | Unsupported |
| GLOBAL | 23 | `GLOBAL_STORE_DWORD_ADDTID` | Unsupported |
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
| VINTRP | 2 | `V_INTERP_MOV_F32` | Unsupported |
| VOP3 | 512 | `V_INTERP_P1_F32` | Bounded implementation; acceptance pending |
| VOP3 | 513 | `V_INTERP_P2_F32` | Bounded implementation; acceptance pending |
| VOP3 | 514 | `V_INTERP_MOV_F32` | Unsupported |
| VOP3 | 834 | `V_INTERP_P1LL_F16` | Unsupported |
| VOP3 | 835 | `V_INTERP_P1LV_F16` | Unsupported |
| VOP3 | 858 | `V_INTERP_P2_F16` | Unsupported |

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
