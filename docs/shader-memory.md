# Bounded shader byte memory

Current S3.5 coverage is **487/509 bounded forms**, with **22 remaining**.
The [fragment LOD and realtime contract](shaders/lod-clock.md) adds two dedicated
Metal backends to the memory interfaces below. Their immutable resource and
continuation requirements do not expand the ordinary byte-memory ABI.

The first eight S3.5 batches add 400 desktop gfx1030 encoding forms: 55 GLOBAL,
54 FLAT, 22 SCRATCH, 108 local-memory, 67 buffer, 16 typed-buffer, ten scalar
load and sixty-eight image forms. This is an executable synthetic compute contract, not general guest
addressing or Xbox compatibility. Independent semantic acceptance remains pending.

## Forms

GLOBAL and FLAT support opcodes 8–15 (unsigned/signed byte and halfword,
dword and two/three/four dword loads), 24–31 (byte/halfword/dword and
multiword stores, including high-half byte/halfword stores), and 32–37
(byte/halfword loads into either destination half). SCRATCH supports the same transfer opcodes (8–15 and 24–37).
D16 loads retain the opposite destination half. Signed byte D16 loads
sign-extend to 16 bits; ordinary signed loads extend to 32 bits.

## Integer atomic forms

GLOBAL and FLAT each support 26 integer atomic forms: 32-bit SWAP, CMPSWAP,
ADD, SUB, signed/unsigned MIN/MAX, AND, OR, XOR, INC and DEC, plus 64-bit
SWAP, CMPSWAP, ADD, SUB, signed/unsigned MIN/MAX, AND, OR, XOR, INC and DEC. This is 52 forms; return and nonreturn modes
are both supported but do not add separate inventory counts. GLOBAL additionally
supports returning CSUB, described below.

GLC selects whether the original memory value is returned. A returning atomic
owns its complete pending destination range until VM completion; a nonreturning
atomic requires VSCNT completion. FLAT additionally requires LGKM completion.
Inputs are captured before memory or destinations change, including when
sources overlap the return range. Compare-and-swap takes replacement first,
then comparison; its 64-bit form reads four consecutive source VGPRs. ADD/SUB
wrap at the operation width. INC resets to zero at or above its unsigned limit;
DEC resets to the limit when the old value is zero or above that limit.

All atomic addresses remain inside the lane's exclusive 64-byte GLOBAL window;
FLAT aliases that window. The compiler uses integer read-modify-write expressions
on its private byte array. This implements atomic instruction results only
under exclusive addressing: it does **not** provide shared-address atomicity,
inter-lane contention, device atomic scopes or cache coherence. Four-byte
alignment and complete 4/8-byte span validation apply. Floating-point atomics,
CSUB and unsupported flags are rejected.

## Exclusive local memory

The initial DS subset supports opcodes 0–13, 32–44, 54 and 57–60: 32-bit integer
updates with and without old-value returns, a dword write, and dword or
signed/unsigned byte/halfword reads. RSUB subtracts memory from its operand.
MSKOR clears DATA0 mask bits then ORs the entire DATA1 value; DATA1 is not
masked. Signed reads extend to 32 bits.

A program containing DS operations selects a separate interpretation of the
same 24-word frame: the first 64 bytes initialize an **exclusive local-memory
slice per logical lane**, and the final 32 bytes are preserved. Output returns
the complete frame. DS and GLOBAL/FLAT/SCRATCH operations cannot be mixed.
This is a restricted LDS execution subset; it does not implement shared
workgroup storage, cross-lane addressing, contention or barriers.

The gfx1030 DS encoding uses OP bits 25:18, GDS bit 17 and reserved bit 16,
confirmed against the pinned AMD machine-readable inventory and LLVM assembly.
The older guide's Table 94 shows different field positions; those are not used
for gfx1030 decoding.

DS addresses use v2 (initially zero), updated only by constant moves, plus
unsigned byte OFFSET0. The complete naturally aligned access must fit 64
bytes. Single-access forms require OFFSET1 zero; GDS and unused operand fields must be zero. Data and return
registers are v3–v255; MSKOR captures both data registers before any write,
including when either overlaps the return register. Every DS operation,
including nonreturning writes, requires LGKM completion before another
transfer or termination. Returned registers cannot be consumed or overwritten
before completion; nonreturning sources may be changed after issue.

## Wide, paired and D16 local memory

The next 50 DS forms add opcodes 14, 16, 30, 31, 45, 46, 48, 55;
64–78 and 80; 96–110, 112, 118, 119; and 160–167. They cover 64-bit
integer updates and reads/writes, 32/64-bit compare-and-store and exchange,
paired transfers, byte/halfword stores and D16 transfers.

