# Execution contract: bounded vector comparisons

## Current contract: final carry and borrow forms

The final seven inventoried S3.3 forms now have bounded compute implementations:
SUB_CO_CI_U32 and SUBREV_CO_CI_U32 in e32/e64, and ADD_CO_U32, SUB_CO_U32,
SUBREV_CO_U32 in e64. S3.3 is **419/419 decoded**, with zero missing encoding
identities; overall coverage is **932/1465** (533 missing). This closes the
encoding inventory, not the whole S3.3 stage or Xbox compatibility.

Inputs are plain VGPRs, the scalar destination is fixed VCC, and EXEC must be
statically known. Carry-in forms require known VCC input (both halves in
Wave64). Forms without carry-in ignore old VCC, including unknown or runtime
values. E64 fields must be canonical: no modifiers, SRC2=VCC for carry-in and
the LLVM-emitted inline-zero selector 128 for forms without carry-in.

Subtraction wraps the 32-bit destination and produces an unsigned borrow bit.
SUBREV exchanges the two operands before both subtraction and borrow testing.
The borrow comparison widens before adding borrow-in, so UINT_MAX + 1 cannot
wrap and lose a borrow.
For SUBREV, borrow is `u64(SRC0) + borrow_in > u64(SRC1)`. The
[AMD RDNA2 guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf)
opcode-42 carry equation appears to repeat the nonreverse formula. This
interpretation follows its reversed operand description, opcode 793's explicit
borrow equation, AMD's [machine-readable ISA](https://gpuopen.com/machine-readable-isa/)
and LLVM's [reverse-operation mapping](https://llvm.googlesource.com/llvm-project/+/f09055435965fb084afb51edf09dfc4d0cfcce4f/llvm/lib/Target/AMDGPU/VOP2Instructions.td).
It is an interpretation supported by primary sources, not an AMD erratum or
hardware verification. Active lanes replace VCC bits; inactive bits are zero.
Inactive destination words, SCC and EXEC are preserved. Wave32 carry/borrow
output invalidates VCC_HI; reading it requires explicit initialization.

