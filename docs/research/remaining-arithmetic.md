# Final arithmetic contracts

S3.1 has **478/480 bounded encoding forms** implemented. This investigation
establishes a compute subset for `V_TRIG_PREOP_F64` and narrows the remaining
questions for `V_MULLIT_F32` and `V_CVT_PK_U8_F32`. Independent acceptance and
Xbox hardware agreement are not established.

## Trigonometric preprocessing: implemented subset

The [AMD RDNA2 guide, section 12.12](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture)
specifies 53-bit segmentation and exponent-dependent scaling. The newer
[MI300 guide, printed page 357](https://www.amd.com/content/dam/amd/en/documents/instinct-tech-docs/instruction-set-architectures/amd-instinct-mi300-cdna3-instruction-set-architecture.pdf#page=365)
clarifies the fractional-bit orientation and five-bit segment selector. The
latter is corroboration from another architecture, not proof of RDNA2 equivalence.

A stronger independent check is available: native **LLVM 23.1.6** evaluates
`llvm.amdgcn.trig.preop.f64` constants targeting **gfx1030**. Our original
mathematical model agrees with it for all 2,048 raw exponent fields and segments
0–2, including sign/mantissa variations and masked selector aliases. The 24,576
compiler comparisons are reproducible with:

```sh
python3 scripts/qa/trig_preop_oracle.py
```

This script also checks the checked-in mathematical constant and produces
6,144 base answers under ignored `artifacts/` for native Metal runtime tests.
It invokes the compiler as a separate executable; no LLVM implementation was
copied or adapted. Machin's arctangent identity generates the constant; an
independently derived rational Chudnovsky interval certifies the same 1,152 bits.

The resolved bounded contract is:

- Only the input's raw 11-bit exponent contributes. Sign and mantissa do not,
  including infinity and NaN encodings in this compiler-checked contract.
- Mask the segment to five bits. The compiler must prove it is 0, 1 or 2.
- Start at fractional-bit offset `53*segment + max(exponent-1077, 0)`,
  counting the first fractional bit of 2/pi as offset zero. Extract 53 bits.
- Scale the unsigned integer by `2^(-53-offset)`, with an additional factor
  `2^128` when the biased exponent is **greater than or equal to 1968**.
- This domain yields exact normal binary64 values or zero. It needs no
  subnormal rounding or native Metal double support.

The implementation uses original integer MSL and snapshots both words before
publishing the destination pair. The reference extracts individual constant
bits and uses exact host power-of-two scaling. Compute's ordinary EXEC,
initialized-register and pending-resource checks remain in force. Graphics,
unknown selectors, larger segments and non-default modifiers reject.

### Why larger segments still reject

An exploratory sweep of all 32 selectors found disagreement near the table
end between the direct mathematical interpretation of the guide and LLVM's
constant evaluation. For example, raw exponent 1985 and selector 4 gives
nonzero bits `0x001bf8d5d08560330` under the model but zero from LLVM. That case
is not used as a supported result or silently replaced with zero. The bounded
0–2 subset avoids this unresolved region.

The older [LLVM review D120150](https://reviews.llvm.org/D120150) is useful
historical context but is **not** an accepted oracle: its final visible revision
explicitly records a broken table lookup. Our evidence comes from the current
installed compiler's observed output, not that unmerged patch or its hardware
claims. Compiler agreement is still not an RDNA2 hardware capture.

## Lighting multiply: third-source candidate established

Both AMD's [R600 manual, printed page 7-99](https://docs.amd.com/api/khub/documents/_8iTi6Mi8l0HpFCy7MHNEA/content#page=183)
and [Evergreen manual, printed page 9-152](https://docs.amd.com/api/khub/documents/lMd~Rb1b_AOs0nYgx3YxHA/content#page=262)
describe an explicit three-source legacy MUL_LIT operation. This resolves the
purpose of the legacy third operand: it gates the lighting calculation.

Let `a`, `b`, `c` be sources 0, 1 and 2. The **legacy-derived candidate**, not an
admitted RDNA2 implementation, is:

```text
if b is -FLT_MAX, -infinity or NaN, or c <= 0 or c is NaN:
    return -FLT_MAX
otherwise:
    return a * b with the documented zero-multiply override
```

The rejection sentinel has bits `0xff7fffff`. The predicate is asymmetric:
zero source 0 does not bypass rejection, and NaN in source 1 is different from
NaN in source 0. This is stronger evidence than treating the third input as
unused, but cross-generation equivalence remains unverified. The modern
[RDNA2 entry, printed page 170](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf)
does not give the full special-value rules.

Still needed: RDNA2 confirmation of the predicate; the non-rejected product's
signed zero, NaN payload/quieting, infinity and overflow behavior; denormal
handling before the third-source comparison; and numerical-mode effects.
Useful discriminators are `(0,-FLT_MAX,1)`, `(0,-infinity,1)`, `(NaN,0,1)`,
`(0,NaN,1)`, `(0,+infinity,1)` and `(2,3,c)` across signed zeros, signs, infinities
and NaNs. No guessed implementation is enabled.

## Packed byte conversion: saturation established

AMD's current [conversion builtin reference](https://rocm-handbook.amd.com/projects/amd-rocm-optimization-guide/en/docs-1.0.0/compiler-builtins/cross-arch/arithmetic-ref/conversion-packing-builtins.html#builtin-amdgcn-cvt-pk-u8-f32)
explicitly specifies clamping to **[0,255] before conversion**, replacing the
selected byte and preserving the other three bytes. Its availability table
includes RDNA2. Wrapping the low byte of an unrestricted U32 conversion is
therefore not the documented behavior.

What remains unspecified there is rounding of fractional values, NaN handling,
and dependence on the FP32 rounding/denormal mode. This distinction matters:
truncation, nearest-even and upward rounding produce different results for
0.5, 1.5 and 2.5. Extending the clamp to infinities predicts saturation, but the
page does not explicitly enumerate exceptional inputs.

[Sea Islands, printed page 12-118](https://docs.amd.com/api/khub/documents/YO8RUh~LIQ5Cx3M_Kq9qkg/content)
identifies this opcode as a replacement for legacy FLT_TO_UINT4. The legacy
helper does not resolve the current rounding rule; interpreting it as ordinary
U32 conversion plus a mask conflicts with the modern byte-saturation rule.

Unlike TRIG, LLVM 23.1.6 retained all 14 tested byte-conversion calls under both
InstCombine and O3; code generation emitted the instructions. It supplies no
numerical oracle here. Test values were -1, -0, +0, 0.5, 1.5, 2.5, 254.5, 255,
255.5, 256, both infinities and quiet/signaling NaNs.

To finish, obtain a precise rounding/special-value contract or original RDNA2
captures over those values, adjacent halfway floats, all four byte positions,
selectors 4 and 0xffffffff, asymmetric preserved bytes, aliasing and modes.
This opcode remains rejected rather than choosing an unverified rounding rule.

## Validation and remaining evidence

The native tests use literal compiler-derived answers, register aliases and
EXEC masks, plus 98,304 runtime input combinations checked against the separately
produced LLVM answers. API and shader validation are enabled by:

```sh
./scripts/validate-arithmetic.sh
```

The decoder's exact LLVM encoding test covers all three opcodes, including the
two still rejected. The coverage map counts the bounded TRIG subset only.
No external emulator implementation was used.

Hardware evidence for remaining questions should record GPU/ISA identity,
driver/compiler, instruction bytes, exact inputs/output bits and numerical
modes. Other-architecture results are supporting evidence, not RDNA2 proof.
Apple Metal cannot execute AMD opcodes directly; local Metal/reference agreement
alone cannot settle an unknown AMD contract.