A 64-bit value occupies consecutive VGPRs, low word first; odd starts are
allowed, but every source and result word must fit v3–v255. Paired 64-bit
returns occupy four VGPRs. All pending result words are unreadable and cannot
be overwritten until LGKM completion. Inputs and both original memory values
are captured before any memory or register write. Compare-and-store takes
DATA0 as comparison and DATA1 as replacement, opposite to the GLOBAL/FLAT
compare-and-swap ordering. Returning updates expose the original memory value.

Paired operations use independently checked OFFSET0/OFFSET1 values multiplied
by their element width (4 or 8 bytes), then added to known v2. Both naturally
aligned spans must fit the 64-byte slice. Offset order may be reversed; equal
offsets reject because the hardware's collapsed-access return contract is
outside this subset. This is an admission restriction, not a claim that equal
offsets are invalid encodings. Single 64-bit accesses require eight-byte alignment.

D16 reads retain the opposite half of an initialized destination. Signed byte
reads extend to 16 bits before replacing the chosen half. High-half stores
select the source's upper half; byte stores use its low eight bits after that
selection. Ordinary byte/halfword stores preserve neighboring bytes.

This adds no shared LDS, workgroup barriers, general address-space composition
or floating-point local atomics. The existing host frame and launch rules apply.

## Fixed buffer descriptors

The fifth batch adds 50 MUBUF forms: eight formatted transfers, sixteen further
unformatted transfers and twenty-six integer atomics. The six existing buffer
forms also accept this byte-offset contract without increasing the inventory.
Their original indexed, one-word contract remains available separately.

Buffer programs use the 24-word frame with 64 exclusive buffer bytes and 32
preserved bytes. They cannot mix with the other memory contracts. Four implicit,
immutable resource descriptors alias the same exclusive buffer:

| SGPR range | Format | Channels |
| --- | --- | --- |
| s[0:3] | 32_UINT (20) | X |
| s[4:7] | 32_32_UINT (62) | XY |
| s[8:11] | 32_32_32_UINT (72) | XYZ |
| s[12:15] | 32_32_32_32_UINT (75) | XYZW |

Each descriptor has zero stride and NUM_RECORDS=64, measured in bytes because
stride is zero. Swizzle and thread-ID addition are disabled; component selection
is identity for the declared width and bounds checking is raw. Formatted
instructions require the descriptor matching their component count. This
implements complete unsigned 32-bit component transfers; it does not implement
arbitrary format conversion or runtime descriptor updates. Unformatted and
atomic operations require s[0:3]. No guest SGPR contents are imported.

Only OFFEN is enabled, with v2 supplying a known byte offset and inline zero
SOFFSET. The unsigned 12-bit instruction displacement is added without wrapping.
The entire access must fit the 64-byte window and be naturally aligned up to
four bytes. Out-of-bounds programs reject rather than emulate hardware zero
loads or suppressed writes. IDXEN, LDS, TFE, cache flags and reserved bits reject;
GLC is accepted only to select an atomic's old-value return. Data starts at v3
or later and every source/result word must fit the register bank.

Returning atomics capture all inputs before replacing VDATA with the old memory
value. Compare-and-swap uses replacement then comparison, including four source
words for its 64-bit form. Loads and returning atomics require VM completion;
stores and nonreturning atomics require VSCNT completion. D16 reads preserve the
other initialized half. Source capture, pending spans and exclusive-address
limitations are the same as the earlier byte-memory contract. No cross-lane
atomicity or graphics-stage integration is added.

## Typed buffers and packed formatted transfers

All sixteen MTBUF identities admit the matching UINT32 formats 20, 62, 72 and
75 for one through four components. They require OFFEN with known v2, inline
zero SOFFSET, resource s[0:3] and no cache/fault flags. The instruction format
overrides the resource format. Ordinary typed transfers preserve all component
bits. The ten new MUBUF formatted D16 forms use the matching fixed descriptors
from the previous batch; D16_HI_X uses the one-component descriptor.

Packed stores take two unsigned 16-bit components per VGPR, low half first,
and zero-extend each component into a 32-bit memory element. D16_HI_X selects
the upper half. Packed loads assemble those components into the same register
layout. Only the transferred halves are considered defined. An odd final component
leaves the upper half unavailable; D16_HI_X leaves the lower half unavailable.
A matching D16 store may consume the defined half, but whole-word consumers
and stores using the opposite half reject until the register is fully overwritten.
This avoids asserting unresolved opposite-half behavior for formatted loads. Complete memory and register
spans, source capture, VM/VS waits and descriptor matching are enforced.

**Formatted D16 loads require a proof that the memory values fit 16 bits.**
Every component must have been established by a preceding D16 store in the same
program. Ordinary stores or atomics invalidate the proof for any overlapping
32-bit cell, including partial writes. Arbitrary input values and out-of-range
integer conversion reject. This conservative subset avoids claiming unverified
saturation behavior; it is not a general formatted-conversion implementation.