Runtime carry output remains readable through existing mask readers. Passing
it directly to a carry-in instruction still fails explicitly; a no-carry-in
operation may overwrite it. Partial Wave32 and complete Wave64 are supported;
arbitrary dynamic EXEC, general SGPR carry destinations, wider operand modes,
graphics and independent acceptance remain open.
See the [validation checkpoint](../testing/local-graphics-checkpoint.md#stage-33-final-carry-and-borrow-forms).

## Current contract: integer EXEC and mask completion

This batch adds 50 forms: I16/U16/U64 CMPX (40 e32/e64 forms), six
QUADMASK/WREXEC scalar forms, CNDMASK_B32 e32/e64 and ADD_CO_CI_U32 e32/e64.
S3.3 reaches 412/419 forms (7 remaining); overall coverage reaches 925/1465
(540 remaining). These count bounded implementations, not Xbox compatibility.
Independent acceptance remains pending.

Integer CMPX uses plain VGPR operands and canonical VOP3 fields. I16/U16
read only the low halfword; U64 reads consecutive words, including odd starts
and overlapping pairs. Incoming EXEC is intersected with the predicate;
VCC/SCC and inactive destinations are preserved. Existing runtime EXEC,
explicit restoration before memory, full Wave64 and partial Wave32 rules apply.

QUADMASK compresses each nonzero four-bit group to one bit and preserves EXEC.
WREXEC writes the bitwise result to both its destination and EXEC. Both update
SCC from the result. This subset requires known normal SGPR operands; B64 pairs
must be aligned. WREXEC width must match the configured wave width.

CNDMASK selects SRC1 when the incoming VCC bit is set, otherwise SRC0.
ADD_CO_CI performs unsigned wrapping addition with that bit as carry-in and
publishes the carry-out mask. Both require plain VGPR data and statically known
incoming EXEC/VCC; inactive destinations are retained and SCC is preserved.
ADD replaces VCC with active-lane carry bits; Wave32 VCC_HI becomes unknown.
Runtime carry output can be observed through existing scalar-mask readers;
chaining it into another select/add is explicitly rejected. Dynamic incoming
masks, broader source/modifier modes and graphics remain unsupported.

The seven undecoded forms are SUB_CO_CI and SUBREV_CO_CI in e32/e64, plus
ADD_CO, SUB_CO and SUBREV_CO in e64. Broader mask integration and independent
acceptance remain separate work even after those encoding gaps close.
See the [validation checkpoint](../testing/local-graphics-checkpoint.md#stage-33-integer-exec-and-mask-completion).

## Current contract: wide EXEC comparisons

This increment adds 50 CMPX forms: sixteen F64 predicates (opcodes 48–63),
eight I64 predicates (176–183), and CLASS_F64 (184), each in VOPC and VOP3.
S3.3 reaches 362/419 forms (57 remaining); overall coverage reaches 875/1465
(590 remaining). These are bounded implementation counts, not compatibility
percentages. Local CPU/LLVM checks and 692 native Metal dispatches passed;
independent acceptance remains pending. See the
[batch checkpoint](../testing/local-graphics-checkpoint.md#stage-33-wide-exec-comparisons).

Both operands use consecutive low/high VGPR words, except CLASS_F64's second
operand, which is one 32-bit classification mask. Odd pair starts are legal;
pairs may start through v254, and the CLASS mask may use v255. Missing or
pending high words fail explicitly, including constant predicates. Overlapping
pairs are captured before publishing the new EXEC mask. F64 uses integer-bit
ordering and classification in Metal, without native double arithmetic; I64
uses signed 64-bit ordering. CLASS uses only the mask's low ten bits.

The [bounded runtime EXEC contract](#current-contract-exec-writing-comparisons)
remains in force: compute only, plain VGPR sources, canonical VOP3 fields,
explicit mask restoration before memory, full Wave64 and partial Wave32.
CMPX preserves VCC/SCC and cannot reactivate inactive lanes. Wave32 EXEC_HI
requires explicit initialization before reading. Arbitrary divergence,
reconvergence, graphics and broader operands remain unsupported.

Opcode and operand evidence comes from the checked-in public AMD gfx1030
inventory and pinned [LLVM F64 CMPX definitions](https://github.com/llvm/llvm-project/blob/3ab799e5ae47f23fe8f1253079d9ccad35036c4d/llvm/lib/Target/AMDGPU/VOPCInstructions.td#L2359-L2374),
alongside the AMD detailed instruction contract linked below. The local
LLVM gate checks exact e32/e64 bytes in both wave modes.

## Current contract: half-precision and unsigned EXEC comparisons

This increment adds 50 CMPX forms: eight U32 predicates (opcodes 208–215),
sixteen F16 predicates (216–223 and 248–255), and CLASS_F16 (159), each in
VOPC and VOP3. S3.3 reaches 312/419 forms (107 remaining); overall coverage
reaches 825/1465 (640 remaining). These are bounded implementation counts,
not full operand coverage or Xbox compatibility. Local CPU/LLVM tests and 450
native Metal dispatches passed; independent acceptance remains pending. See the
[batch checkpoint](../testing/local-graphics-checkpoint.md#stage-33-half-precision-and-unsigned-exec-comparisons).

The existing [runtime EXEC contract](#current-contract-exec-writing-comparisons)
applies without broadening its operand, consumer or control-flow limits.
F16 comparisons consume the low sixteen bits of each VGPR and ignore upper
bits. CLASS_F16 classifies the low half of SRC0 against the low ten class bits
of SRC1. U32 compares the full unsigned word. Normalized predicate identities
reuse the already implemented normal-comparison lowering and independent
reference predicates. CMPX updates only EXEC, preserving VCC and SCC; it
cannot reactivate inactive lanes. Sources are captured before mask publication.

Tests distinguish signed zeros, subnormals, finite bounds, infinities, quiet and
signaling NaNs, unrelated upper-word bits, each class bit, unsigned boundaries,
and chained mask updates. Wave32 EXEC_HI remains unknown after CMPX until an
explicit write; full Wave64 and partial Wave32 use the existing launch rules.
Memory still requires restoring EXEC to a compiler-known full value. This does
not enable arbitrary divergent shaders, graphics CMPX or general reconvergence.

The detailed AMD RDNA2 §12.9 Table 61 instruction entries and §13.3.3 remain
the public specification basis; native LLVM checks both encodings in both wave
modes. The [earlier contract](#current-contract-exec-writing-comparisons) links
the primary sources and explains the summary-table inconsistencies.

## Current contract: EXEC-writing comparisons

This increment adds 50 CMPX forms: all sixteen F32 predicates (opcodes
16–31), eight I32 predicates (144–151), and CLASS_F32 (152), each in VOPC
and VOP3 encodings. S3.3 implementation coverage becomes 262/419, with
157 forms remaining; overall coverage becomes 775/1465, with 690 remaining.
These are bounded implementation counts, not full operand coverage or Xbox
compatibility measurements. Local CPU/LLVM checks and 432 native Metal
dispatches passed; independent acceptance remains pending. See the
[batch checkpoint](../testing/local-graphics-checkpoint.md#stage-33-exec-writing-comparisons).

CMPX intersects the predicate mask with incoming EXEC and participating lanes.
It writes EXEC only, preserving VCC and SCC. Repeated comparisons can narrow
the mask; they cannot reactivate an inactive lane. Ordinary CMP instructions
can consume the resulting mask and still write VCC. The compiler captures
source values before changing either mask and preserves initialized VGPR values
for inactive lanes during admitted vector operations.

Both sources must be plain VGPRs. VOP3 requires canonical destination 126,
zero modifiers and unused SRC2=128. Other source classes and numerical modes
remain unsupported. Floating comparisons use the existing integer-bit predicate
and class implementation, including signed zero, subnormals, infinities and
NaNs. CLASS uses the low ten bits of its mask operand.

Runtime EXEC is bounded to compute comparisons, basic 32-bit vector moves and
integer operations, plus explicitly supported scalar restoration. Memory accesses
require EXEC to be restored to a compiler-known full mask. DS/wave transfers,
general scalar mask arithmetic, dynamic control flow, graphics/helper lanes and
general reconvergence are outside this increment and fail explicitly.
Wave32 permits partial populations; Wave64 requires complete waves.
The public sources do not settle the stored EXEC_HI value after Wave32 CMPX:
it becomes unknown, and a read requires an explicit subsequent initialization.

Primary evidence: AMD RDNA2 ISA §12.9 Table 61 and §13.3.3
([public guide](https://docs.amd.com/api/khub/documents/Et~wpu9g~Ffl7d9q0QZ~Og/content)),
and pinned [LLVM gfx10 CMPX definitions](https://github.com/llvm/llvm-project/blob/3ab799e5ae47f23fe8f1253079d9ccad35036c4d/llvm/lib/Target/AMDGPU/VOPCInstructions.td#L416-L449).
AMD summary Tables 58/60 have misleading opcode ranges and destination wording;
the detailed entries and LLVM distinguish EXEC-only CMPX. LLVM's
[encoder](https://github.com/llvm/llvm-project/blob/3ab799e5ae47f23fe8f1253079d9ccad35036c4d/llvm/lib/Target/AMDGPU/MCTargetDesc/AMDGPUMCCodeEmitter.cpp#L783-L812)
emits destination 126 and unused SRC2=128. Restricting these fields is an
implementation choice; it does not establish that every alternative is invalid
on AMD hardware. No Xbox hardware validation is claimed.

The previous checkpoints below retain their original scope and counts.

## Current contract: wide comparisons and scalar masks

The current 100-form batch adds 78 vector comparisons and 22 SOP1 scalar mask
forms. This brings vector comparisons to 190 forms and S3.3 to 212/419
(207 remaining), from 112/419. Overall implementation coverage moves from
625 to 725/1465 (740 remaining). These counts do not establish validation or
independent acceptance. Local CPU, LLVM encoding and native Metal checks passed;
independent acceptance remains pending. See the
[batch checkpoint](../testing/local-graphics-checkpoint.md#stage-33-wide-comparisons-and-scalar-masks).

| Added comparison family | Opcodes (decimal) | Encodings | Count |
| --- | --- | --- | ---: |
| Remaining F16 predicates | 207, 232–238 | e64 | 8 |
| CLASS F16 / F32 / F64 | 143 / 136 / 168 | e32 and e64 | 6 |
| I64 / U64 predicates | 160–167 / 224–231 | e32 and e64 | 32 |
| F64 predicates | 32–47 | e32 and e64 | 32 |
| Total vector comparison additions | | | 78 |

All 78 new comparison forms require plain VGPR sources. Each 64-bit value
uses two consecutive VGPRs, low word first, with a starting index at most 254;
odd starting indices are allowed. CLASS_F64 reads SRC0 as a pair and SRC1 as
one 32-bit class-mask word, not a second pair. Existing e64 requirements remain:
VCC destination 106, zero modifiers/reserved fields and unused SRC2=128.
This restriction does not narrow the older forms' source domains below.

F64 comparison and classification operate on integer bits and require no Metal
`double`. The fixed numerical contract preserves subnormals, treats signed
zeros as equal and handles unordered NaN predicates explicitly. F16 now has
all sixteen predicates in both encodings. Existing static EXEC, source
readiness, captured-source replay and Wave32/complete-Wave64 launch rules apply.
Comparisons replace the applicable VCC mask with the predicate masked by
active/present lanes, preserving EXEC and SCC.

### Scalar mask admission and effects

The 22 SOP1 forms are WQM_B32/B64 (opcodes 9/10), ten SAVEEXEC_B64 forms
(36–43, 55, 56) and ten SAVEEXEC_B32 forms (60–69). Sources must be normal
SGPRs 0–105 and destinations normal SGPRs 8–105. A 64-bit SGPR pair must
start at an even index no greater than 104. Sources must be compiler-known;
these rules differ deliberately from the comparison VGPR-pair rules.

SAVEEXEC_B64 is admitted only in Wave64; SAVEEXEC_B32 only in Wave32.
WQM_B32 and WQM_B64 are admitted in both wave modes. Capture all source
words before aliased destination writes. SAVEEXEC writes old EXEC to the
SGPR destination, computes the new EXEC and sets SCC from that new mask.
The B32 operation uses EXEC_LO, preserves EXEC_HI and tests only its low result
for SCC. Wave32 ignores high bits for lane activity and preserves the existing
EXEC_HI scalar state, including an unknown initial value.
N1 complements the source; N2 complements old EXEC. WQM expands each nonzero
source nibble to four set bits in its destination, sets SCC from that
destination and leaves EXEC unchanged.

These additions do not admit runtime branch regions, graphics, dynamic EXEC,
V_CMPX or reconvergence. The scalar helper's ability to evaluate other wave/
width combinations does not broaden decoder/compiler admission. The
[AMD SOP1 definitions](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf)
§12.3 and [pinned metadata](../../crates/isa/data/rdna2.jsonl) supply the public
semantic and encoding references; no new hardware-validation claim is made.

## Current contract: fifty additional comparison forms

This heading is retained for existing links. The following describes the two
earlier fifty-form batches; the current section above extends their scope.

The compute subset at that checkpoint contained 112 comparison forms: the original twelve
VOPC I32/U32 relations, the first fifty in the table below and the next fifty.
Local results for the second batch are recorded below; independent acceptance
remains pending.
This section supersedes the
historical Wave32-only scope and rejection list preserved below. Implementation
coverage is separate from independent acceptance. For the first fifty only, local Apple M4 Max readbacks
passed with Metal API and shader validation enabled; see the
[batch checkpoint](../testing/local-graphics-checkpoint.md#stage-33-first-fifty-comparison-forms).

| Added encoding and type | Opcodes (decimal) | Predicates | Count |
| --- | --- | --- | ---: |
| VOPC I16 / U16 | 137–142 / 169–174 | LT, EQ, LE, GT, NE, GE | 12 |
| VOPC I32 / U32 | 128, 135 / 192, 199 | F, T | 4 |
| VOP3 I16 / U16 | 137–142 / 169–174 | LT, EQ, LE, GT, NE, GE | 12 |
| VOP3 I32 / U32 | 128–135 / 192–199 | F, LT, EQ, LE, GT, NE, GE, T | 16 |
| VOPC F32 | 1–6 | LT, EQ, LE, GT, LG, GE | 6 |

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
232–238 were unsupported (now included above); broader modifiers and SGPR destinations are future
work. This is a local synthetic gfx1030 contract, not Xbox verification.

### Admission and operands

The first batch’s 22 VOPC forms and the next batch’s e32 F32 forms inherit the full existing `vector_src0` domain:
normal SGPR selectors 0–105, VCC_LO/HI selectors 106/107, EXEC_LO/HI
selectors 126/127, inline integer selectors 128–208, inline floating-bit
selectors 240–248, literal selector 255 (one complete following word), and
VGPR selectors 256–511. VOPC VSRC1 is a VGPR index 0–255. Other SRC0 selectors,
including SDWA and DPP, remain rejected. The original twelve VOPC I32/U32
relations retain this existing source admission and its state checks.

All VOP3 comparisons require ordinary VGPR SRC0/SRC1 selectors 256–511.
VOP3 requires destination selector 106 (VCC), zero ABS/NEG/OP_SEL/CLAMP/OMOD
and reserved fields, and unused SRC2 selector 128 (inline integer zero).
SRC2 is padding, not a third operand read. Other scalar destinations and scalar,
inline or literal data sources remain outside the VOP3 subset.

Encoding restrictions are checked independently of EXEC and path skipping.
With known nonzero EXEC, VGPR operands must be initialized and not pending
a load; scalar and mask sources must satisfy the existing knowledge/state
checks. Inline and literal sources use their encoded values. These checks apply
to F/T too: constant folding does not bypass operand readiness or state checks. With empty EXEC, encoding checks
remain mandatory, data readiness is not required, and the comparison clears
the applicable VCC mask. Existing completion waits, captured source versions,
replay limits and runtime branch-region restrictions remain in force. This
batch adds no graphics comparison or helper-lane contract.

### Values, masks and launches

I16 compares sign-extended source bits 15:0; U16 compares unsigned bits 15:0.
Upper source halves do not participate, and OP_SEL remains rejected. I32/U32
use the whole source word with the specified signedness. Every comparison
preserves EXEC, SCC, VGPRs and unrelated SGPRs; its destination is a lane mask,
not a retained-half VGPR result.

For each present lane n, VCC[n] becomes EXEC[n] AND predicate(S0[n], S1[n]);
inactive and absent lanes contribute zero. Prior VCC bits are replaced, not
merged. Thus F produces zero and T produces the active, present-lane mask.
Empty EXEC clears VCC even if it previously held ones.

The default Wave32 ABI permits partial final waves; absent lanes are never
read. An explicit full-Wave32 policy requires a multiple of 32 input words.
Wave64 is available only through explicit wave configuration with full waves:
1–4096 input words, divisible by 64. Each logical wave has separate scalar state
and captured sources. Wave64 comparisons replace both VCC halves, and mask
branches inspect both. Wave32 comparisons define VCC_LO; VCC_HI remains unknown
after comparison, and mask branches inspect only the low half. Known EXEC is
required; dynamic EXEC and V_CMPX remain unsupported. Wave64 rejects explicit
VCC_LO/HI source selectors 106/107 for both new and legacy comparisons because
they overlap the VCC destination. This rejection applies before path skipping,
including unreachable instructions and empty EXEC.
Guest waves are independent of Metal SIMD width and threadgroup membership.
See the [wave configuration interface](../interfaces.md#explicit-complete-wave-wave64-compute-configuration).

### Ordered FP32 numerical contract

F32 e32/e64 and F16 e32 admit all sixteen IEEE predicates; F16 e64 admits
F, LT, EQ, LE, GT, LG, GE and TRU. Predicate order is F, LT, EQ, LE, GT, LG,
GE, O, U, NGE, NLG, NGT, NLE, NEQ, NLT, TRU. F is always false and TRU always
true. Either signaling or quiet NaN makes LT/EQ/LE/GT/LG/GE/O false and
U/NGE/NLG/NGT/NLE/NEQ/NLT true. O tests neither input is NaN; U is
`isNan(a) || isNan(b)`. LG is ordered less-or-greater; NEQ includes unordered
inputs. Signed zeros compare equal, infinities follow numerical order and
F16/F32 subnormals are preserved under the fixed synthetic mode. No guest
floating-point exception effects or MODE updates are added.

The heading anchor is retained; this numerical contract now covers F16/F32
and predicates beyond the first batch’s ordered FP32 subset.

Comparison uses raw integer bits, with explicit NaN classification, signed-zero
equivalence and sign-aware ordering, avoiding dependence on Metal floating-point
flush behavior. Captures and replay retain those raw bits. There are no guest
floating-point exception effects or MODE updates; other numerical modes remain
unsupported. This is a synthetic numerical contract, not AMD or Xbox hardware
verification.

### Sources and evidence boundary

The public [AMD RDNA2 guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf),
§§3.9, 6.2–6.5 and 12.9, supplies mask, operand and numerical semantics.
Use the detailed opcode Table 61 with the pinned
[AMD metadata snapshot](../../crates/isa/data/rdna2.jsonl), rather than the
conflicting summary ranges in Tables 58/60. Table 57’s U expression has a typo:
use `isNan(a) || isNan(b)`. The discontinuous F16 ranges 200–207 and 232–239
are verified against the pinned XML and LLVM encodings; that source/encoding
cross-check does not establish passing native validation. The
[source provenance](../research/rdna2.md#table-provenance) records XML SHA-256
`d671ecbc36543674ab59e9b2feffd56718fd2137e7ad913c314f2e2508b9f4f7`.
Destination 106 and unused SRC2=128 delimit this supported subset; they do not
claim all other AMD encodings are invalid. LLVM encoding checks establish tool
acceptance, not numerical behavior or hardware verification.

Run `./scripts/validate-comparisons.sh` from the repository root for CPU, LLVM
and native Metal checks for both fifty-form batches (`comparison_batch` and
`comparison_float`). The script also checks fixture reassembly. That gate covers the earlier batches; it does not establish results for the
current 100-form batch. Local readback is separate from independent acceptance,
which remains pending. Historical results below cover only their original subset.

## Historical contract: issue #186 (superseded scope)

The following v2 contract and its verification record are retained as history.
Its Wave32-only statements, rejected-form list and then-current consumer limits
are not the current admission contract. Use the current section above together
with the [interfaces](../interfaces.md) for subsequent wave and consumer support.

Status: v2, after independent review (codex-contract.log); findings 1-7 addressed. Scope is the Xenora compute-fixture ABI
(one input word and one output word per dispatched thread; dispatch index `i`
is wave `i / 32`, lane `i % 32`; every wave starts with EXEC_LO = 0xffffffff;
scalar state is wave-uniform).

## 1. Sources (public only)

- AMD "RDNA 2" Instruction Set Architecture Reference Guide, 30 Nov 2020
  ([public PDF](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf)):
  - S1 §2.1 "Wave32 and Wave64", printed p. 7-8 (PDF p. 15-16): "The upper half
    of EXEC and VCC are ignored for wave32 waves."
  - S2 §3.9 "Vector Compares: VCC and VCCZ", printed p. 19-20 (PDF p. 27-28):
    compares set VCC (1 = pass, 0 = fail); "VCCZ is updated every time VCC is
    updated: vector compares and scalar writes to VCC"; "V_CMP_* =>
    VCC[n] = EXEC[n] & (test passed for thread[n])"; "VCC is fully written;
    there are no partial mask updates"; in wave32 "only the lower 32 bits of
    VCC contribute to the value of VCCZ".
  - S3 §4.5 "Manually Inserted Wait States", printed p. 30 (PDF p. 38):
    "Inserting S_NOP is not required to achieve correct operation."
  - S3b §3.3 "EXECute Mask", printed p. 13 (PDF p. 21-22): EXEC "does not
    affect scalar (ALU or memory) execution or branches"; in wave32 EXECZ
    reflects only the lower 32 bits.
  - S4 §6.2.2 "Instruction Outputs", printed p. 43 (PDF p. 51): a thread
    writes a VGPR result only if its EXEC bit is set; V_CMPX writes EXEC.
  - S4b §6.2 Table 20 (operand selectors), PDF p. 49-50: 106 = VCC_LO.
  - S5 §12.9 "VOPC Instructions", printed p. 150-152 (PDF p. 158-160): field map
    SRC0 / VSRC1 / OP; "producing a 1 bit result per lane into VCC or EXEC";
    Table 59: integer compare offsets LT 1, EQ 2, LE 3, GT 4, LG/NE 5, GE 6.
    Table 61 "VOPC Compare Opcodes", printed p. 155 and 159 (PDF p. 163, 167):
    128-135 V_CMP_{F,LT,EQ,LE,GT,NE,GE,T}_I32 and 192-199 the _U32 forms,
    "D = VCC in VOPC encoding". The XML is authoritative for encodings.
- AMD RDNA 2 machine-readable ISA XML (pinned SHA-256 `d671ecbc...`, used by
  `crates/isa/generate_rdna2.py`; see `docs/research/rdna2.md`): ENC_VOPC opcodes V_CMP_{LT,EQ,LE,GT,NE,GE}_I32
  = 129-134 and V_CMP_{LT,EQ,LE,GT,NE,GE}_U32 = 193-198; descriptions "Set the
  per-lane condition code to 1 iff the first input is <rel> the second input";
  SRC0 and VSRC1 data format FMT_NUM_I32 for the _I32 forms and FMT_NUM_U32
  for the _U32 forms; destination OPR_VCC.
- LLVM 23.1.6 AMDGPU (`llvm-mc`, gfx1030, `+wavefrontsize32`) as an encoding
  oracle only: `compares_fixture_instructions_against_llvm` checks every form
  with every source class against the decoder and the reference.

## 2. Supported forms

The 32-bit VOPC encoding (bits 31:25 = 0b0111110), no SDWA or DPP:

| Form | per-lane test, S0 = SRC0, S1 = VSRC1 |
| --- | --- |
| v_cmp_lt_i32 / v_cmp_lt_u32 | S0 < S1 |
| v_cmp_eq_i32 / v_cmp_eq_u32 | S0 == S1 |
| v_cmp_le_i32 / v_cmp_le_u32 | S0 <= S1 |
| v_cmp_gt_i32 / v_cmp_gt_u32 | S0 > S1 |
| v_cmp_ne_i32 / v_cmp_ne_u32 | S0 != S1 |
| v_cmp_ge_i32 / v_cmp_ge_u32 | S0 >= S1 |

`_i32` compares the 32-bit two's-complement values, `_u32` the unsigned values.
Operand order matters (S0 is SRC0): lt with swapped operands is gt.

SRC0 selectors, exhaustively: 0-105 (normal SGPR), 106 (VCC_LO, see 5),
128-208 (inline integers 0..64 and -1..-16), 240-248 (inline floating bit patterns), 255 (one 32-bit literal, which
must be present in full after the word), 256-511 (VGPR). Every other selector
is rejected at decode, independent of EXEC: TTMPs, M0, NULL, EXEC_LO/HI,
VCC_HI, apertures, wave-ID, reserved values, SDWA 249,
DPP8 233/234, DPP16 250, VCCZ/EXECZ/SCC 251-253, LDS direct 254. VSRC1 is a
VGPR.

Wave size: the compute fixture ABI is defined as Wave32. A raw instruction
stream carries no wave-size declaration (the VOPC word has no wave-size field),
so every caller of the translator and the reference establishes Wave32 by
using this ABI; there is no Wave64 entry point to reject.

## 3. Semantics of one supported compare, Wave32

Let E = EXEC_LO before the instruction and A = the set of lanes that exist in
this wave (all 32 except in a final partial wave, see 7). As an unsigned
32-bit value,

    VCC_LO := OR over 0 <= n < 32 of ( [n in A] & E[n] & test(S0[n], S1[n]) ) << n

- VCC_LO is fully written, every time, including bits of inactive or absent
  lanes, which become 0 (S2). With E = 0 the result is VCC_LO = 0 even if VCC
  held a nonzero value before.
- Inactive lanes (E[n] = 0) read no VGPR source; their bit is 0 regardless of
  their data.
- VCC_HI: S1 says it is ignored in wave32; whether hardware writes it is not
  settled by the sources. After any supported compare, VCC_HI has no known
  value. (No supported instruction can read vcc_hi today; this keeps any
  future reader honest.)
- EXEC, SCC, every VGPR and every other SGPR are unchanged.
- VCCZ, as read by `s_cbranch_vccz`, is (VCC_LO == 0) (S2, wave32 sentence).
- No wait states are needed between the compare and a reader of VCC (S3).

## 4. Rejected (controlled translation/reference error, never a silent no-op)

- V_CMPX_* (writes EXEC: divergent execution; needs its own contract).
- The VOP3 encoding of any compare (arbitrary SGPR destination, modifiers).
- SDWA and DPP forms; F/T, 16-bit, 64-bit and float compares; v_cmp_class.
- SRC0 SGPRs other than s0-s106, TTMPs,
  M0, EXEC_LO/HI, VCC_HI, SCC/VCCZ/EXECZ selectors, LDS direct.
- A normal-SGPR SRC0 without a known value, when EXEC_LO != 0.
- Wave64 in any form.

## 5. VCC_LO state and where a compare result may flow

Both the translator and the reference track VCC_LO in one of three static
states, decided by the instruction path alone, never by lane data:
- *uninitialized* (program start);
- *known*: written by `s_mov_b32 vcc_lo, <known value>`, or by a compare
  executed while EXEC_LO is statically 0 (result: known 0);
- *lane-derived*: written by a compare executed while EXEC_LO != 0. It stays
  lane-derived even when a particular wave's result happens to be 0 or equal
  to a constant; acceptance never depends on that value.

Acceptance rules for one compare:
- EXEC_LO = 0 (EXEC is always a known value in this ABI): the encoding is
  validated, no source is read or checked (not VGPR readiness, SGPR knowledge
  or VCC state), and VCC_LO becomes known 0.
- EXEC_LO != 0: VSRC1 and a VGPR SRC0 must be initialized and not pending a
  load; a normal-SGPR SRC0 must be known; a `vcc_lo` SRC0 must be known or
  lane-derived (uninitialized is rejected). VCC_LO becomes lane-derived.

While VCC_LO is lane-derived it may be read only by:

1. `s_cbranch_vccz` (6);
2. `v_mov_b32_e32 vD, vcc_lo`, which writes the 32-bit mask into vD of active
   lanes (inactive lanes keep vD, as for any partial-EXEC move);
3. SRC0 of a supported compare (`v_cmp_* vcc_lo, vcc_lo, vN`), which reads the
   old VCC_LO in every active lane before the new value is written.
4. SRC0 of a supported VOP2 integer form (for example
   `v_add_nc_u32_e32 vD, vcc_lo, vN`), which reads the 32-bit mask in every
   active lane, as `v_mov_b32_e32` does.

`v_mov_b32_e32 vD, vcc_lo` and the VOP2 forms follow the usual EXEC rules: with EXEC_LO = 0 it
is skipped without reading VCC; otherwise VCC_LO must be known or
lane-derived. Every other read of vcc_lo is rejected in any state: the
supported scalar instructions (`s_mov_b32`, SOP2, `s_cmp_eq_u32`) do not
accept vcc_lo as a source at decode, so `s_mov_b32 exec_lo, vcc_lo` cannot
create divergent EXEC. `s_mov_b32 vcc_lo, <known>` makes VCC_LO known again.

## 6. Branches

- `s_cbranch_scc0`: unaffected (compares do not touch SCC).
- `s_cbranch_execz`: unaffected (compares do not touch EXEC).
- `s_cbranch_vccz` with a known VCC_LO: resolved during translation, as today.
- `s_cbranch_vccz` with a lane-derived VCC_LO (a *runtime branch*): the whole
  wave takes it iff VCC_LO == 0. Control flow stays wave-uniform; no lane
  diverges. Accepted only if the skipped region R (from the end of the branch
  to the target, exclusive) satisfies all of:
  - the target is a forward instruction boundary (existing rule);
  - no vector load is outstanding at the branch;
  - R contains only these integer vector forms: `v_mov_b32_e32` (from a
    VGPR, an immediate (inline integer, any of the nine inline floating bit patterns or a
    literal; the move copies bits), a known normal SGPR, or vcc_lo known or
    lane-derived), `v_add_nc_u32_e64`, `v_lshlrev_b32_e32`,
    `v_lshrrev_b32_e32`, `v_ashrrev_i32_e32`, `v_and_b32_e32`, `v_or_b32_e32`,
    `v_xor_b32_e32`. Nothing else: no FP32 form, scalar instruction, compare,
    branch, wait, memory access or `s_endpgm`;
  - the six bitwise/reverse-shift VOP2 forms in R retain VGPR-only SRC0. Their
    new scalar, inline-word and literal sources are accepted outside runtime R;
  - every VGPR written in R was initialized before the branch;
  - every source read in R is ready where it is read (the normal rules, as on
    the fall-through path).
  These rules are checked on R's instructions whether the branch is taken or
  not, and whatever EXEC_LO is, so acceptance does not depend on lane data.
  After R, each VGPR written in R holds its value from R if the branch was not
  taken, else its value from before the branch; scalar state (SGPRs, SCC,
  EXEC, VCC state) is the same on both paths. The translator's known-bit
  facts for a joined VGPR keep only bits known and equal on both inputs, and
  the union of the candidate values when it has at most two (so an exact
  FP32 operation after the join is still accepted when both edges allow it).
  An outstanding store at the branch is allowed: the store already read its
  data.

## 7. Wave formation and absent lanes

Waves are formed from consecutive dispatch indices: wave w is indices
32w..32w+31. A final partial wave (input length not a multiple of 32) has
absent lanes; they never execute and contribute 0 to every compare result.
(The fixture's EXEC_LO still reads 0xffffffff in such a wave; that existing
ABI simplification is unchanged and documented as a limitation.)

## 8. Mapping to Metal (no SIMD-group assumption)

Metal SIMD groups, threadgroups and RDNA 2 waves are not assumed to coincide.
The Metal kernel makes no cross-thread call: no simd_ballot, no threadgroup
memory, no barrier. For each compare, every thread recomputes the compare's
per-lane operand values for each of the 32 lanes of its own RDNA wave
(dispatch indices (index & ~31) + n, bounded by the grid size from
`[[threads_per_grid]]`), from those lanes' input words, and assembles VCC_LO
itself. All values are pure functions of input words and translation-time
constants, so every thread of a wave computes the same VCC_LO. A runtime
branch becomes a per-register select on (VCC_LO != 0) at the join; region
instructions are pure 32-bit ALU and are evaluated unconditionally.

## 9. Verification

`fixtures/rdna2/vector-compare.s` is an original program, assembled by LLVM.
It uses all twelve forms with VGPR, SGPR, inline, literal and `vcc_lo`
sources, a compare and a mask move under partial EXEC, a compare under empty
EXEC that must clear a stale VCC, SCC kept across compares, and a runtime
`s_cbranch_vccz`. Its expected output is written in
`tests/validation/known_answers.rs` from the listing, with an explicit
relation for each row. The test input has a wave whose branch is taken, one
whose branch is not, and a final partial wave of 9 lanes.

The same file runs each form against 10 boundary values (0, 1, 0x7ffffffe,
0x7fffffff, 0x80000000, 0x80000001, 0xfffffff0, 0xfffffffe, 0xffffffff,
0x0f0f0f0f), in both operand orders. That is 240 programs, checked against
exact i128 differences. It also covers partial and empty EXEC with seeded
destinations, both runtime branch edges in one dispatch, and 32 rejections
pinned to their byte offset. The translator, the reference (lockstep waves,
compares on widened i64 values) and the second interpreter (sign-bit flip,
then an unsigned compare) must all agree. The 9 ordered compare slots in the
fixture each change the result when their signedness is flipped. The same
programs, plus 2 mask-chain programs (252 in all), match on native Metal with API and shader validation
(`vector_compare_native_metal_known_answers`, run by `scripts/test-gpu.sh`).

A deliberately broken copy of each implementation fails these tests: the
reference with unsigned-only compares or with the EXEC test removed; the
second interpreter with unsigned-only compares or with no empty-EXEC rule;
the translator with a stale VCC under empty EXEC (CPU), and, on Metal, with
swapped signedness, without the EXEC mask, without the absent-lane bound
(shader validation aborts on the out-of-range read) or with an inverted join.

Evidence class: agreement with a specification-derived reference, run
locally on Apple M5 Pro. It is not agreement with RDNA 2 or Xbox hardware.

## 10. Limitations

- Wave32 only. No `v_cmpx`, VOP3, SDWA, DPP, 16-bit, 64-bit or float compares.
- A lane-derived VCC_LO cannot reach EXEC or any scalar instruction, so there
  is no divergent execution. That needs its own contract.
- The skipped region of a runtime `s_cbranch_vccz` holds only integer vector
  ALU instructions. Loops, nested runtime branches and scalar state that
  differs between the two edges are not supported.
- Each thread recomputes up to 32 lanes per compare. The cost grows with the
  compare's dependency chain. That is fine for fixtures, and no performance is
  claimed.
