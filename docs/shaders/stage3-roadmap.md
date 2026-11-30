# Stage 3 shader roadmap and remaining effort

Reviewed 28 November 2026 against the generated [instruction checklist](shader-checklist.md)
and [validated checkpoints](../testing/stage3-control-memory-opening.md).
All six stages remain open. The inventory covers desktop gfx1030, not a proven
Xbox shader ISA or launch ABI. Decoding is not full semantic acceptance. The latest
[arithmetic checkpoint](../testing/local-graphics-checkpoint.md#stage-31-increment-xor-add-byte-average-and-masked-differences)
records the bounded XAD/LERP/MSAD validation separately. The subsequent
[MAD16 checkpoint](../testing/local-graphics-checkpoint.md#stage-31-increment-mixed-width-multiply-add)
adds the signed and unsigned low-halfword multiply-add forms with explicit
source and modifier restrictions.

The counts include the validated bounded MAD_U32_U16/MAD_I32_I16 pair.
Position-specific inline constants expand these existing forms without increasing
the decoded count. Full32 shared literals now retain low16 multiplicands and a
full32 accumulator, including negative literals emitted by LLVM. This extension
awaits independent acceptance; modifiers remain open.

The subsequent signed-subtraction increment adds bounded `V_SUB_NC_I32`
(opcode 886). Signed saturation is now implemented and awaits independent review;
broader modifiers remain open. See the
[signed-subtraction checkpoint](../testing/local-graphics-checkpoint.md#stage-31-increment-signed-subtraction-without-carry).

The signed-addition and byte-permutation increment adds two bounded forms.
Local native compute and graphics checks passed; independent acceptance remains
pending. See the [word-arithmetic checkpoint](../testing/local-graphics-checkpoint.md#stage-31-increment-signed-addition-and-byte-permutation).

The VOP3 encoding of `V_MOV_B32` now reuses the existing bit-preserving move
operation. Its canonical IR/display uses the existing move spelling while byte
lengths retain the actual encoding. Modifier forms and independent acceptance
remain open. Graphics retains the existing restrictions on non-finite immediate
values and direct scalar uniforms without validation metadata. See the
[move checkpoint](../testing/local-graphics-checkpoint.md#stage-31-increment-vop3-bit-preserving-move).

The byte-alignment increment adds `V_ALIGNBYTE_B32` with bounded sources and
five-bit count semantics in compute and integer graphics. Local native readbacks
and mutation detection passed; independent acceptance remains pending. See the
[byte-alignment checkpoint](../testing/local-graphics-checkpoint.md#stage-31-increment-byte-alignment).

The VOP3 FP32 add/multiply increment adds two VGPR-only encoding subsets using
the existing numerical contracts. Native compute and varying-color graphics
checks passed; modifiers, broader source modes and independent acceptance remain
open. See the [FP32 encoding checkpoint](../testing/local-graphics-checkpoint.md#stage-31-increment-vop3-fp32-addition-and-multiplication).

The packed integer binary batch adds twelve VOP3P forms with default half
selection and VGPR sources. Native compute/graphics and cross-half-corruption
mutation checks passed. Other operand modes and independent acceptance remain
open. See the [packed arithmetic checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-packed-integer-binary-arithmetic).

The latest [halfword ternary and integer packing batch](../testing/local-graphics-checkpoint.md#stage-31-batch-halfword-ternaries-and-integer-packing)
adds ten VGPR-only arithmetic forms with native compute/graphics evidence.
Broader modes and independent acceptance remain open.

The [FP32 rounding and signed-nibble conversion batch](../testing/local-graphics-checkpoint.md#stage-31-batch-fp32-rounding-and-signed-nibble-conversion)
adds ten encoding forms under an explicit fixed numerical contract. Native
bit-exact readbacks passed; guest MODE changes and independent acceptance remain open.

The first [bounded comparison batch](vector-compare.md#current-contract-fifty-additional-comparison-forms)
added fifty forms: 22 VOPC and 28 VOP3, bringing masks/comparisons to 62/419
(357 remaining) and the inventory total to 575/1465 (890 remaining).
These are implementation counts, not GPU acceptance counts. The 22 new VOPC
forms retain the full existing SRC0 domain; only the 28 VOP3 forms require
VGPR sources and default modifiers. Known EXEC and the existing Wave32
partial-wave or explicit complete-Wave64 launch contract apply. Wave64 rejects
VCC source selectors 106/107 for new and legacy comparisons, including
unreachable code and empty EXEC. Only six ordered F32 e32 predicates
are added; denormals are preserved under a fixed synthetic mode. Broader
operands, numerical modes and independent acceptance remain open. Local Apple
M4 Max readbacks and LLVM encoding checks passed; see the
[batch checkpoint](../testing/local-graphics-checkpoint.md#stage-33-first-fifty-comparison-forms).

The next fifty bounded comparison forms passed local CPU, LLVM and native Metal
checks; independent acceptance remains pending. Added forms: e32 F32 opcodes 0 and 7–15 (10), e64 F32
0–15 (16), e32 F16 200–207 and 232–239 (16), and e64 F16 200–206 and
239 (8). S3.3 rises from 62 to 112/419 (307 remaining); overall coverage
rises from 575 to 625/1465 (840 remaining). These are implementation counts,
not acceptance results. See the [floating comparison checkpoint](../testing/local-graphics-checkpoint.md#stage-33-second-fifty-comparison-forms).

E32 F32 retains the existing scalar/inline/literal source domain. E32 F16
requires VGPR sources only. All e64 comparisons require two plain VGPR sources,
VCC destination 106, zero flags/modifiers/reserved fields and unused SRC2=128.
F16 compares low16 bits and ignores upper bits. At that checkpoint, F16 e64 opcodes 207 and
232–238 were unsupported (included in the current batch below); broader modifiers and SGPR destinations are future
work. This is a local synthetic gfx1030 contract, not Xbox verification.

## Earlier batch: wide comparisons and scalar masks

The current batch adds exactly 100 forms: 78 comparisons (eight remaining
e64 F16 predicates, six CLASS forms, 32 I64/U64 forms and 32 F64 forms) and
22 SOP1 WQM/SAVEEXEC forms. See the
[current contract](vector-compare.md#current-contract-wide-comparisons-and-scalar-masks)
for exact opcodes and operand limits. New comparisons are VGPR-only; 64-bit
VGPR pairs may start at odd indices through 254, while scalar pairs must be
even-aligned through 104. CLASS_F64 uses one data pair and one word mask.
F64 uses integer bits, with no Metal double requirement.

SAVEEXEC64 is Wave64-only, SAVEEXEC32 Wave32-only; both WQM widths support
both wave modes. Scalar sources must be compiler-known normal SGPRs 0–105,
with destinations 8–105. Source capture precedes aliased writes; SAVEEXEC
saves old EXEC and tests new EXEC for SCC, while WQM preserves EXEC.
Runtime branch regions, graphics and dynamic EXEC remain outside this batch.

S3.3 moves from 112 to 212/419 (207 remaining), and total implementation
coverage from 625 to 725/1465 (740 remaining). Missing VOPC forms fall from
130 to 95, VOP3 from 139 to 96 and SOP1 from 28 to 6. CPU, LLVM and native
Metal checks passed; independent acceptance remains pending. The [batch checkpoint](../testing/local-graphics-checkpoint.md#stage-33-wide-comparisons-and-scalar-masks)
records evidence separately from these implementation counts.

## EXEC-writing comparison increment

Fifty CMPX forms add bounded runtime EXEC to compute: F32 predicates,
I32 predicates and CLASS_F32 in both encodings. See the
[current contract](vector-compare.md#current-contract-exec-writing-comparisons).
S3.3 reaches 262/419 (157 remaining), overall 775/1465 (690 remaining).
General dynamic EXEC consumers and reconvergence remain open. Local verification
is recorded separately in the checkpoint; independent acceptance remains pending.

## Half-precision and unsigned EXEC comparison increment

Fifty more CMPX forms add all U32 and F16 predicates and CLASS_F16 in both
encodings, using the existing bounded runtime EXEC contract. S3.3 reaches
312/419 (107 remaining); overall coverage is 825/1465 (640 remaining).
See the [current contract](vector-compare.md#current-contract-half-precision-and-unsigned-exec-comparisons).
Independent acceptance and broader operand/control-flow support remain open.

## Wide EXEC comparison increment

Fifty forms add F64/I64 CMPX predicates and CLASS_F64, each in both encodings.
S3.3 reaches 362/419 (57 remaining); overall coverage reaches 875/1465
(590 remaining). This extends the bounded compute contract to VGPR pairs,
including odd starts, overlaps and a single-word CLASS mask. See the
[current contract](vector-compare.md#current-contract-wide-exec-comparisons).
Local validation and independent acceptance are recorded separately.

## Whole-stage map

The [final carry/borrow batch](vector-compare.md#current-contract-final-carry-and-borrow-forms)
closes the seven remaining encoding gaps. S3.3 is 419/419 decoded under bounded
contracts; broader operands, dynamic masks, graphics and independent acceptance
still keep the stage open. Inventory coverage is 1332/1465, with 133 missing.

| Stage | Decoded / inventoried | Undecoded | Remaining work | Relative effort |
| --- | ---: | ---: | --- | --- |
| S3.1 Arithmetic | 480 / 480 | 0 | Broader source/modifier and numerical modes; independent acceptance | XL |
| S3.2 Control flow | 8 / 24 | 16 | Compute loops, calls/returns, divergence, debug/trap/halt and termination protocols | L–XL |
| S3.3 Masks and comparisons | 419 / 419 | 0 | Broader operands, dynamic mask consumers, graphics, reconvergence and independent acceptance | XL |
| S3.4 Wave and lane | 11 / 11 | 0 | Broader operands, dynamic masks, partial populations, graphics/helper lanes and disputed semantics | L–XL |
| S3.5 Memory and interfaces | 414 / 509 | 95 | Address spaces, descriptors, LDS, atomics, images, ordering and stage interfaces | XL |
| S3.6 Numerical correctness | Cross-cutting | Not a separate instruction bucket | Rounding, special values, denormals, precision and differential tests | L–XL |
| State operations awaiting assignment | 0 / 22 | 22 | Classify ownership, define state/runtime contracts and implement | Uncertain |
| Inventory total | 1332 / 1465 | 133 | Includes the state bucket; excludes a second count for S3.6 | Not additive |

Effort bands are planning judgments, not measured completion percentages or
calendar promises. **L** means several substantial implementation-and-validation
increments; **XL** includes architectural work plus broad family expansion.
Full S3 is a months-scale engineering program, with low confidence in a fixed
finish date. A narrow operand addition can be much smaller than its parent stage.
Unresolved public semantics may block acceptance regardless of implementation speed.
Stages share prerequisites, so their effort must not be summed as independent tasks.

## Work breakdown

| Stage | Remaining work packages | Acceptance required |
| --- | --- | --- |
| S3.1 | Legal source/literal/modifier variants; numerical modes; wider stage and mask integration; independent acceptance | Independent exact or tolerance-defined results, encoding checks and native readback per admitted contract |
| S3.2 | Proven compute loops/live-out joins; two subvector-loop forms; four code-address/call forms; four debug predicates; four trap/halt forms; two specialized termination forms; dynamic divergence/reconvergence | Target boundaries, capture/alias behavior, bounded execution, explicit runtime events and memory interactions |
| S3.3 | Broader comparison and scalar/vector mask operands; dynamic consumers; inactive-lane retention; nested divergence and reconvergence | Both mask halves, aliasing, empty/full/sparse masks, nested regions and cross-stage behavior |
| S3.4 | Special-register sources/selectors; broader runtime operand consumers; broader row-permutation operands; LDS-direct reads; dynamic EXEC; partial Wave64/shared VGPRs; graphics/helper lanes; masked rotation and inactive PERMLANE research | Independent lane membership and snapshots; no Metal SIMD-width assumptions; native boundary/negative cases and integrated review |
| S3.5 | MUBUF/MTBUF/SMEM descriptors/addressing; GLOBAL/FLAT/SCRATCH address spaces; LDS and atomics; MIMG sampling/stores/atomics; EXP/interpolation linkage; waits/barriers/cache visibility | Bounds, alignment, aliasing, pending-event ownership, synchronization scopes and stage-specific output |
| S3.6 | FP16/32/64 behavior where applicable; rounding/conversions; NaNs/infinities/signed zero; denormal handling; fused operations; transcendental accuracy; differential and mutation testing | Explicit numerical contract per operation; exact bits or justified bounds, with unsupported cases identified |
| State assignment | Audit the 22 provisional state forms and assign each to shader execution or runtime ownership | Explicit behavior and acceptance owner; no silent no-op substitutes |

These packages organize the work; they are not an exhaustive list of every
operand combination. The generated checklist retains every inventoried form.
The [control/wave/memory scope](control-wave-memory.md) lists the16 undecoded
control-flow forms and unresolved wave-operation semantics explicitly.

## What drives the workload

The 533 undecoded forms share implementation prerequisites. Shared
semantics and representations can cover many variants, but their encoding and
boundary tests still need evidence.

- Arithmetic: all 480 inventoried forms now have bounded implementations.
  MULLIT_F32 and CVT_PK_U8_F32 close the encoding gap under fixed numerical
  controls. Broader operands, modifiers, guest numerical modes, stage coverage
  and independent acceptance remain open. See the
  [final arithmetic contracts](../research/remaining-arithmetic.md).
- Masks/comparisons: all 419 encoding identities now have bounded implementations.
  Broader operands, runtime mask consumers, graphics and reconvergence remain
  architectural work; independent acceptance is still pending.
- Memory/interfaces: 120 memory DS, 54 FLAT, 57 GLOBAL, 22 SCRATCH, 14 SMEM and
  16 MTBUF forms are absent, plus 69 MUBUF, 128 MIMG and one interpolation form.
  Transfer widths can share code; atomics, address spaces and barriers need
  distinct execution contracts.
- Numerical policy must accompany floating-point expansion. Some behavior may
  need software emulation if Metal does not supply the required semantics.

## Dependencies and execution order

```mermaid
flowchart TD
    A["S3.1 Arithmetic expansion"] --> N["S3.6 Numerical validation"]
    C["S3.3 Masks and comparisons"] --> W["S3.4 Wave/lane closure"]
    M["S3.5 Memory and stage contracts"] --> W
    W --> F["S3.2 Broader control flow"]
    C --> F
    M --> F
    A --> I["Integrated shader acceptance"]
    N --> I
    W --> I
    F --> I
    M --> I
    S["State-operation ownership"] --> I
```

The latest requested execution priority is S3.1 arithmetic expansion, superseding
the earlier wave/lane-first sequence. Required S3.3/S3.5 prerequisites and the
remaining S3.4 work stay open; the dependency graph does not prescribe a fixed
implementation order. Numerical validation accompanies each increment rather
than waiting until every instruction is implemented.

## Current S3.4 checkpoint

Implemented bounded compute support includes all 11 instruction identities,
explicit complete-wave Wave64, separate 32-lane DS routing, source snapshots,
selected-lane writes and inline/literal WRITELANE data. The latest constant-data
increment passed 762 native dispatches, including 132 new cases, with mutation
sensitivity verified. These are synthetic tests, not commercial-game coverage.

The subsequent full-wave runtime WRITELANE increment supports captured SGPR
selectors while constant selectors retain the partial-Wave32 contract. Its
combined native suite passed 810 dispatches, including 48 new cases. Validation
checks data/selector snapshots, per-wave values, replay contexts, EXEC-independent
writes and preservation of every other destination lane. See the checkpoint for
actual test results. Special-register operands and the other architectural gaps
listed above remain open.

Packed signed and unsigned multiply-add now also lower to compute and integer
graphics for default VGPR half selections, without clamp or negation. Local
known-answer readbacks passed; independent acceptance remains pending.

The six packed integer dot-product forms also have local compute and graphics
readback evidence for default VGPR sources and wrapping accumulation. Saturation
and other operand/modifier modes remain open, as does independent acceptance.

Ten low-half integer arithmetic forms now preserve the destination high half in
compute and graphics. This bounded VGPR-only subset has local readback evidence;
other operand/modifier modes and independent acceptance remain open.

Signed low-half add/subtract and all four byte-to-FP32 positions in VOP1 and
VOP3 now have local native readback evidence. Conversion tests cover every byte
value; scalar/literal inputs, modifiers and independent acceptance remain open.

## S3.5 first fifty memory forms

The [bounded byte-memory contract](../shader-memory.md) adds 22 GLOBAL,
22 FLAT and six SCRATCH loads. S3.5 is **64/509 implemented forms**, with
**445 remaining**. Full addressing, descriptors, atomics, images, LDS,
ordering scopes, graphics interfaces and composition remain open. These are
bounded implementation counts; independent acceptance is pending.

## S3.5 second fifty memory forms

The [bounded memory contract](../shader-memory.md#integer-atomic-forms) now
includes all 22 SCRATCH transfers and 34 integer GLOBAL/FLAT atomic forms.
S3.5 is **114/509 implemented forms**, with **395 remaining**. Atomic return
values and memory updates are implemented only for exclusive per-lane windows;
shared-address atomicity, broader addressing and independent acceptance remain
open. Overall inventory coverage is 1032/1465 (433 remaining).

## S3.5 third fifty memory forms

The [memory contract](../shader-memory.md#exclusive-local-memory) adds 18
64-bit integer GLOBAL/FLAT atomic forms and 32 DS local-memory forms.
S3.5 is **164/509 implemented forms**, with **345 remaining**; overall
coverage is **1082/1465** (383 remaining). DS programs use exclusive
per-lane slices and cannot mix with global/scratch programs. Shared LDS,
contended atomics, general addressing, images, descriptors, graphics and
independent acceptance remain open.

## S3.5 fourth fifty memory forms

The [expanded local-memory contract](../shader-memory.md#wide-paired-and-d16-local-memory)
adds 50 DS forms for 64-bit integer updates, compare/store, exchanges, paired
transfers and D16 reads/writes. S3.5 reaches **214/509** (295 remaining),
with **1132/1465** overall (333 remaining). These retain exclusive lane slices;
shared LDS, equal paired offsets, general addressing, images, graphics and
independent acceptance remain open.

## S3.5 fifth fifty memory forms

This batch adds 50 MUBUF forms: eight matching UINT32 formatted transfers,
sixteen additional byte/multiword/D16 transfers and twenty-six integer atomics.
S3.5 reaches **264/509** (245 remaining), with **1182/1465** overall
(283 remaining). Fixed exclusive descriptors and known byte offsets bound this
implementation; general descriptors, other formats, shared contention and
independent acceptance remain open. See the [buffer contract](../shader-memory.md#fixed-buffer-descriptors).

## S3.5 sixth fifty memory forms

This batch adds sixteen typed-buffer forms, ten formatted D16 buffer forms,
ten wave-uniform scalar loads, twelve local-memory forms and two conditional
subtract atomics. S3.5 reaches **314/509** (195 remaining), with **1232/1465**
overall (233 remaining). Formatted D16 loads require values established by
prior zero-extending stores; general conversion remains open. Larger local
windows are exclusive per lane, and scalar readonly inputs are shared within
each wave. These bounded contracts do not close shared memory, arbitrary
resources, graphics integration or independent acceptance.

## S3.5 seventh fifty memory forms

This batch adds 32 floating-memory forms and eighteen fixed 1D image forms.
S3.5 reaches **364/509** (145 remaining), with **1282/1465** overall
(183 remaining). Floating execution is restricted to finite normal nonzero
operands/results and checked before Metal dispatch. Images use exclusive
16-texel R32_UINT resources with one mip. These contracts do not settle
floating special values, general descriptors, shared atomics or graphics
integration. Independent acceptance remains pending.


## S3.5 eighth fifty memory forms

Fifty 1D sample encodings use the [fixed point-sampling contract](../shader-memory.md#point-sampled-fixed-images).
S3.5 reaches **414/509** (95 remaining), with **1332/1465** overall
(133 remaining). Coordinates are exact centers, bias/LOD/derivatives are zero,
and source texels and comparison references must be positive-normal F32.
Signed offsets, comparisons, register overlap, transfer waits and separate
output-image stores are covered. Execution uses Metal buffer reads/comparisons;
general native texture/sampler binding, dynamic coordinates, filtering, real
AMD sampler comparison-bit mapping and independent acceptance remain open.


## S3.5 shared counters and paired interpolation

S3.5 is now **469/509** (40 remaining), with **1387/1465** overall
(78 remaining). The ninth memory batch was followed by five bounded forms:
DS_APPEND, DS_CONSUME, S_BARRIER and VOP3 P1/P2 F32 interpolation. Shared
counters use a dedicated two-Wave32 workgroup ABI; e64 interpolation retains
the adjacent pixel-phase contract. See the [final-form inventory](memory-final-forms.md)
for unresolved semantics and runtime prerequisites. This does not complete S3.5,
independent semantic acceptance or Xbox compatibility.


## S3.5 final-form continuation

The latest continuation implements fourteen additional bounded forms: six GWS
operations, two GLOBAL ADDTID transfers, five explicit parameter forms and one
single-active-lane ordered-count form. S3.5 reaches **483/509** (26 remaining),
with **1401/1465** overall. The [remaining inventory](memory-final-forms.md)
separates unresolved image/clock/exchange semantics from implemented subsets.

Native tests compare actual Metal execution against independently decoded
references and known answers. Deliberate source faults test the checks' ability
to detect incorrect behavior. Full operand coverage, rasterizer integration,
general memory ordering, independent formal acceptance and Xbox execution remain
separate work; these counts do not measure game compatibility.


## S3.5 bounded BVH continuation

Two FP32 box-query encodings bring S3.5 to **485/509** (24 remaining), with
**1403/1465** overall. The [BVH contract](bvh.md) limits numerical inputs and
resource mapping; broader ray tracing and formal acceptance remain open.
The [native LOD probe](../testing/metal-lod-probe.md) demonstrates a possible
fragment implementation route but does not add IMAGE_GET_LOD to coverage.


## S3.5 fragment LOD and realtime continuation

Two dedicated executable paths bring S3.5 to **487/509** (22 remaining), with
**1405/1465** overall. The [LOD and clock contract](lod-clock.md) defines the
integer-power affine fragment domain and a GPU-counter continuation path for
S_MEMREALTIME. S_MEMTIME remains distinct and unsupported. The remaining forms
are 19 horizontal transfers/gathers, MSAA_LOAD, conditional paired exchange and
MEMTIME. General operand/numerical support and formal acceptance remain open.
