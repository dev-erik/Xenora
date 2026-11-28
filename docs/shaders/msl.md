# Synthetic compute lowering

The compiler accepts explicitly tagged raw gfx1030 code up to 1,024 bytes and requires a whole number of 32-bit words. The verifier checks source initialization, exact resource slots and address operands, immutability of VGPR 0, memory ordering, one completed output store and program termination. VGPR 0 is reserved for resource indexing. Keeping it out of arithmetic means the host's grid position is never exposed as a guest register value.

Verification maps each initialized register to its latest typed temporary. Reads after a load require a load wait. Because generated memory accesses are synchronous expressions within a thread and buffers are disjoint, waits can be discharged during verification. Metal completion is still required before host readback. Store and load aliases between lanes are excluded by the [fixture ABI](../adr/0003-demo-memory-model.md). The output buffer uses Metal index 1 and the read-only input uses index 0.

Apple documents `uint`, device address space and the scalar compute grid-position attribute used here. These MSL language features are class B (CLAIM-MSL-COMPUTE-TYPES). [Metal Shading Language Specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf)

The integer emitter uses unsigned addition, bitwise logic, and shifts. Scalar moves and compares are evaluated at translation time using known SGPR initializers. Forward branches must target instruction boundaries. Conditional branches require known scalar condition code (SCC), execution mask (EXEC), or vector condition code (VCC) state. Wave32 zero checks read the low halves of EXEC and VCC. Known partial EXEC masks merge each vector result with the initialized destination according to the logical lane number, computed from the grid index modulo 32. Empty EXEC suppresses vector arithmetic and moves. Reachable vector memory operations require a full mask. The IR records the statically selected path. Scalar values can originate only from constants and initialized SGPRs, and SGPR 0–7 remain reserved for synthetic descriptors. The generated kernel contains only the selected scalar branch path. The partial-mask merge uses a per-invocation selection from two vector values.

Twelve VOP2 integer forms from the semantic registry lower through one typed template per declared operation (`VectorBinary`), not per opcode: wrapping `uint` add, subtract and XNOR; `min`/`max` on `uint`, or on `as_type<int>` for the signed forms; and the 24-bit multiplies, which first sign-extend bit 23 with `as_type<int>(x << 8u) >> 8` (or mask to 24 bits for the unsigned forms), then take the low word as a wrapping `uint` product or the high word with MSL `mulhi`. `v_subrev_nc_u32` declares reversed sources, so the translator swaps them. A wave-uniform SRC0 (an SGPR, inline integer or literal) becomes a constant operand, while the lane's VGPRs stay runtime values; `vcc_lo` as SRC0 uses the lane-derived compare mask when a VOPC produced it. These forms are refused inside code skipped by a runtime `s_cbranch_vccz`, as both interpreters refuse them.

The float addition/multiplication subset accepts operations only when every possible operand is a positive normal binary32 value and the exact result is itself representable as a normal binary32 value. A known-bit analysis propagates the effect of masks and XOR. It enumerates up to two candidate bit patterns per operand, proves the result for each pair, and retains at most two unique results for an ensuing operation. No rounding mode, signed-zero behavior, subnormal mode, NaN handling or infinity policy is required for this restricted domain. Unknown or inexact cases fail verification.

The generated MSL uses unsigned words for register bits and `as_type` for reinterpretation at individual float operations. It disables contraction and reassociation for these kernels. The compiler tests compare all three fixture outputs against tracked IR and MSL goldens. The [native demonstration](../../scripts/demo.sh) checks executed results.

## Fixed-mode FP32 rounding and signed-nibble conversion

Both VOP1/e32 and VOP3/e64 encodings of `V_TRUNC_F32`, `V_CEIL_F32`,
`V_RNDNE_F32`, `V_FLOOR_F32`, and `V_CVT_OFF_F32_I4` accept a VGPR input
and write raw IEEE bits through compute and graphics integer carriers. The
rounding operations use unsigned bit arithmetic in MSL, avoiding host rounding,
fast-math and flush-to-zero dependence. `V_CVT_OFF_F32_I4` interprets the low
four bits as signed -8..7 and scales by 1/16, exactly representable in FP32.
Higher source bits are ignored. Aliased operands are captured before writing;
empty and partial EXEC retain inactive destination words in compute.

