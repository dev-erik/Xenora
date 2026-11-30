# Native Metal LOD research probe

This original research tool exercises Metal's fragment texture LOD queries. It
is not a guest compiler test and does not add IMAGE_GET_LOD support or change
instruction coverage. No AMD/Xbox hardware comparison has been performed.

## Run

Coordinate exclusive GPU ownership first. Use native ARM64 Swift from the
installed Xcode toolchain; no additional dependencies are required:

```sh
MTL_DEBUG_LAYER=1 MTL_SHADER_VALIDATION=1 \
MTL_SHADER_VALIDATION_ENABLE_ERROR_REPORTING=1 \
MTL_SHADER_VALIDATION_REPORT_TO_STDERR=1 \
swift scripts/probes/metal-lod.swift
```

`--help` prints usage without creating a Metal device or submitting GPU work.
The probe rejects non-ARM64/Rosetta execution, unavailable Metal devices and
`supportsQueryTextureLOD=false` with a diagnostic and nonzero exit status.
Allocation, pipeline creation, command failure and numerical mismatches also
fail; unsupported hardware is not reported as a passing or skipped test.

## Experiment and observed result

A fullscreen triangle interpolates affine normalized coordinates over a 16×16
render target. A real 64×64 R32Float texture has all seven mip levels initialized.
Each fragment writes native `calculate_clamped_lod`, `calculate_unclamped_lod`,
and the two measured derivative lengths scaled into texel units to RGBA32Float.
There is no uploaded answer buffer.

The 21 draws cross isotropic footprints `2^k`, for `k=-2…4`, with sampler LOD
clamps `[0,6]`, `[0,2]`, and `[1,3]`. The sampler uses normalized coordinates,
linear min/mag/mip filtering, clamp-to-edge addressing and anisotropy1. The
texture has base mip0; no bias is supplied. Every pixel is compared using exact
Float equality against `[clamp(k,min,max), k, 2^k, 2^k]`.

On 2026-11-30 the original scratch probe completed **21 draws / 5,376 pixels**
on Apple M4 Max, with Metal API and GPU validation enabled. Every comparison
passed. The original log is preserved at
[`artifacts/metal-lod-probe-original.log`](../../artifacts/metal-lod-probe-original.log)
(ignored local artifact, not guaranteed to exist in a fresh checkout).
The lead reran the repository version, including its CLI and failure checks,
with exit status0: all **21 draws / 5,376 pixels** passed again. The final log is
[`artifacts/metal-lod-probe-final.log`](../../artifacts/metal-lod-probe-final.log).
These results verify Metal API query numerics for this device and experiment,
not AMD instruction numerics or behavior on other GPUs.

## Primary evidence and limits

- [Apple Metal Shading Language specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf),
  edition 2026-06-04, pp.242 and250: both queries require fragment execution;
  the clamped query includes sampler and mip-range bounds. The URL is mutable;
  the edition identifies the text consulted. Its additional statement about an
  anisotropy-value cap does not describe the observed LOD4 result with
  anisotropy1. Do not extrapolate that wording into an implementation rule.
- [AMD RDNA2 ISA](https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture):
  IMAGE_GET_LOD returns clamped then raw F32 LOD. The sampler descriptor includes
  bias, LOD limits and anisotropy state.
- AMD LLPC pinned at `40cb8d95ad8d6f7f1652e3fd47d39667594cce08`:
  [ImageBuilder.cpp](https://github.com/GPUOpen-Drivers/llpc/blob/40cb8d95ad8d6f7f1652e3fd47d39667594cce08/lgc/builder/ImageBuilder.cpp#L1539)
  emits normalized GET_LOD with DMASK3 and image/sampler descriptors, without
  explicit gradients. It delegates the nonzero LOD calculation to hardware.
  [SPIRVReader.cpp](https://github.com/GPUOpen-Drivers/llpc/blob/40cb8d95ad8d6f7f1652e3fd47d39667594cce08/llpc/translator/lib/SPIRV/SPIRVReader.cpp#L7835)
  maps the query through that builder and applies a raw-result workaround for
  zero derivatives. This probe deliberately uses nonzero derivatives.
- [Khronos Vulkan texture equations, tag v1.3.280](https://github.com/KhronosGroup/Vulkan-Docs/blob/v1.3.280/chapters/textures.adoc):
  normalized derivatives are scaled by texture dimensions; scale factors feed
  logarithmic LOD, bias and clamps. Permitted scale-factor approximations mean
  this API-to-AMD evidence chain does not prove bit-exact RDNA2 results.

Actual Metal execution is demonstrated. Exact guest equivalence remains an
open research question. Matching API names and exact results on this Metal
probe are insufficient to count a supported guest instruction. Broader
coordinates, divergent participation, zero gradients, bias, anisotropic footprints and other anisotropy settings, and
alternative sampler/texture-view states remain outside this experiment.


## Isotropic-footprint experiment with maximum anisotropy16

The optional `--anisotropy16` argument changes only the sampler's maximum
anisotropy from1 to16. Coordinates remain isotropic and all LOD bounds are at
or below6. This avoids the specification's stated anisotropy-cap ambiguity
within the tested domain without changing expected values or tolerances.

On 2026-11-30 the default and anisotropy16 modes each passed 21 draws / 5,376
pixels on Apple M4 Max with API and shader validation enabled. Both compile
with warnings as errors. See the [deeper research review](../research/s3-final24-deep-review.md#lod-separate-compatibility-policy-from-bit-exact-amd-equivalence)
for the proposed explicit compatibility contract and remaining guest work.
No GET_LOD implementation or AMD equivalence is claimed.
