# Deep review of the final 24 shader-memory forms

Research date: 2026-11-30. Baseline: `5f38bab` on
`local/repeated-frame-regression`. S3.5 remains **485/509 bounded forms**.
No additional AMD instruction is implemented or accepted by this report.

Subsequent implementation: [bounded fragment LOD and realtime continuations](../shaders/lod-clock.md)
now execute guest bytes with native tests. Current S3.5 coverage is 487/509;
this dated report preserves the preceding research and probe evidence.

This review found a working Metal timestamp-continuation mechanism and a
previously missing MSAA experimental control. It also checked broader compiler,
driver, device-library and historical documentation sources. It corrects the
previous statement that a shader-callable Metal clock is strictly necessary
for every possible implementation architecture.

| Area | Forms | Result of this review |
| --- | ---: | --- |
| Horizontal transfers and gathers | 19 | Broader source searches still do not establish coordinate/result mapping. |
| MSAA load | 1 | A concrete exact-instruction hardware experiment is possible; sample and fragment IDs must be distinguished. |
| Conditional exchange | 1 | Historical lineage and compiler definitions do not resolve the enabled-write payload. |
| LOD query | 1 | A bounded compatibility contract is consistent with existing project policy; exact AMD equivalence remains unproved. |
| Shader clocks | 2 | CPU-gated scheduling with GPU timestamp resolution and consumption works locally; guest semantics remain open. |

## Clock continuation: an architectural route demonstrated on Metal

A clock read need not execute inside one uninterrupted native shader if the
emulator deliberately suspends the guest at that instruction. A continuation
backend can persist state, obtain a timestamp, and resume. This is an
architectural inference; the experiment below establishes its host mechanism,
not the complete guest contract.