This synthetic ABI fixes the rounding subset to preserved input subnormals,
IEEE NaN propagation and no output clamp: infinities pass through, signed zero
is retained, and NaNs retain sign and payload with the quiet bit set. The four
rounding instructions choose truncation, ceiling, nearest-even or floor
explicitly. This is a bounded numerical contract, **not support for arbitrary
console MODE state**. Mode-register writes, `S_ROUND_MODE`, `S_DENORM_MODE`,
non-VGPR inputs, DPP/SDWA, ABS/NEG, CLAMP and output modifiers remain rejected.
Floating-point exception flags/traps are not modeled; these tests make no claim
about them. The existing restricted FP32 add/multiply contract is unchanged.

Public semantic basis: AMD's [RDNA2 ISA guide](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture),
§3.5 (MODE fields), §6.4 (denormal/rounding state), and §12.8 (VOP1
opcodes 14, 33–36). The NaN policy is the stated IEEE-propagation contract;
no Xbox hardware validation or exhaustive mode compatibility is asserted.
The [local checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-fp32-rounding-and-signed-nibble-conversion)
contains exact readback evidence and reproduction commands.

## Fixed-mode binary16 rounding and exponent extraction

`V_FLOOR_F16`, `V_CEIL_F16`, `V_TRUNC_F16`, `V_RNDNE_F16` and
`V_FREXP_EXP_I16_F16` support e32/e64 VGPR sources with default fields.
They consume the low halfword and preserve the initialized destination's high
halfword, including when source and destination alias. Compute EXEC preserves
inactive words. Both compute and graphics use integer MSL, avoiding native half
rounding and flush-to-zero dependencies.

Rounding retains signed zero and infinities, preserves subnormal inputs and
quiets NaNs while retaining sign and payload. Exponent extraction returns a
signed 16-bit frexp exponent: zero for either zero, infinity or NaN; -23 for the
smallest subnormal; -13 for the smallest normal; 16 for the largest finite value.
These are the fixed synthetic numerical-mode semantics. Guest MODE changes,
exception flags, source modifiers, output modifiers, SGPR/literal inputs and
DPP/SDWA remain unsupported. The upper source half has no effect on the result.