GLOBAL and MUBUF also support unsigned conditional subtract (CSUB): return the
old value when GLC requests it (GLOBAL requires GLC=1), and store zero if old is below the operand,
otherwise old minus operand. FLAT CSUB is not present in the pinned inventory
and remains rejected.

## Wave-uniform scalar loads

Ten SMEM forms read one, two, four, eight or sixteen dwords, through either a
fixed scalar pointer or fixed buffer descriptor. Their **readonly input region**
is the first 64 bytes of the first logical input frame in each wave. Every lane
in that wave sees the same scalar values; separate waves have separate inputs.
This region is a distinct virtual allocation from the private GLOBAL output
windows, even though the host input initializes both from the same words.

The base is s[0:1] for pointer loads or s[0:3] for buffer loads; destinations
start at s4, fit s[0:105], and meet pair/quad alignment. Byte displacements are
nonnegative, dword-aligned and completely contained in 64 bytes. Offset SGPRs,
cache flags and arbitrary pointers are not admitted. Loaded scalar registers
remain unavailable until LGKM completion. Plain V_MOV_B32 may then copy them
to data VGPRs. One outstanding transfer is allowed across both register banks.
These programs compose only with private GLOBAL transfers, not atomics or other
memory families. The existing 24-word frame and 4096-word cap apply.

## Larger local windows and wide transfers

The six DS paired ST64 forms multiply their independent offsets by 64 times
their 4/8-byte element width. A program containing one selects a **264-word
frame**: 1024 exclusive local bytes followed by 32 preserved bytes. Both
addresses are independently bounded and naturally aligned; equal offsets still
reject. Other programs retain the 24-word frame. Large local programs permit
at most 128 logical lanes (33,792 host words), including complete Wave64
populations. The raw trusted-MSL entry point retains its 4096-word cap; only
validated compiled large-local frames receive the expanded dispatch allowance.

Four DS wide transfers move 96 or 128 bits as consecutive low-word-first VGPRs.
They require 16-byte alignment in this subset and validate the full span.
DS_WRAP_RTN_B32 captures both operands and the old value, then subtracts DATA0
when old is at least DATA0, otherwise adds DATA1 modulo 32 bits. It returns old
after LGKM completion. DS_NOP has no memory or register effect and neither
completes nor creates a pending transfer. These operations do not add shared
LDS, inter-lane atomics or barriers.

## Finite-normal floating-memory operations

The seventh batch adds F32/F64 compare-swap, minimum and maximum in GLOBAL,
FLAT and fixed buffers, plus local compare-store/min/max and F32 add, with and
without returned values. These operations require **finite, normal, nonzero**
operands; local addition also requires a finite, normal, nonzero result. NaNs,
infinities, both zeros, subnormals and guest numerical mode changes are outside
this contract. This restriction avoids inferring unresolved memory-unit
special-value rules from general vector-ALU rules.

`CompiledShader::validate_input` checks both launch size and the numerical
contract. The compiled shader retains a private input-checking plan that follows
moves, raw word loads/stores and floating updates in program order, including
returned values and operand overlap. `NativeCompute::run_compiled_words` runs
this check before creating or dispatching the Metal pipeline. The check never
supplies GPU output. Calling the raw trusted-MSL API bypasses this check and is
not a supported way to execute these guest programs.

Floating programs compose only with plain vector moves, raw full-word transfers,
completion waits and their floating updates. Narrow/formatted transfers, other
atomic kinds, scalar/image operations and control flow reject. Normal comparisons
preserve the selected input bits; F64 comparisons use integer sign/magnitude
ordering on Metal. F32 addition uses round-to-nearest-even and rejects inputs or
results needing the unresolved special-value policy. All accesses still use
exclusive lane windows: this does not add shared-address atomicity.

## Fixed one-dimensional images

Eighteen new MIMG forms use a synthetic, lane-exclusive **16-texel R32_UINT 1D
image with one mip level**, occupying the first 64 bytes of the 24-word frame.
The remaining 32 bytes are preserved. Loads, mip loads, raw packed loads, mip
stores, resource queries and thirteen integer atomic operations execute on this
fixed resource. Its MSL representation is the bounded private memory array;
it does not bind arbitrary host Metal textures or guest descriptors.

Resource s[0:7], dimension 1D, known integer coordinate v2, canonical flags and
one-component masks are required. Compare-swap uses mask 3 for its two source
words and returns the original value in the first word when GLC is set.
Mip operations take a known zero in v3. Resource queries take mip zero in v2
and return width 16 (mask 1). Other masks reject at execution admission because
unused 1D height/depth values are not settled by the available primary evidence. No sampler is used. Loads, stores and atomics require UNRM=1; the resource
query retains UNRM=0 as this implementation's canonical restriction, not a
claim that other query encodings are universally invalid. Earlier local fixtures omitted UNRM on integer image
accesses; the gather extension corrects those encodings and rejects the old
noncanonical form, following AMD RDNA2 §8.2.1.

