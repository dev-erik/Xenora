# Native Metal multisample research probe

This original probe tests whether Metal can preserve and read distinct samples
in a single-channel multisample texture. It does not decode or execute RDNA2
IMAGE_MSAA_LOAD, establish AMD sample ordering or change instruction coverage.

## Run

Coordinate exclusive GPU ownership, then run with native ARM64 Swift:

```sh
MTL_DEBUG_LAYER=1 MTL_SHADER_VALIDATION=1 \
MTL_SHADER_VALIDATION_ENABLE_ERROR_REPORTING=1 \
MTL_SHADER_VALIDATION_REPORT_TO_STDERR=1 \
swift scripts/probes/metal-msaa.swift
```

Use `--help` for usage without submitting GPU work. Unsupported sample counts
must be reported separately from successful experiments. Allocation, shader,
command and comparison failures must not be presented as capability skips.

## Observed results

On 2026-11-30, Apple M4 Max passed both the producer run and an independent
lead rerun with Metal API and shader validation enabled:

| Sample count | Result | Exact FP32 bit-pattern checks |
| --- | --- | ---: |
| 2 | Passed | 182 |
| 4 | Passed | 364 |
| 8 | Runtime reports unsupported; no work submitted | 0 |

Each supported count draws into a 13×7 R32Float texture, then dispatches one
compute readback. The stored value is `1 + x + 32*y + 1024*sample`, unique for
every tested pixel/sample. The complete successful run checks 546 values.
The CPU readback starts with sentinel bits to expose missing compute writes.

Two scratch-source mutations failed with nonzero exit status and exact mismatch
diagnostics: replacing the read index with sample zero, and suppressing the
last output write. The repository source was not modified for these experiments.
Native ARM64 compilation, `--help`, unknown-argument rejection, architecture
and linked-library checks also passed. No Rust runtime implementation changed,
so the full Rust workspace suite was not rerun for this research-only addition.

Ignored local logs (not included in a fresh checkout):
[baseline](../../artifacts/metal-msaa-final.log),
[sample-zero fault](../../artifacts/metal-msaa-sample-zero.log), and
[missing-write fault](../../artifacts/metal-msaa-missing-last.log).

## Why this experiment matters

A constant-color multisample texture cannot distinguish a correct sample read
from repeatedly reading sample zero. This probe uses distinct values for each
pixel and sample, writes them through a sample-dependent fragment function,
and reads individual samples through a compute shader into CPU-visible memory.
It checks every returned value against independently calculated CPU expectations.

The target-side experiment is separate from the unresolved guest mapping:
GFX10 IMAGE_MSAA_LOAD has DMASK-dependent output width, while LLVM's documented
four-sample grouping optimization targets GFX11 and later. Metal sample indices
cannot establish which sample an RDNA2 fragment ID and destination mask select.
See the [remaining-form inventory](../shaders/memory-final-forms.md).

## Primary sources

- [Apple Metal Shading Language specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf),
  edition 2026-06-04, section 5.5: sample-dependent fragment inputs and execution.
  The texture functions define explicit sample reads on multisample textures.
- [Apple multisample rendering documentation](https://developer.apple.com/documentation/metal/improving-edge-rendering-quality-with-multisample-antialiasing-msaa):
  storing multisample attachments for subsequent compute reads.
- [LLVM image optimizer, pinned revision](https://github.com/llvm/llvm-project/blob/d85d143ad99006a5500b375bd199c087adf7778f/llvm/lib/Target/AMDGPU/AMDGPUImageIntrinsicOptimizer.cpp):
  GFX10's single-channel restriction and the separate GFX11 optimization gate.

No AMD or Xbox hardware comparison is claimed. Native results apply only to
the tested device, format, sample counts and resource path.
