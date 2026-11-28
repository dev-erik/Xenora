# Final arithmetic contracts

S3.1 has **480/480 bounded encoding forms** implemented. The final two forms,
lighting multiply and packed-byte conversion, have local CPU and native Metal
validation under the fixed contract below. External reported RDNA2 measurements
support that contract; formal independent acceptance, exhaustive AMD proof and
Xbox hardware agreement remain unestablished.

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

## Lighting multiply: measurement-supported candidate

AMD's [R600 manual, printed page 7-99](https://docs.amd.com/api/khub/documents/_8iTi6Mi8l0HpFCy7MHNEA/content#page=183)
and [Evergreen manual, printed page 9-152](https://docs.amd.com/api/khub/documents/lMd~Rb1b_AOs0nYgx3YxHA/content#page=262)
describe the third source's gating role. The modern
[RDNA2 entry, printed page 170](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf)
does not enumerate the complete numerical behavior.

The original [measurement report #501](https://github.com/boykopovar/AnyPS5/pull/501)
identifies gfx1035 and reports the asymmetric predicate, legacy zero override
and source-0 NaN behavior. It does not identify a complete native capture
GPU/driver configuration. For the candidate's IEEE=1 setting, after input
flushing, let `a`, `b`, `c` denote sources 0, 1 and 2:

1. Return `0xff7fffff` if `b` is exactly negative maximum finite, negative
   infinity or any NaN, or if `c` is NaN or nonpositive.
2. Otherwise, either multiplicand being signed zero produces positive zero,
   including zero times infinity or NaN.
3. Otherwise, a NaN in `a` retains its sign and payload with the quiet bit set.
4. Otherwise, multiply `a` and `b`, with signed infinity/overflow behavior and
   the rounding/flush rule below.

The [denormal report #2046](https://github.com/boykopovar/AnyPS5/pull/2046)
reports 6,907 rows on gfx1036, varying IEEE 0/1 and flushing/preservation.
All three inputs are flushed before the predicate and zero override. For
example, raw `(a,b,c)=(0,0x3f800000,0x00000001)` yields `0xff7fffff` when
inputs flush; `(0x7f800000,0x00000001,0x3f800000)` yields positive zero.
This is external measurement prose, not an independently replayed capture.

Crucially, [the later correction #2839](https://github.com/boykopovar/AnyPS5/pull/2839)
supersedes #2046's claim of tininess before rounding. On Radeon 610M/gfx1036,
wave32, DX10_CLAMP=1, with FP32 flushing, the product is first rounded to a
**24-bit significand with an unbounded exponent**, then flushed to signed zero
if its magnitude is below the minimum normal FP32 value. RNE measurements at
IEEE 0/1 agree. The report explicitly says MULLIT agrees with ordinary multiply
on its 16 measured rows. Discriminating RNE products, with a positive limit:

| Multiplicand bits | Result bits | Distinction |
| --- | --- | --- |
| `0x00800001 * 0x3f7ffffe` | `0x00800000` | Exact-product tininess would incorrectly flush. |
| `0x00800f95 * 0x3f7fe0d9` | `0x00000000` | Ordinary gradual-underflow FP32 rounding would give `0x00800000`; rounding that way and then flushing is incorrect. |

The boundary evidence is sampled, not exhaustive; the native capture runtime
and driver are not fully identified in these MULLIT reports. Comparison-host
driver versions and emulator test passes are not native-capture provenance.

## Packed byte conversion: measurement-supported candidate

AMD's [conversion builtin reference](https://rocm-handbook.amd.com/projects/amd-rocm-optimization-guide/en/docs-1.0.0/compiler-builtins/cross-arch/arithmetic-ref/conversion-packing-builtins.html#builtin-amdgcn-cvt-pk-u8-f32)
establishes saturation to [0,255] and preservation of unselected bytes, with
RDNA2 availability. The ISA selects the byte with source 1's low two bits.
The builtin description does not settle rounding or NaN behavior. LLVM 23.1.6
retained all 14 previously tested calls under InstCombine and O3, so that
experiment supplies no numerical oracle.

[Report #501](https://github.com/boykopovar/AnyPS5/pull/501) reports nearest-even
conversion on gfx1035: 1.5 and 2.5 both become 2, while 3.5 becomes 4; NaNs and
nonpositive values become zero, and values at or above 255 saturate.
[The FLOAT_MODE audit #981](https://github.com/boykopovar/AnyPS5/issues/981)
subsequently reports mode-dependent CVT results on gfx1036; its `1/3` example
omits exact source bits.

[Report #6011](https://github.com/boykopovar/AnyPS5/pull/6011) identifies an RX
6800/gfx1030, AMD Windows driver 32.0.21045.5002, HIP `amdhip64_6.dll`, and
`v_cvt_pk_u8_f32 v10, v4, 0, 0`. It reports 2,133 inputs across 16 configurations:
IEEE 0/1, FP32 denormal fields 0/3 and rounding fields 0–3. Other controls are
DX10_CLAMP=1, denorm16=3, round16=0 and FP16_OVFL=0. Inputs include eighth-step
values, boundary neighbors, infinities, denormals and quiet/signaling NaNs.
Rounding follows the FP32 field: nearest-even, upward, downward or toward zero.
Positive preserved subnormals become 1 only under upward rounding; flushed
subnormals become zero. Examples include `0x3e000000` (0.125) becoming 1 upward,
and `0x00000001` becoming 0/1 upward with denorm32 0/3. Reported infinity results
are +infinity to 255 and -infinity to zero; tested NaNs produce zero. Another
58-source probe covers byte 1 with a nonzero preserved word and all denormal
fields. These are reported examples, not independently paired raw rows.

The original [v3 measurement attachment](https://github.com/user-attachments/files/33453388/anyps5-gpu-probes-v3-gfx1030.json.gz)
was downloaded and its compressed output arrays inspected. Its SHA-256 is:

```text
a6a657001e990c04578785bdc0cd25de1926689108426f162eb94eea72b9699a
```

`pk_u8_rounding` contains 16 records of 2,133 dwords;
`pack_f32_denormal_modes` contains 32 records of 58 rows with four outputs.
Decoded lengths match those dimensions. Corresponding IEEE 0/1 arrays agree.
Only upward rounding changes between flushing/preservation in the first probe:
zero-based rows 1 and 2 change from 0 to 1. The second probe's arrays agree
between denormal fields 1/3 and 2/0.

**Artifact limitation:** `rows` is a count, not an ordered input-bit vector.
The attachment includes mode metadata, outputs and a script hash, but does not
supply that vector. The prose enumeration cannot establish row ordering or exact
NaN payloads. Thus the changed rows cannot independently be mapped to source
bits, and this is not a complete exact-input/output oracle. The generating
script and emulator implementation were not consulted for this analysis.

[Report #10595](https://github.com/boykopovar/AnyPS5/pull/10595) adds gfx1036
measurements on Ryzen 7 9700X integrated graphics, Fedora 44/Linux 7.2.7, ROCm
7.1.1 HSA: 2,148 inputs in 128 configurations spanning IEEE 0/1, wave32/64,
all FP32 denormal/rounding fields, and descriptor versus runtime mode writes.
It reports preservation for denormal fields 1/3 and flushing for 0/2, and
agreement between descriptor and runtime settings. No corresponding raw
attachment was located. This corroborates the candidate without closing the
input-vector gap or proving every binary32 case.

## Candidate implementation scope and validation

The implemented MULLIT and packed-byte subsets cover **compute and integer graphics**, with
all three inputs in VGPRs and default flags/modifiers only. Their fixed numerical
contract is **round-to-nearest-even, FP32 input/output flushing, IEEE=1**.
This does not admit arbitrary guest modes or dynamic mode changes. CVT uses
source 1's low two bits and preserves the other bytes of source 2; its integer
result has no FP32 output-denormal issue. Ordinary EXEC, initialized-register,
resource and source-before-destination requirements still apply.

The implementation uses original integer MSL for byte conversion and the
24-bit-significand product, with an independently derived CPU host-f64
reference. A binary64 product can represent the exact product of two binary32
significands; the reference applies the unbounded-exponent 24-bit
rounding rule before FTZ, rather than cast to gradual-underflow FP32 first.
The reference uses a separately derived binary64 boundary, while the Metal
helper rounds its exact integer product before inspecting the exponent.

External reported hardware measurements support these runtime-value candidates,
but sparse captures do not prove all binary32 inputs. Exact source-capture
provenance, non-default modifiers, broader guest modes and independent
acceptance remain open. Encoding coverage is not full compatibility.

Local Apple M4 Max tests with Metal API and shader validation passed:
47 literal programs, destination/source aliases with inactive EXEC lanes,
21,096 runtime helper cases, and integer graphics using runtime uniforms.
The cases include every byte midpoint and adjacent binary32 values, all four
byte positions, wrapped selectors, preserved exceptional bit patterns, a
special-value cross-product and the MULLIT underflow discriminator. The native
suite contains one host-oracle check and four GPU tests, all executed.

Reproduce the integrated arithmetic validation with:

```sh
./scripts/validate-arithmetic.sh
```

The [local checkpoint](../testing/local-graphics-checkpoint.md#stage-31-final-lighting-and-byte-packing)
records the run and limits. Prior TRIG validation remains separate and uses
compiler-derived answers. Only public measurement prose and raw data were
consulted for the external emulator reports; no external emulator code was
copied, ported or adapted. Apple Metal/reference agreement is local validation,
not AMD or Xbox hardware verification.