Image programs compose only with plain moves, waits and these image operations.
Loads/queries and returning atomics require VM completion; stores and nonreturning
atomics require VS completion. Complete register spans, source snapshots,
coordinate bounds, descriptor alignment and pending-result hazards are checked.
Graphics rejects these forms, including instructions skipped by a branch.

## Host and guest contract

Except for the explicitly selected larger-local contract, each logical lane consumes and produces **24 u32 words**. Words 0–15 are
64 global bytes; words 16–23 are 32 private scratch bytes. The byte order is
little-endian. Input initializes both regions; output returns the complete
frame, preserving untouched bytes. Call `NativeCompute::run_compiled_words`
with compiled shaders; `CompiledShader::memory_frame_words()` returns 24, or 264 for the larger-local contract.
The existing one-word ABI remains in use for programs without these forms.

GLOBAL/FLAT addresses use immutable v[0:1], representing a lane's disjoint
64-byte global window. FLAT resolves only to that global window and aliases
GLOBAL. SCRATCH uses v2, initially zero, plus its immediate displacement.
Only an immediate V_MOV_B32 may update v2. Transfer data uses v3–v255;
complete multiword spans must fit. Global base registers v0/v1 cannot be read as data; v2 may be copied to a data VGPR.
SGPR address bases, caches/modifiers, LDS destinations, other apertures and
cross-lane memory access are rejected.

The full access must fit its region. Alignment is the smaller of access
width and four bytes; this is a selected DWORD_STRICT-style policy, not a
claim that hardware forbids all unaligned accesses. GLOBAL/SCRATCH offsets
are signed 12-bit values; FLAT admits canonical nonnegative 11-bit offsets.
FLAT bit 11 is ignored by hardware but rejected here as a noncanonical encoding.
Known scratch base plus displacement is checked before translation.

Only plain e32 V_MOV_B32, admitted transfers/atomics, zero-counter waits and a final
S_ENDPGM may appear. There is one outstanding transfer at most. Load results
are unavailable until completion; pending destinations cannot be read or
overwritten. Stores capture their source values. GLOBAL/SCRATCH loads require
VM completion; stores require VSCNT completion. FLAT additionally requires
LGKM completion. This conservative FLAT rule is an admission policy; the
implementation does not model asynchronous hardware counters or cache scopes.
Every transfer must complete before another transfer or termination.

Wave32 may use partial populations. Full-wave requests count logical frames,
not host words; Wave64 requires complete 64-lane populations. The ordinary 1–4096-word limit and the 1024-byte program limit apply; the larger-local contract has its explicit host-word exception. The Metal kernel has one
active invocation per logical frame, operates on a private byte array, then
writes its disjoint output frame. This preserves the admitted aliasing and
ordering contract; it does not implement shared global memory.

## Validation and remaining work

Run `./scripts/validate-memory.sh` on native ARM64 macOS. Tests include raw
encoding/LLVM checks, an independently implemented byte reference, boundary
transfers, signed loads, half preservation, multiword access and native Metal
readback. Metal API and shader validation are required. The generated
[coverage map](shaders/shader-checklist.md) records bounded implementation
separately from acceptance.

Remaining work includes general addressing and
resource descriptors, shared memory, atomics, images, barriers/cache visibility,
graphics interfaces, composition with arithmetic/control flow and independent
acceptance. The nine batches reached 464/509. The shared-counter and interpolation additions
below bring S3.5 to 469/509; independent acceptance remains open.

## Public sources

