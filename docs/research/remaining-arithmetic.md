# Three remaining arithmetic contracts

S3.1 remains **477/480**. This investigation adds encoding evidence and clearer
rejection diagnostics, not executable Metal support or independent acceptance.

## Public evidence

Reviewed the [AMD RDNA2 ISA guide, section 12.12](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture),
its machine-readable instruction inventory, and
[LLVM gfx1030 operand syntax](https://rocm.docs.amd.com/projects/llvm-project/en/docs-7.2.3/LLVM/llvm/html/AMDGPU/AMDGPUAsmGFX1030.html).
The inventory's descriptions repeat the relevant omissions in the guide.
The [RDNA1 guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna-shader-instruction-set-architecture.pdf)
also leaves the byte conversion helper unspecified; cross-generation similarity
alone cannot establish RDNA2 numerical behavior. No external emulator code was
used to derive an implementation.

LLVM 23.1.6 on the native ARM64 host confirms these default encodings. Words are
shown as host-order hexadecimal; instruction bytes are little-endian.

| Instruction | First word | Second word |
| --- | --- | --- |
| `v_mullit_f32 v8, v1, v2, v3` | `d5500008` | `040e0501` |
| `v_cvt_pk_u8_f32 v8, v1, v2, v3` | `d55e0008` | `040e0501` |
| `v_trig_preop_f64 v[8:9], v[1:2], v3` | `d5740008` | `02020701` |

These are assembler checks only. LLVM accepting an instruction does not validate
its numerical result. The decoder now names the unresolved contract for each
complete instruction and reports truncation when its second word is incomplete.
None is counted as decoded/executable in the status registry or coverage map.

## Lighting multiply: V_MULLIT_F32

The public guide describes a product with a zero override and mentions alternate
NaN, infinity and overflow rules without specifying the complete rules. Its
formula uses two sources, whereas both the XML inventory and LLVM expose three
floating-point sources. Treating the third input as unused is therefore an
unverified assumption. Ordinary multiplication or the existing legacy multiply
cannot be substituted on this evidence.

Resolve source-three participation first: hold the first two inputs at 2 and 3,
and vary the third across negative, zero, positive, infinity and NaN values.
Then cover signed zero in either multiplicand, both infinity signs, quiet and
signaling NaNs in every source, finite overflow, minimum normal and subnormal
inputs. Record exact result bits and mode settings; approximate float equality
would hide the NaN/sign differences that are at issue.

## Packed byte conversion: V_CVT_PK_U8_F32

The byte selection and preservation rule is clear: select the low two bits of
the second source and replace only that byte in the third source. The helper
converting the first source to a byte does not specify rounding, out-of-range
values or exceptional inputs. The separate `V_CVT_U32_F32` description specifies
saturation and NaN handling for that instruction; it does not establish that
converting to U32 and masking or clamping gives the byte instruction's result.

Discriminating inputs: -1, negative zero, 0, 0.5, 1.5, 2.5, 254.5, 255, 255.5,
256, both infinities, both NaN classes and subnormals. Also test the adjacent
representable floats around each halfway point. Use all four byte positions and
selectors 4 and 0xffffffff to check masking. Preserve an asymmetric seed such
as 0xa5c37e19, and test destination/source overlap. Repeat under each supported
rounding/denormal mode before asserting mode independence.

## Trigonometric preprocessing: V_TRIG_PREOP_F64

The guide specifies extraction of a 53-bit segment from 2/pi, exponent-dependent
alignment, truncation rounding and extra scaling for large exponents. Several
details need an authoritative interpretation or an independent numerical oracle:

- The packed 2/pi constant's bit numbering and location of its binary point.
  Reading the displayed left shift and low-bit mask as an ordinary integer
  operation does not by itself establish the intended fractional segment.
- The description masks the selector to five bits; the pseudocode uses the
  unmasked source. Test selectors 0, 1, 22, 23, 31, 32 and 0xffffffff.
- The prose uses a strict large-exponent comparison while the pseudocode is
  inclusive at biased exponent 1968. Test both sides and equality.
- Extraction beyond the displayed 1201-bit table, special inputs and subnormal
  rounding need explicit answers rather than an assumed padding convention.

Sweep raw biased exponents 0, 1, 1076, 1077, 1078, 1967, 1968, 1969, 2046 and
2047, changing sign and mantissa independently. A separately generated high
precision 2/pi constant can check a proposed mathematical model, but cannot
prove that the model matches the instruction's table alignment or edge policy.

## Evidence required to implement

Either a sufficiently precise public AMD clarification or raw results from an
original test kernel on RDNA2 hardware can resolve these questions. Hardware
records must include GPU/ISA identity, driver/compiler, exact input/output bits,
assembly bytes and numerical modes. Results from other architectures or from a
translated Metal shader are not an RDNA2 oracle. No such numerical hardware
capture was performed in this investigation; Apple Metal cannot execute these
AMD opcodes directly.

Once resolved, implement decoder/IR admission, independently authored reference
semantics, Metal translation and native readback tests. Cover retained bytes,
pair writes, aliasing, masks and pending resources, then update coverage counts.
Do not replace an unresolved result with a silent default or count a chosen
project policy as established RDNA2 behavior.

## Reproduce current checks

```sh
CARGO_BUILD_TARGET=aarch64-apple-darwin CARGO_BUILD_JOBS=2 \
  cargo test -p xenora-decoder --test unresolved_arithmetic -- --include-ignored
```

The explicit LLVM test requires `/opt/homebrew/opt/llvm/bin/llvm-mc`. The ordinary
CPU suite includes rejection and truncation tests; the LLVM check is ignored
unless requested. It deliberately does not generate purported numerical answers.