Apple documents [compute-pass timestamp attachments](https://developer.apple.com/documentation/metal/mtlcomputepasssamplebufferattachmentdescriptor),
[GPU counter resolution into a buffer](https://developer.apple.com/documentation/metal/converting-a-gpus-counter-data-into-a-readable-format),
and [completion waits](https://developer.apple.com/documentation/metal/mtlcommandbuffer/waituntilcompleted()).
A completed resolve can supply data to subsequent Metal compute work.
Direct single-dispatch translation still lacks a verified shader-callable clock.

### Original experiment and results

Run the original [probe](../../scripts/probes/metal-clock-continuation.swift):

```sh
MTL_DEBUG_LAYER=1 MTL_SHADER_VALIDATION=1 \
MTL_SHADER_VALIDATION_ENABLE_ERROR_REPORTING=1 \
MTL_SHADER_VALIDATION_REPORT_TO_STDERR=1 \
swift scripts/probes/metal-clock-continuation.swift
```

Coordinate exclusive GPU ownership. `--help` submits no work. Capability,
allocation, compilation, command and readback failures exit nonzero.
The optional `--same-buffer` mode tests the original ordering and applies the
same checks; failure is a research result, not a capability skip.

Each of eight stages updates 64 lanes of persistent state and captures start/end
GPU timestamps. The host waits for sampling completion **before encoding** a GPU
blit resolve. A separate compute dispatch reads the resolved GPU-private buffer,
records both timestamps and incorporates the end timestamp’s two halves into state for the next
stage. The CPU never reads or uploads timestamp values between stages. Final
readback includes shared output buffers. Submission sequencing is host-mediated.

Observed on Apple M4 Max, macOS 27.2.1 (26B131), Xcode 27.2 (27B52), native ARM64:

| Experiment | Observation |
| --- | --- |
| Completion-gated default | Passed 8 advance dispatches and 8 continuation dispatches: 512 lane continuations, 2,560 output words, 64 final state words and 16 nonzero, nondecreasing timestamps. |
| Same-command-buffer resolve | Failed. Initial experiments returned zero at stage0; the preserved control passed three stages then encountered zero at stage3. Partial success does not count as a passing run. |
| Omitted resolve mutation | Failed on the preserved error sentinel. |
| Omitted timestamp-dependent state update mutation | Failed the independent state comparison. |
| CLI / native checks | ARM64 compilation with warnings as errors, help, unknown-argument rejection, architecture and linked-library checks passed. |

The CPU recomputes the state recurrence independently using the captured values;
it cannot predict the clock values themselves. Equal timestamps are permitted,
so the result does not establish resolution or strictly increasing clocks.
The baseline passed in the scratch experiment and again in the preserved probe.
No Rust runtime code changed; the full Rust workspace suite was not rerun.

Local ignored logs: [baseline](../../artifacts/metal-clock-final.log),
[ordering control](../../artifacts/metal-clock-same-buffer.log),
[missing resolve](../../artifacts/metal-clock-skip-resolve.log), and
[missing time consumption](../../artifacts/metal-clock-omit-time-state.log).

A [firsthand wgpu report](https://github.com/gfx-rs/wgpu/issues/9414), especially
the July27 comments, independently reports a similar completion-order dependency
on M4 Max. Its original assertion that legacy timestamp sampling never works
is contradicted by later measurements in that same issue. The local experiment
supports the narrower ordering finding. This is not an Apple-specified universal
requirement, and the reported external test totals are not Xenora test results.

### What is still required for guest clock support

1. Define a bounded guest continuation ABI: program counter, scalar/vector
   registers, execution masks and independent pending-result state. Host command
   completion must not implicitly clear guest LGKM dependencies.
2. Define when each virtual wave suspends and resumes. The probe broadcasts each
   captured pair to 64 lanes; it does not sample a clock separately for each
   guest wave or lane.
3. Establish clock units, epoch, width, conversion/overflow and ordering.
   `S_MEMREALTIME` needs a constant-frequency domain. `S_MEMTIME` must not silently
   become the same clock just because both return 64 bits. Older AMD documentation
   describes a shader-core clock, which differs from a reference-time counter.
4. Check invalid timestamp/error values **before** exposing them to guest code.
   The research probe diagnoses errors after bounded continuations; that is not
   a fail-closed guest execution path.
5. Independently validate the decoder, waits, state preservation, runtime
   capability rejection and native continuations. Test device/OS coverage and
   quantify the scheduling cost before considering general use.

Apple's [timestamp-frequency query](https://developer.apple.com/documentation/metal/mtldevice/querytimestampfrequency())
and [clock correlation procedure](https://developer.apple.com/documentation/metal/converting-gpu-timestamps-into-cpu-time)
are relevant public mechanisms. Neither was used to claim guest units here.
The probe consumes raw GPU timestamp counters with units unassigned.
A realtime continuation is the better first candidate; shader-core-cycle
virtualization needs its own explicitly documented policy.

### A primary-source bridge for realtime units

The numeric guest frequency is still unmeasured, but its source is now identified:

1. AMD CLR's [wall-clock function](https://github.com/ROCm/clr/blob/627d4e33e49f7c28f8957a1ff8b662caf212c521/hipamd/include/hip/amd_detail/amd_device_functions.h#L628)
   uses `__builtin_readsteadycounter()` and names `hipDeviceAttributeWallClockRate`
   as the corresponding frequency query.
2. LLVM20.1.8 [lowers that counter](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Target/AMDGPU/SMInstructions.td#L1111)
   to `S_MEMREALTIME` under `HasSMemRealTime`, included by its
   [GFX10 feature definition](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Target/AMDGPU/AMDGPU.td#L1322).
3. CLR [queries the GPU agent frequency](https://github.com/ROCm/clr/blob/627d4e33e49f7c28f8957a1ff8b662caf212c521/rocclr/device/rocm/rocdevice.cpp#L1116)
   through `HSA_AMD_AGENT_INFO_TIMESTAMP_FREQUENCY` in Hz, converting it to kHz
   for the HIP property.
4. ROCr6.3.2 [initializes that value](https://github.com/ROCm/ROCR-Runtime/blob/rocm-6.3.2/runtime/hsa-runtime/core/runtime/amd_gpu_agent.cpp#L209)
   from libdrm's device-specific `gpu_counter_freq`, converting kHz to Hz.

This supports recording the relevant gfx103x GPU-agent frequency as part of a
future guest contract. It does not justify a universal100MHz constant, the
system-wide HSA timestamp frequency, a shared epoch, or exact instruction timing.
No AMD device frequency was measured here. The selected virtual clock's scaling,
overflow and relation to emulated execution still need a documented policy.

## MSAA: sample identity is a separate problem from output order

The AMD-authored [Vulkan fragment-mask extension, pinned to v1.3.280](https://github.com/KhronosGroup/Vulkan-Docs/blob/v1.3.280/appendices/VK_AMD_shader_fragment_mask.adoc)
defines a four-bit stored-fragment index for each API color sample:

```text
fragmentIndex = (fragmentMask >> (4 * sampleIndex)) & 0xf
```

Multiple API samples may refer to one stored fragment. Thus a test comparing
MSAA_LOAD directly against an API sample fetch can infer a false instruction
mapping unless it controls this distinction. This extension supplies an API
mapping, not the missing GFX10 instruction equation.

New compiler-history findings:

- LLVM [`b53cccf32fcfc2732e2abcc9381d9b48af7b7b9a`](https://github.com/llvm/llvm-project/commit/b53cccf32fcfc2732e2abcc9381d9b48af7b7b9a)
  fixes an omitted DMASK comparison in the image combiner. The optimizer still
  excludes GFX10; its GFX11 grouping transformation is not an RDNA2 oracle.
- LLVM [`34b6285735c999d2fab77b0ff8e5b497d86df3af`](https://github.com/llvm/llvm-project/commit/34b6285735c999d2fab77b0ff8e5b497d86df3af)
  treats MSAA_LOAD as a sampler operation for wait/clause purposes despite its
  lack of a sampler operand. A hardware experiment must handle completion
  correctly and avoid combining unrelated outstanding operations.
- Mesa history [`7fd49aa6f1bfa57d02c2c2c4a71c97561fab0d70`](https://gitlab.freedesktop.org/mesa/mesa/-/commit/7fd49aa6f1bfa57d02c2c2c4a71c97561fab0d70)
  records optimizer workarounds. Passing an ordinary sample-fetch test does not
  establish that MSAA_LOAD was selected or executed.

### A discriminating gfx103x hardware experiment

Mesa's [shader replacement hook](https://gitlab.freedesktop.org/mesa/mesa/-/blob/0d14143928fac93feab753b709ef825c94406704/src/gallium/drivers/radeonsi/gfx/si_debug_gfx_compute.c#L105)
and [LLVM compilation integration](https://gitlab.freedesktop.org/mesa/mesa/-/blob/0d14143928fac93feab753b709ef825c94406704/src/gallium/drivers/radeonsi/gfx/si_shader_llvm.c#L74)
provide a possible route for an original replacement ELF shader. Preserve the
driver ABI/configuration and confirm the uploaded opcode by disassembly.
This is a proposed route, not a built or executed AMD harness. No Vulkan runtime
is proposed for Xenora on macOS.

1. Use real gfx103x hardware and a supported 8× R32_UINT resource with distinct
   integer tags per pixel and sample. Verify the initialized API samples.
2. Build a reference table with ordinary IMAGE_LOAD using the **same descriptor**
   and explicit stored-fragment IDs. Require distinct initialized fragment values;
   establish/control compression and fragment-mask behavior.
3. Seed all destination registers with sentinels. Execute one exact MSAA_LOAD,
   an appropriate full completion wait, and write every destination to readback.
4. Use fragment ID1 with DMASK1,2,4,8 first. It separates these competing,
   currently unproven hypotheses without exceeding eight fragments:

| Selected mask-bit index `b` | `fragid+b` | `(fragid & ~3)+b` | `4*fragid+b` | `fragid OR b` |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 1 | 0 | 4 | 1 |
| 1 | 2 | 1 | 5 | 1 |
| 2 | 3 | 2 | 6 | 3 |
| 3 | 4 | 3 | 7 | 3 |

5. Then use sparse masks5,9,10 and full mask15 to establish packing/order and
   preservation of untouched registers. Repeat with other pixels/payloads.
   Record raw code, descriptors, device/driver identity and complete output.

This can resolve a meaningful bounded domain. It still cannot certify every
operand mode or Xbox behavior.

## Horizontal operations: historical evidence does not supply a permutation

The deeper search covered Mesa's AMD compiler, RADV, radeonsi and r600 paths.
Active usages or expected-output tests were not found in the inspected scope;
ACO has commented-out horizontal gather definitions. LLVM's
[enablement](https://github.com/llvm/llvm-project/commit/6a1aa627faa272b6fdbed998b42eeb7221ee81d5)
and [encoding correction](https://github.com/llvm/llvm-project/commit/4e62d02db9309486e5f2c8433f2499b906ba114d)
add encoding evidence, not execution semantics.

AMD's [Vega7nm ISA](https://gpuopen.com/download/Vega_7nm_Shader_ISA_26November2019.pdf)
corroborates horizontal footprints. Its [IL FETCH4 description](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/programmer-references/AMD_Intermediate_Language_IL_Specification_v2.pdf#page=172)
gives ordinary 2×2 gathering behavior, which does not define a 4×1 permutation.

R32 with identity swizzle removes subword conversion ambiguity. Aligned X or
mip0 alone does not establish element order. Equal texels hide permutations;
a load/store round trip can also pass if two wrong permutations cancel. The
required experiment must compare loads and stores independently against distinct
raw texels and full-region readback.

## Conditional exchange: no safe nontrivial common subset found

The deeper historical review distinguishes pre-GCN compare-exchange from
DS126. The [Evergreen manual](https://docs.amd.com/api/khub/documents/lMd~Rb1b_AOs0nYgx3YxHA/content#page=397)
describes a separate comparison operand for LDS compare-exchange; it does not
supply DS126's two source-high-bit write predicates.

The [LLVM20.1.8 DS definition](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Target/AMDGPU/DSInstructions.td#L668)
and Mesa's opcode table gate DS126 to gfx7 and later. They establish availability,
not a payload transform. Searches of ROCm CLR atomic tests and current device
libraries did not find an emitting intrinsic or measured-result test in scope.

For an enabled source `0x80000005`, the unresolved memory result remains
`0x00000005` versus `0x80000005`. Every enabled source has its high bit set, so
there is no enabled-source subset where those two models return identical raw
memory. Masking the disputed bit from readback would conceal the uncertainty.
The four-predicate-combination experiment in the inventory remains necessary.

## LOD: separate compatibility policy from bit-exact AMD equivalence

The earlier assessment treated exact AMD numerical identity as a universal
requirement. That was too strong. Xenora already uses published error bounds
for transcendentals and labels a chosen DOT2 reduction rule as project policy
where the public description does not specify intermediate rounding. See
[existing numerical contracts](../shaders/msl.md). A new bounded LOD policy can
follow this pattern without changing any existing tolerance or acceptance result.

Microsoft's [LOD instruction description](https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/lod--sm4-1---asm-)
returns clamped and unclamped results, permits negative raw LOD, and leaves point
mip filtering undefined. Its [functional specification](https://microsoft.github.io/DirectX-Specs/d3d/archive/D3D11_3_FunctionalSpec.htm),
sections 7.18.11, 7.18.16.1 and 22.5.6, permits footprint calculation approximations.
Fixed-point precision rules do not supply a universal ±1/256 error bound for
floating-point LOD query results. No general cross-vendor exact-result guarantee
was established. These are Direct3D facts, not proof of every RDNA2 operand mode.

AMD LLPC at `40cb8d95ad8d6f7f1652e3fd47d39667594cce08` emits normalized GET_LOD
with mask3 through [ImageBuilder](https://github.com/GPUOpen-Drivers/llpc/blob/40cb8d95ad8d6f7f1652e3fd47d39667594cce08/lgc/builder/ImageBuilder.cpp#L1539).
Its [SPIR-V translator](https://github.com/GPUOpen-Drivers/llpc/blob/40cb8d95ad8d6f7f1652e3fd47d39667594cce08/llpc/translator/lib/SPIRV/SPIRVReader.cpp#L7835)
separately handles zero derivatives by changing the raw component. This is a
reason to exclude zero-gradient inputs initially, not a basis for inventing
ordinary-case precision.

A useful initial project contract can admit full fragment quads, affine
normalized coordinates, a real 2D complete mip chain with base0, zero bias,
linear filtering and equal-axis nonzero texel footprints `2^k`. Its declared
expectations would be exact `raw=k` and `clamped=clamp(k,L,U)` for a finite set
of integer exponents and mip-range-contained clamps. Other inputs must reject.
This is an API-inspired compatibility policy; it is not established AMD bit identity.

### Additional native evidence

The [existing LOD probe](../testing/metal-lod-probe.md) now supports:

```sh
MTL_DEBUG_LAYER=1 MTL_SHADER_VALIDATION=1 \
MTL_SHADER_VALIDATION_ENABLE_ERROR_REPORTING=1 \
MTL_SHADER_VALIDATION_REPORT_TO_STDERR=1 \
swift scripts/probes/metal-lod.swift --anisotropy16
```

Apple's June2026 MSL wording mentions a maximum-anisotropy cap on clamped LOD,
which does not describe the earlier anisotropy1/LOD4 observation. The additional
experiment sets maximum anisotropy16 while retaining **isotropic** footprints
and all LOD clamps at or below6. This avoids that particular cap ambiguity in
the tested domain; it does not resolve the wording for general inputs.

On the same M4 Max host, the default and anisotropy16 variants each passed
**21 draws / 5,376 pixels**, comparing all four output components with exact
Float equality and validation enabled. Expected values and tolerances were
unchanged. Logs: [default](../../artifacts/metal-lod-deep-default.log),
[anisotropy16](../../artifacts/metal-lod-deep-anisotropy16.log).
This does not test anisotropic footprints or different Apple GPU families.

The next implementation step is a reviewed bounded guest/fragment contract,
with operand validation, result ordering, resource/sampler binding, negative
cases and independent native readback. General precision, zero gradients,
fractional footprints and wider descriptor states remain open. There is no
existing guest GET_LOD acceptance test to weaken; none is declared passed here.

## Recommended implementation order

1. **Bounded LOD compatibility:** the existing native route and explicit-policy
   precedent make this the nearest implementation candidate. Keep project
   expectations and hardware-equivalence claims separate.
2. **Realtime-clock continuation:** integrate the proven host mechanism with a
   minimal guest state machine, units policy and pending-result validation.
   The prototype's host waits have a cost; profile before expanding the domain.
3. **Shader-cycle clock:** settle a separate virtual clock-domain policy before
   sharing any machinery with realtime. A common 64-bit result shape is insufficient.
4. **Remaining 21 forms:** obtain the discriminating gfx103x evidence or explicit
   AMD equations for the 19 horizontal forms, MSAA load and conditional exchange.
   Repeat source searches only when new material or a specific lead appears.

These are actionable routes, not completed support. The coverage map remains
unchanged until implementation and its declared validation actually land.

## Search reproducibility and limits

| Source snapshot | Inspected scope |
| --- | --- |
| Mesa `0d14143928fac93feab753b709ef825c94406704` | MSAA pass: 1,876 relevant files under AMD/compiler/radeonsi. Horizontal pass: 1,120 files including r600. These overlapping counts must not be added as unique files. |
| Mesa Android mirror `224e91e39836d3ca31f80df2e0379e55c70574f8` | 71 ACO/compiler-test files for conditional exchange. |
| ROCm CLR `627d4e33e49f7c28f8957a1ff8b662caf212c521` | 851 files covering HIP device/atomic and OpenCL runtime/performance tests. |
| ROCm LLVM `8e27c6189559b23661e069f81b54066fc76171dc` | 178 files including relocated `amd/device-libs`, tests and AMDGPU definitions. |
| VK-GL-CTS `05ca62dcffe1353d8e058a6a9d759e3fa1007449` | Multisample storage and AMD fragment-mask tests. API tests do not force MSAA_LOAD. |
| Piglit `cdb765a36b785799eea414b3379c2f88b7429f9b` | Sample-ID and multisample-fetch tests; useful controls, not instruction-level results. |

Mesa snapshots were inspected through pinned mirrors when the canonical server
was unavailable; links above identify corresponding upstream revisions. A
broader horizontal-alias archive scan timed out and is not included as completed.
Negative search results are scoped observations, not proof that public evidence
cannot exist. No emulator source, confidential materials or proprietary game
shaders were used. The Metal probe is original; upstream implementation code
was not copied or adapted.