The public basis is AMD's [RDNA2 ISA guide](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture),
VOP1 opcodes 90–94 and its frexp definition. LLVM's
[gfx10 destination handling](https://llvm.org/doxygen/GCNSubtarget_8cpp_source.html)
and [VOP1 definitions](https://github.com/llvm/llvm-project/blob/main/llvm/lib/Target/AMDGPU/VOP1Instructions.td)
corroborate the retained high half and 16-bit result type. These sources were
consulted as public semantic evidence; no LLVM implementation was copied.
See the [local checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-binary16-rounding-and-exponents)
for bounded synthetic validation. Independent acceptance remains pending.

## Fixed-mode float conversions and decomposition

Twenty default VGPR forms (e32 and e64 for ten operations) add integer/float
conversions and FP32 decomposition. Both compute and graphics lower these
operations through integer bit manipulation; native host float conversion,
fast-math and half subnormal behavior do not determine the result.

| Operations | Fixed synthetic numerical semantics |
| --- | --- |
| `V_CVT_F32_I32`, `V_CVT_F32_U32` | Interpret the full signed/unsigned input word and round to nearest-even FP32. |
| `V_CVT_I32_F32`, `V_CVT_U32_F32` | Truncate toward zero, saturate out-of-range values and infinities to destination bounds, convert NaN to zero. |
| `V_CVT_F16_F32` | Nearest-even binary16, including gradual underflow and overflow to infinity; preserve sign and representable high payload bits while quieting NaNs. |
| `V_CVT_F32_F16` | Exact widening of the low halfword, including subnormals and signed zero; widen NaN payload and set the quiet bit. |
| `V_CVT_F16_U16`, `V_CVT_F16_I16` | Interpret the low unsigned/signed halfword, then nearest-even conversion to binary16. |
| `V_FREXP_EXP_I32_F32` | Signed exponent for a significand of magnitude [0.5, 1); zero for zero, infinity and NaN. |
| `V_FREXP_MANT_F32` | Normalized signed significand; zero, infinity and NaN pass through with their original bits. |

Only the three binary16-output operations retain the initialized upper half of
the destination. Full-word outputs need no prior destination under full EXEC.
Aliasing captures operands before writes; inactive compute lanes preserve the
whole destination word. Source/output modifiers, SGPR/literal operands, DPP/SDWA,
guest MODE changes and exception state remain unsupported. This is a bounded
numerical contract, not exhaustive console floating-point mode compatibility.

Public basis: AMD's [RDNA2 ISA guide](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture),
VOP1 opcodes 5–8, 10–11, 63–64 and 80–81. LLVM's
[VOP1 operand/result definitions](https://github.com/llvm/llvm-project/blob/main/llvm/lib/Target/AMDGPU/VOP1Instructions.td)
and [gfx10 high-half handling](https://llvm.org/doxygen/GCNSubtarget_8cpp_source.html)
corroborate format sizes and retained-half behavior. No upstream implementation
was copied. The [local checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-float-conversions-and-decomposition)
records evidence separately from pending independent acceptance.

## Fixed-mode float selection and additional conversions

`V_MIN_F32`, `V_MAX_F32`, `V_MIN_F16` and `V_MAX_F16` accept e32/e64
VGPR forms. `V_MIN3_F32`, `V_MAX3_F32`, `V_MIN3_F16` and `V_MAX3_F16`
accept default three-VGPR forms. The fixed synthetic contract selects IEEE
mode and preserves input denormals; MSL compares integer encodings without
native floating-point comparisons.

Signaling NaNs take priority over ordinary numbers and quiet NaNs: source 0
is checked before source 1, and the selected NaN retains its sign/payload with
the quiet bit set. A quiet NaN paired with a number selects the number; two
quiet NaNs select source 1. Minimum selects negative zero and maximum positive
zero when the signs differ. Nonzero equality selects source 1 for minimum and
source 0 for maximum. Three-input forms apply the binary operation to sources
0/1, then apply it to that result and source 2. This order matters: a signaling
NaN quieted by the first operation can be discarded by the second operation.

Four unary operations add e32/e64 forms:

- `V_CVT_RPI_I32_F32` computes the nearest signed integer with half-integer ties
  toward positive infinity. The synthetic boundary policy saturates overflow
  and infinities and converts NaNs to zero.
- `V_CVT_U16_F16` and `V_CVT_I16_F16` truncate the low halfword's binary16 value
  toward zero and saturate to unsigned/signed 16-bit bounds; NaNs become zero.
- `V_FREXP_MANT_F16` normalizes finite nonzero inputs to a signed significand of
  magnitude [0.5, 1); zeros, infinities and NaNs retain their original half bits.

All binary16/16-bit results retain the initialized destination high half, even
with aliased sources. Full-word results require no prior destination under full
EXEC. Inactive compute lanes retain the whole word. Guest MODE writes, exception
state, non-VGPR sources, ABS/NEG, CLAMP, output modifiers and DPP/SDWA remain
unsupported. This is a bounded numerical contract, not general Xbox FP support.

Public basis: AMD's [RDNA2 ISA guide](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture),
VOP2 opcodes 15–16 and 57–58, VOP1 opcodes 12, 82–83 and 89, and VOP3
opcodes 337, 340, 849 and 852. The min/max pseudocode explicitly defines IEEE
signaling-NaN priority, zero ties and three-input composition. The
[local checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-float-selection-and-additional-conversions)
records validation separately from independent acceptance.


## Fixed-mode math, scaling and cube operations

The fifty-form math batch adds paired e32/e64 forms of floor-to-integer,
FP32 fractional part, exponent, logarithm, reciprocal, reciprocal square root,
square root, and the six corresponding FP16 operations (fractional part and
five transcendental operations). It also adds paired FP32 subtract/reverse
subtract and legacy multiply, FP16 add/subtract/reverse subtract/multiply and
exponent scaling; VOP3 FP32 exponent scaling, FP16/FP32 median, four cubemap
coordinate operations and halfword packing complete the set.

The contract follows the public [AMD RDNA2 guide](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture),
sections 12.7, 12.8 and 12.12. Only default VGPR sources are admitted. Halfword
results preserve the initialized upper destination half; packing writes both
halves. Source and destination aliases are captured before writeback. Known
EXEC masks retain inactive destination words; guest MODE writes, exception
state, scalar/literal sources and modifiers are rejected.

- FP32 transcendental operations explicitly flush subnormal inputs and outputs,
  as specified by the guide. FP32 subtraction and legacy multiply use an explicit
  flush-to-zero policy. FP16 arithmetic and transcendental operations preserve
  subnormals. Arbitrary guest rounding/denormal modes remain unsupported.
- Transcendental validation compares with binary64 mathematical values at the
  published bounds: 1 ULP for FP32 and 0.51 ULP for FP16. This permits a result
  adjacent to nearest-even only when its actual error remains within that bound.
  Special values and signs of zero are checked separately. Finite rounding
  is nearest-even; invalid arithmetic produces a canonical negative quiet NaN.
  General NaN payload propagation remains outside this numerical contract.
- Exponentiation uses range reduction and a fused polynomial; logarithms use
  compensated arithmetic over a normalized-significand atanh series. These
  replace platform exp/log paths that exceeded the numerical bounds in testing.
  Legacy multiply rounds an exact 48-bit significand product before flushing
  subnormal outputs, including the tie that rounds up to minimum normal.
- Floor-to-I32 uses floor followed by saturation, with NaN mapped to zero.
  Fractional part is `x - floor(x)`, including positive zero for integral inputs.
  Its representable result may round to one for a sufficiently small negative
  input. Infinite fractional-part inputs yield a quiet NaN.
- Scaling uses a signed 32-bit exponent for FP32, signed low-16 exponent for
  FP16, with signed underflow/overflow, nearest-even subnormal rounding and no
  exponent overflow. FP32 scaling is implemented using integer significand bits.
- Median follows the guide's ordered min3 fallback for any NaN and its max3-based
  selection for ordinary inputs, including signed-zero ties.
- Cubemap ties prefer Z, then Y, then X. Face IDs are floating-point values;
  S/T coordinates retain their specified signs and the major-axis result is
  twice the signed selected coordinate. These arithmetic instructions do not
  implement cubemap texture resources or sampling.
- Legacy multiply returns positive zero when either operand is zero, including
  a NaN or infinity in the other operand. Halfword packing copies raw bits.

The [local checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-fifty-math-scaling-and-cube-forms)
records the actual validation results. Independent acceptance remains pending.

## Normalized packing, scalar pairs and trigonometry

The fifty-form increment is a bounded implementation, with independent acceptance
pending. It adds no game compatibility claim. The source is the public
[AMD RDNA2 guide](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture),
sections 12.1, 12.3, 12.4, 12.7, 12.8 and 12.12.

Normalized conversions clamp to [-1,1] for signed results or [0,1] for unsigned
results, scale by 32767 or 65535 and round ties to even. NaNs map to zero. Integer
significand products avoid intermediate FP32 rounding. Unary results preserve
the initialized upper destination half; packed forms replace the complete word.
Packed signed-halfword saturation clamps each signed input to [0,255], writes
low/high bytes and zeros the upper half. Packed FP32-to-FP16 conversion rounds
toward zero, preserves signed zeros and infinities, and quiets NaNs.

Sine and cosine interpret inputs in turns. Quarter-turn reduction avoids loss of
fractional bits for large inputs; integer arguments produce exact cardinal results.
Negative zero is retained by sine. Halfword outputs retain the old high half.
A compensated sine/cosine polynomial replaces native transcendental calls. The
candidate test contract is at most 2 FP32 ULP or 1 FP16 ULP; zero signs and retained
halves are exact. NaN class is checked, but payload/sign equivalence is not accepted.
Guest rounding, denormal and exception modes remain unsupported. This numerical
contract is local evidence, not independently accepted hardware equivalence.

Thirty scalar forms add 64-bit moves, conditional moves, bitwise logic, bit search,
bit counts, bit updates, bit replication, shifts, extraction, masks, selection and
equality/inequality comparisons. They accept aligned normal SGPR pairs and normal
single-word count/index registers. Sources are captured before either destination
word is written; one-word count/search destinations retain their neighbor. SCC
updates follow the operation, with false conditional moves preserving destination
and avoiding reads of undefined source values. Reserved resource SGPR writes,
special registers, literals, unknown runtime scalar values and graphics translation
are outside this subset. Compute lowers known scalar results to Metal constants;
this is not dynamic 64-bit GPU ALU support.

See the [local checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-normalized-packing-scalar-pairs-and-trigonometry)
for commands and evidence scope.

## Register-pair conversions and fused arithmetic

The fifty-form increment uses the public AMD RDNA2 guide, sections 12.4,
12.7, 12.8 and 12.12. Twenty-nine vector encodings add FP64/integer/FP32
conversions, FP64 truncation/ceiling/nearest-even/floor, frexp decomposition,
fraction extraction and three 64-bit shifts. Metal executes these operations
through integer bit manipulations, without narrowing FP64 inputs to FP32.
Pairs may start at any VGPR up to 254. Both source words and inactive destination
words are captured before either output is updated. Shifts mask counts to six
bits. Single-word results leave the neighboring VGPR untouched.

The numerical contract fixes nearest-even narrowing, gradual underflow,
saturating truncated float-to-integer conversions with NaN mapping to zero,
and preserved signed zeros except fractional extraction, which returns positive
zero for integral inputs. NaNs are quieted; narrowing retains the upper payload
bits. Frexp returns zero exponent for zero/NaN/infinity, preserves signed zero
mantissas and normalizes subnormal inputs. These are explicit candidate policies;
this is not certification of every AMD MODE/exception combination.

Nineteen encodings add FP32/FP16 fused multiply-add, implicit destination
accumulation, literal multiply/add variants, signed byte dot accumulation and
packed FP16 add/multiply/min/max. FP32 uses an exact nine-limb integer accumulator, with explicit input flushing
and output flushing after rounding; this preserves results that round up to the
smallest normal value. FP16 uses an exact two-limb integer
accumulator and a single rounding step, avoiding FP32-to-FP16 double rounding.
Legacy zero-product behavior produces positive zero before adding the accumulator.
Arithmetic NaNs are canonicalized; packed selection retains the existing
signaling-NaN priority and signed-zero contract. Single FP16 outputs retain the
initialized upper half; packed results replace both halves. Required literal
words are always consumed, and FP16 literal arithmetic uses their low 16 bits.

Two scalar bit comparisons test the low six bits of a normal SGPR index against
an aligned normal SGPR pair and update SCC. Like the earlier scalar-wide subset,
they require known values in compute and do not add dynamic scalar arithmetic.

Vector forms support compute and straight-line graphics. Pair operations in
graphics loops remain rejected until two-register loop joins are implemented.
Broader source modes, modifiers, guest numerical MODE/flags, independently
accepted native AMD equivalence and authentic Xbox execution remain open.
See the [batch checkpoint](../testing/local-graphics-checkpoint.md#stage-31-batch-register-pairs-and-fused-arithmetic)
for actual validation results.


## Relative registers and extended arithmetic

The final arithmetic expansion uses only original synthetic shaders and public
AMD descriptions. Its local evidence is recorded in the [checkpoint](../testing/local-graphics-checkpoint.md#stage-31-relative-registers-and-extended-arithmetic).
All forms remain bounded subsets awaiting independent acceptance.

Relative scalar/vector moves resolve a compile-time-known M0. Split addressing
uses the detailed guide's ten-bit source and destination indices. Addresses never
wrap across the register bank; out-of-range addresses, unknown M0, special-register
operands and unaligned scalar pairs reject. Swaps capture both inputs before either
write. Vector writes preserve inactive lanes and cannot replace pending loads or
the synthetic index register. Graphics and runtime branch-region uses reject.

Packed FMA rounds each binary16 lane once. DOT2 uses exact accumulation of two
half products and the captured FP32 accumulator, followed by one FP32 rounding.
The public DOT formula does not fully specify intermediate rounding or NaN/zero
reduction order; this exact reduction is an explicit project policy, not hardware
conformance evidence. Default MIX selection reads three full32 operands; MIXLO/HI
round directly to binary16 and preserve the other destination half. Alternate
half selectors, modifiers and guest MODE writes remain unsupported. FP32 inputs
and results use signed flush-to-zero; half inputs/results preserve subnormals.
Arithmetic NaNs are canonical. FIXUP prioritizes the numerator's NaN, then the
denominator's, retaining sign/payload while quieting. Exception flags/traps are
not modeled, including the integer exception side effect of RCP_IFLAG.

Binary64 FMA retains exact products and sums in integer limbs before one
nearest-even rounding. ADD/MUL reuse that operation. MIN/MAX implement the fixed
IEEE-mode signaling-NaN priority and signed-zero rules. LDEXP scales without an
intermediate floating result. Reciprocal uses integer division; square root uses
restoring integer square root. RSQ is reciprocal of the rounded square root,
compared with that explicit host reference, not claimed correctly rounded as a
single mathematical operation. Binary64 preserves subnormals. FIXUP uses normalized
unbiased exponents for subnormal operands, an explicit interpretation of the
public exponent pseudocode. Pair reads are captured before either output changes;
graphics loops still reject these operations. The large helper is kept out of
line with loop unrolling disabled to avoid an observed Metal pipeline-compiler
failure; this is not a performance claim.

Quad SAD captures a 64-bit byte window source and a pair/quad accumulator. Each
window independently wraps to its 16- or 32-bit destination width. Masked variants
exclude zero reference bytes. MAD64 computes the exact extended integer sum and
publishes bit64 into VCC for active lanes. For signed MAD this follows the guide's
literal concatenation, not a claim that bit64 is signed-overflow status. VCC is
published using logical guest-wave lane membership, including Wave64 halves;
other scalar destinations and graphics usage reject.


Division SCALE publishes active-lane VCC bits and requires source0 to name the
same VGPR as the numerator or denominator. FMAS captures each lane's VCC before
writing results. Both Wave32 and complete Wave64 use logical guest masks.
SCALE classifies rounded IEEE quotients for its denormal predicates, and uses
normalized biased exponents for subnormals. NaNs and zero numerator/denominator
produce canonical NaN with no flag. FMAS preserves input/output denormals and
applies the public guide's literal factors, 2^32 for FP32 and 2^64 for FP64,
before its sole rounding. These explicit interpretations await independent
acceptance; exception state, other scalar flag destinations, graphics and runtime
branch-region uses remain unsupported.

### Trigonometric preprocessing and remaining arithmetic

`V_TRIG_PREOP_F64` is implemented for compute with default VGPR pair input,
VGPR scalar selector and pair output. The selector's low five bits must be
proven constant and in 0..2; upper bits are ignored. Input sign and mantissa do
not affect this contract, including exponent 2047. Pair reads are captured
before writes; normal pending-resource and EXEC preservation checks apply.
Runtime selectors, larger segments, graphics, modifiers and exception state
remain unsupported.

The implementation extracts 53 fractional bits of 2/pi from offset
`53 * segment + max(raw_exponent - 1077, 0)` and scales that unsigned integer by
`2^(-53-offset+128*(raw_exponent>=1968))`. All admitted results are exactly
representable normal binary64 values or zero. The mathematical constant is
generated from Machin's identity; runtime MSL uses integer operations only.
The reference uses individual bit extraction and exact host power-of-two scaling.
`python3 scripts/qa/trig_preop_oracle.py` compares against LLVM gfx1030 constant
evaluation across every exponent, sign/mantissa variations and selector aliases.
This is compiler agreement and local Metal evidence, not Xbox hardware validation.

`V_MULLIT_F32` and `V_CVT_PK_U8_F32` have bounded compute and integer-graphics
implementations with three VGPR sources and default modifiers. Both use the
fixed synthetic RNE, FP32 input/output-flush contract; MULLIT uses IEEE1 NaN
quieting. Arbitrary guest MODE changes and exception state remain unsupported.

MULLIT flushes all three inputs before testing its asymmetric lighting gate.
Source 1 equal to -FLT_MAX, -infinity or NaN, or source 2 nonpositive or NaN,
returns -FLT_MAX. Otherwise a zero multiplicand returns positive zero before
source 0 NaN quieting. Finite multiplication uses an exact 48-bit integer
product, rounds to 24 significant bits with an unbounded exponent, then tests
for underflow or overflow. This avoids host-dependent denormal multiplication.

Packed-byte conversion handles sign, NaN and saturation on the bits, then
rounds the positive significand to the nearest integer with ties to even.
Only the byte selected by source 1's low two bits is replaced in source 2.
All source values are captured before destination writes, including aliases;
ordinary EXEC and pending-resource checks remain in force.

The [research record](../research/remaining-arithmetic.md) distinguishes public
AMD specifications from externally reported RDNA2 measurements. No external
emulator implementation was copied or adapted. Those reports support the
candidate contract; they are not Xenora's own AMD hardware verification or
independent acceptance. The same record explains the remaining TRIG segment
restriction. Inventory completion does not close wider operands, numerical
modes, stages or acceptance work.