- [AMD RDNA2 ISA guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf), chapters 9 and 12.18: addressing, transfer widths and half-register behavior.
- [AMD machine-readable ISA](https://gpuopen.com/machine-readable-isa/): pinned RDNA2 instruction identities/fields in the repository inventory.
- [LLVM AMDGPU documentation](https://llvm.org/docs/AMDGPUUsage.html): gfx1030 assembler cross-checks and wait-counter context.

- [LLVM DS lowering](https://github.com/llvm/llvm-project/blob/llvmorg-18.1.8/llvm/lib/Target/AMDGPU/DSInstructions.td): ordinary finite F32/F64 min/max ordering and single-source operand mapping, cross-checked with native LLVM output. This does not settle RDNA2 special-value behavior.


## Point-sampled fixed images

The eighth batch defines a separate 24-word frame for fifty 1D sampling
encodings. Words 0–15 are an immutable, sixteen-texel R32_FLOAT input image
(`s[0:7]`); words 16–23 are a separate eight-texel R32_FLOAT output image
(`s[8:15]`). The fixed sampler (`s[16:19]`) uses normalized coordinates,
nearest filtering, clamp-to-edge addressing, one mip and LESS_EQUAL depth
comparison where requested. Each logical lane owns its images. Input texels
must be positive normal F32 values; immutable compiled metadata checks every
logical frame before native dispatch. Output cells may initially contain any bits.

Sample address operands must be initialized, statically known VGPR words.
Coordinates are exact texel centers `(2*n+1)/32`, for `n` in 0–15. Offset forms
admit the signed six-bit S offset with all other fields zero, including offsets
that clamp to either edge. A comparison reference must be positive normal F32;
the result is F32 one when `reference <= texel`, otherwise F32 zero. All bias,
explicit LOD, clamp and derivative words must be positive zero. G16 still
consumes separate horizontal and vertical gradient words in 1D; only zero in
each full word is admitted. CD forms use the same admitted zero-gradient result;
this does not implement or validate general CD derivative modes.

Plain vector moves can initialize operands and copy results. Samples require
VM completion before their destination is read or overwritten. The existing
`IMAGE_STORE_MIP` identity writes results to the separate output descriptor at
an integer coordinate 0–7 and mip zero, with VS completion required before the
next image operation or termination. Operand/result overlap is supported by
capturing all addresses before marking the destination pending. Source-image
stores, general descriptors, other instruction families and graphics shaders
reject; no branch can hide an unsupported instruction.

For this restricted point-sampling contract, the compiler lowers sampling to
Metal buffer reads and comparisons, preserving the whole frame. It does not
bind a native Metal texture or sampler. Dynamic coordinates, general filtering,
nonzero gradients/LOD, special floating values and texture-binding integration
remain separate work; fifty encoding identities do not imply fifty complete
sampler implementations.

Operand layout evidence comes from the public [AMD RDNA2 ISA guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf)
and LLVM's [image intrinsic profiles](https://github.com/llvm/llvm-project/blob/main/llvm/include/llvm/IR/IntrinsicsAMDGPU.td)
and [G16 image code-generation tests](https://github.com/llvm/llvm-project/blob/main/llvm/test/CodeGen/AMDGPU/llvm.amdgcn.image.sample.g16.ll).
The implementation is original; those sources establish instruction layouts,
not evidence of Xbox execution.


The comparison equation is an explicit synthetic sampler contract, consistent
with [Microsoft SampleCmp](https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/dx-graphics-hlsl-to-samplecmp)
and the [Khronos comparison definition](https://docs.vulkan.org/spec/latest/chapters/samplers.html#VkCompareOp).
The precise bridge from real AMD sampler descriptor bits to this equation
remains unverified. No hardware sampler descriptors are parsed by this path.

## Gather and packed-image extension

The ninth batch adds 24 GATHER4 forms, the five remaining CD/G16 sample
forms and five ordinary packed-image transfers. Together with the sixteen
forms below, it adds fifty bounded implementations. Local execution evidence
is recorded in the [checkpoint](testing/local-graphics-checkpoint.md#stage-35-ninth-fifty-memory-forms); independent acceptance remains open.

Gather uses a fixed 4×4 readonly R32_FLOAT image in words 0–15 of the existing
24-word frame and the separate eight-cell output image. Coordinates are exact
interior texel boundaries (one quarter, one half or three quarters); optional
signed six-bit X/Y offsets apply before clamp-to-edge addressing. The four
results occupy consecutive VGPRs and all require VM completion. Bias, LOD and
clamp operands are positive zero; comparison uses the existing synthetic
LESS_EQUAL contract. General filtering and real sampler descriptors remain open.

The gather order is lower-left, lower-right, upper-right, upper-left, where
increasing texture Y points down. This is specified by Microsoft's
[gather4 instruction](https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/gather4--sm5---asm-)
and corroborated by the public AMD RDNA3 guide. Applying it to RDNA2 is an
explicit cross-specification inference, not Xbox or AMD hardware validation.

The ordinary PCK load/store extension is restricted to one 32-bit component,
so it bypasses conversion without requiring narrow-component packing rules.
The optional mip is zero. The separate BY2/BY4, PCK2/PCK4, packed horizontal
gather and MSAA forms remain unsupported: the matching AMD XML establishes
their identities and broad descriptions but does not settle all address,
packing and result-order details. Generic 128-bit operand metadata is not
evidence of the actual number of data words returned.

## Control and thread-ID extension

The other sixteen forms comprise three floating image atomics, two
DS ADDTID transfers and eleven cache, wait and pipeline-control identities.
Their execution remains limited to the contracts below.

The control contract is limited to static straight-line compute programs with
immutable translated code and scalar inputs, exclusively owned mutable memory,
no concurrent external writers, no shared aliases and no timing observations.
Unsupported producers and resource contracts reject. Hardware-specific cache
and prefetch effects can be eliminated only under these conditions; the
operation remains explicit in the translated instruction record. This does
not implement guest hardware cache topology or native prefetch policy.

All four data-cache invalidations require prior transfers to be complete.
Scalar GL1/DCACHE invalidation creates a destinationless LGKM completion event;
only LGKM-zero can complete it. The gfx1030 MUBUF GL0/GL1 invalidations do not
receive an invented VM/VS event: LLVM's post-instruction event update excludes
these instructions, and the available AMD ACK description does not establish
its software-visible counter. That hardware ACK mapping remains unknown.

The dedicated EXP-zero wait is admitted only with no export/GDS producer;
it does not complete memory operations. Dependency and VALU-cache controls
preserve all pending memory state. Instruction-cache invalidation relies on
immutable translated code. Prefetch modes 1–3 are recorded; reserved modes reject.

Evidence for scalar invalidation and MUBUF exclusions comes from LLVM 20.1.8
[wait-event tracking](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Target/AMDGPU/SIInsertWaitcnts.cpp)
and [scalar instruction definitions](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Target/AMDGPU/SMInstructions.td).
These are specification cross-checks, not copied implementation code.

The ADDTID contract uses separate 264-word frames: a private 1,024-byte local
allocation followed by eight preserved words. Synthetic M0 is zero, and the
address is the unsigned instruction offset plus four times the logical lane
number modulo the configured guest wave size. The complete aligned access
must fit for every lane in that wave. This makes thread-ID arithmetic testable
without claiming ordinary shared LDS or cross-lane communication. Launches
are capped at 128 logical lanes. This path admits plain vector moves, ADDTID
transfers and either supported LGKM-zero wait. Other control instructions,
general M0 and LDS-base state remain unsupported.

Floating image compare-swap/min/max interpret captured 32-bit words as F32
within the fixed private image allocation. Source, comparison and memory
operands must be finite normal nonzero values; both signs are supported.
Compare-swap consumes replacement followed by comparison, and GLC requests
the old value. The numerical preflight follows preceding moves and image
transfers before checking each operation. Raw R32 loads/stores preserve bits.
Real AMD descriptor-format mapping and exceptional-value behavior remain open.

Controls require an admitted private-memory instruction to establish their
binding contract. They are not admitted in the separate sampled/gather path.
General barriers, external visibility, shared-address atomics and arbitrary
composition remain unsupported.

The [remaining-form inventory](shaders/memory-final-forms.md) records current
unimplemented forms. Encoding counts are not counts of remaining engineering
tasks or a game-compatibility estimate.


## Shared LDS counter contract

The dedicated `compile_shared_memory` and `run_compiled_shared_memory` interfaces
use a separate shared allocation contract. Each 128-word frame contains 64 lane
inputs, sixteen shared 32-bit counters and 48 preserved words. The final frame
contains lane v3 outputs, final counters and the unchanged tail. One Metal
threadgroup executes two complete guest Wave32 waves plus two helper SIMD groups.
All 128 physical threads participate in initialization, guest barriers and final
export barriers. The backend must verify native SIMD32 and a supported width of
128 before dispatch. Partial frames and other guest workgroup sizes reject.

M0 is fixed at zero. APPEND/CONSUME access aligned byte offsets 0–60 in the
shared counter allocation. A wave performs one atomic update by 32, then
broadcasts the same pre-operation value to all its lanes. Wave order is
unspecified. Input admission conservatively excludes overflow and underflow
across every possible interleaving. The initial v2 is guest lane index and v3
is the lane input; other registers require initialization.

LGKM-zero makes a pending result available. Unrelated counter waits do not.
A second operation, barrier or termination while a result is pending rejects.
S_BARRIER occurs at its original phase and synchronizes both guest waves;
it does not stand in for a memory-completion wait. The current contract admits
only straight-line full-wave programs and excludes GDS, dynamic EXEC, Wave64,
early wave exit and composition with the private memory paths.

The [final-forms research inventory](shaders/memory-final-forms.md) records the
remaining architecture and evidence gaps separately from this implementation.


## GWS virtual-wave contract

`compile_gws` accepts three independently decoded, straight-line gfx1030
Wave32 streams and a budget of 1–4096 executed instructions. The dedicated
`NativeCompute::run_compiled_gws` entry point executes the streams on Metal.
One GPU invocation interprets the virtual waves; the host supplies inputs and
parses diagnostics, without computing guest results. This is an isolated
synthetic synchronization domain, separate from the shared-LDS dispatch ABI.

Each stream has 32 lanes with per-lane VGPR values, with v2 initially containing the lane index
and v3 containing caller input. Plain vector MOV, the six GWS operations,
canonical zero waits and END are admitted. Registers are compacted before MSL
emission. Each stream is limited to 256 instructions and 2048 bytes. Branches,
EXEC changes, external GDS users and general guest memory accesses are excluded.

Resource 0 is a semaphore and resource 1 a generation barrier, with synthetic
GDS base zero. INIT accepts zero/one for the semaphore and one for the barrier;
bulk release accepts zero through three and barrier reload requires one.
Data operands are captured from lane zero, once per wave. At most two streams
may participate in barriers. Counter arithmetic is bounded at 1024, with
out-of-domain values reported as errors rather than wrapped.

Semaphore acquisitions block until a credit is available. V releases one
credit, bulk release adds its captured count, and RELEASE_ALL wakes the
currently queued acquisitions. An empty queue with positive credits rejects:
AMD's pseudocode and prose do not establish one consistent behavior there.
Barrier arrivals capture the current generation; the arrival that observes
counter zero toggles the generation, reloads one and releases its generation.
Wakeup readiness is latched separately from completion acknowledgement.

Every resource operation must be followed by LGKM-zero before further guest
work; unrelated zero waits may intervene but cannot acknowledge it. Reissuing,
ending or moving data with an outstanding request rejects. INIT cannot reset a
resource while any wave has an outstanding request on that resource, including a completed but
unacknowledged request. Resource-mode changes are excluded.

Scheduling is deterministic round robin over runnable streams, with FIFO
semaphore wakeups. These are explicit synthetic policies, not claims about AMD
fairness. A blocked LGKM wait yields; no runnable stream reports deadlock.
Budget exhaustion, invalid values and invalid resource state are distinct
errors. Reports retain partial lane data, PCs, outstanding/ready/ended flags,
resource counters, generation flags and queue/wakeup totals. Steps include a
faulting instruction attempt; its PC remains at the faulting instruction.

The private buffer ABI contains 160 words: 96 lane words, status and step count,
two seven-word resource records, three four-word wave records, then zero
padding. Compiled metadata is immutable and readback validates lengths, state
relationships and successful completion. This implementation does not provide
general GPU-wide synchronization or a guest shared-data memory-ordering model.


## Global ADDTID wave frames

`compile_global_addtid` accepts straight-line GLOBAL_LOAD_DWORD_ADDTID and
GLOBAL_STORE_DWORD_ADDTID programs, plain MOV, zero waits and END. The dedicated
native wrapper validates immutable compiled metadata and 1–32 complete frames.
Guest Wave32 and Wave64 are selected at compilation; native SIMD width does not
define guest lane identity.

Each 1152-word frame is one isolated guest-wave allocation: words 0–1023 are
global memory, words 1024–1087 hold v3 input/output (only the first W are active),
and words 1088–1151 are preserved. The synthetic binding supplies uniform
s[0:1]=2048, a byte offset in the mapped allocation. v2 is the guest lane index,
v3 is caller input, and other VGPRs require initialization. Separate frames do
not claim shared global memory between guest waves.

AMD RDNA2 §12.18.3 specifies scalar base + signed 12-bit byte offset + 4*TID.
The adapter admits offsets divisible by 4W, which keeps every access in the
issuing lane's residue class modulo W. Bounds restrict accesses to the 1024-word
memory region. Wave32 admits plane offsets −2048…1920 and Wave64
−2048…1792. Other ISA-valid offsets and scalar bases are excluded by this ABI.
LDS redirection, noncanonical/cache fields, branches, EXEC changes, atomics and
external writers are excluded. With LDS=0, M0 does not contribute to addressing.

The native grid has 1152 invocations per frame; only the first W execute guest
work. Each active lane initializes all frame words in its own residue class
before executing its stream. Since subsequent accesses retain that residue,
initialization cannot race another lane's stores. This deliberately simple
dispatch policy has inactive invocations and is not a performance claim.

Loads capture memory and create pending VM destinations. Pending values cannot
be read or overwritten before VM-zero. Stores capture a ready source and require
all VM loads drained; subsequent memory operations require VS-zero. LGKM/EXP
waits release neither class. END requires both classes drained. Whole-buffer
readback retains untouched memory, the inactive Wave32 output half and sentinels.
Each program requires at least one ADDTID operation and explicit END, with a
256-instruction / 2048-byte limit. General global aliasing/coherence and actual
Xbox resource binding remain outside this contract.


## Explicit parameter-LDS interpolation

`compile_parameter_interpolation` provides a dedicated synthetic parameter
interface for both MOV_F32 encodings and P1LL/P1LV/P2_F16. An immutable
`ParameterLds` binding supplies P0, P10 and P20 words for attr0.xyzw. Each lane
receives I, J, seed and extra words in v0–v3; v0/v1 are read-only. Four configured
readback registers expose intermediate results as well as completed stages.
This compute entry point does not generate triangle parameters or replace the
renderer's rasterization and primitive-linkage work.

The compiled lane count is 32–512, in complete guest Wave32 populations. The
private buffer has twelve parameter words followed by four words per lane;
outputs preserve the parameter prefix and replace each lane record with its
selected readback registers. The Metal wrapper validates every lane, uploads
only original inputs, executes the arithmetic on the GPU and validates readback
shape/prefix. Host admission calculations are never uploaded as answers.

MOV selects raw P10/P20/P0 words with selectors 0/1/2. The two encodings have
identical word-copy semantics. P1LL multiplies the selected P10 half by the
coordinate and adds the selected P0 half; P1LV instead takes its packed addend
from explicit SRC2. P2 adds a full-width FP32 SRC2 to the selected P20-half
product, writes the low destination half and preserves the previous upper half.
All sources are captured before aliased writes. Nonadjacent stages and separate
P1 readback are admitted. Parameter-half selection is independent of destination
half selection; destination-high writes are excluded initially.

P1LL requires the synthetic Banks32 profile. P1LV is conservatively restricted
to Banks16; AMD describes it as intended for that mode, not as universally
forbidden in Banks32. These profiles do not describe physical Apple GPU banks.
Programs admit plain MOV, these five interpolation forms and final END, up to
256 instructions / 2048 bytes. Other attributes, modifiers, extensions,
branches, uninitialized sources and uninitialized preserved halves reject.

### Exact numerical domain

Only consumed arithmetic inputs are restricted. Selected half coefficients and
P1LV's selected SRC2 half must equal k/8 with 1≤|k|≤32. Coordinates must equal
m/16 with 1≤m≤15. P2's full-width SRC2 must equal N/128 with 1≤|N|≤1024.
Arithmetic results must be nonzero. Raw MOV payloads and untouched halves may
contain arbitrary bits.

Products have numerator magnitude at most 480 over 128. P1 sums are bounded by
992/128 and P2 sums by 1504/128. Every nonzero value requires at most eleven
significant binary digits and is at least 1/128 in magnitude: it is normal and
exactly representable in binary16 and binary32. Separate or fused operations
and different rounding directions therefore agree inside this domain. Integer
bit decoding and register propagation establish admission for every lane,
including aliases and preserved halves. General rounding, exceptional arithmetic,
physical LDS layout, rasterizer input generation and Xbox binding remain open.


## Single-active-lane ordered counter

`compile_ordered_count` and `NativeCompute::run_ordered_count` expose a separate
three-wave ordered domain. Each virtual Wave32 has fixed EXEC=1: only lane zero
is active and only that lane's ordered return is observable. This restriction
is deliberate. AMD's count/return descriptions and LLVM's GFX10 lane treatment
do not establish the same unrestricted behavior; source count one, one active
lane and a one-dword return agree across the inspected descriptions.

Synthetic launch metadata supplies compute launch IDs 0, 1 and 2, pipeline 1,
and M0 with address zero and the corresponding wave ID. Each stream has exactly
one request with offset 0x0300: add, counter zero, one dword, release and done.
Source constant propagation must establish count one. The native kernel receives
only a runtime initial counter, bounded at UINT32_MAX−3, then executes original
decoded streams on GPU. It queues requests arriving early and grants strictly by
launch ID, independently of request arrival or native thread order.

LGKM tracks destination readiness; EXP retains the source register. Each wait
clears only its own obligation. Pending destination reads/overwrites and locked
source overwrites reject; an alias must satisfy both obligations before overwrite.
Independent MOVs may execute while a request is pending. VM/VS waits release
neither obligation. END requires both cleared. All other memory, branches,
EXEC/M0 changes, repeated requests, nonfinal ownership and other lane results are
excluded. Streams are limited to 256 instructions / 2048 bytes and the scheduler
to 1–4096 executed instructions.

A single native invocation owns the isolated domain. Granting captures the old
counter, adds one, writes the guest destination and records the lane-zero return.
Grants are attached to a successful issue and consume no extra step; completion
acknowledgement does not delay release to the next launch ID. Reports distinguish
completion, deadlock, budget exhaustion and invalid state. The 32-word transport
contains three scalar returns, final counter, status/step count, launch/arrival
masks and order, PCs, LGKM/EXP/ended masks, cumulative early-queue events and zero
reserved words. Invalid input/native/readback errors remain distinct from runtime
errors carrying partial diagnostics.

This establishes an isolated synthetic ordered-counter subset, not full GDS
integration or all-lane return behavior. Old-value returns follow the documented
returning atomic-add interpretation; no AMD/Xbox hardware equivalence is claimed.


## Bounded BVH box queries

The [FP32 box contract](shaders/bvh.md) adds both RDNA2 BVH pointer encodings
through a dedicated native compute entry point. The GPU fetches raw node bytes,
intersects four boxes and sorts returned child pointers. Exact-domain admission,
a canonical descriptor and private arena bounds exclude unresolved numerical
and hardware-boundary behavior. This is one query per program, not a tree
traversal or general ray-tracing implementation. See the
[remaining inventory](shaders/memory-final-forms.md) for the 24 unsupported forms.
