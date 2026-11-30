# Bounded fragment LOD and realtime continuations

Two dedicated backends execute original gfx1030 guest bytes on Metal:
`compile_image_lod` / `NativeCompute::run_compiled_image_lod` and
`compile_clock` / `NativeCompute::run_compiled_clock`. These are bounded research
interfaces. They do not establish full AMD numerical equivalence, Xbox clock
frequency, commercial game execution or independent formal acceptance.

## Fragment LOD query

`IMAGE_GET_LOD` (MIMG opcode 96) returns clamped LOD first, raw LOD second.
The decoder admits normalized DIM2D, DMASK 3, contiguous coordinate/result
pairs, an eight-aligned normal resource span and a normal sampler span.
Unsupported flags, extensions, dimensions, masks and spans reject.

The executable contract is deliberately smaller:

- Resource s[0:7] and sampler s[8:11] identify immutable synthetic bindings.
- The caller supplies exactly 5,461 original R32Float texel words: a complete
  64 × 64 through 1 × 1 mip chain. Texel values do not determine the queried LOD.
- Base mip 0, normalized coordinates, linear minification/magnification/mip
  filtering, clamp-to-edge addressing, zero bias and maximum anisotropy 16.
- A fixed full-screen triangle covers a 16 × 16 target with affine coordinates.
  Orthogonal, axis-aligned, equal-magnitude texel footprints are `2^k`, for integer `k` from −2 through 4.
- LOD clamp choices are [0,6], [0,2] and [1,3]. Exact project expectations are
  `(clamp(k, lower, upper), k)`, including negative raw values.
- Initial v2/v3 contain U/V. Plain vector moves may copy coordinates or retain
  raw constants; the query requires that original U/V provenance in order.
  Sources are captured before an overlapping result pair is written.
- Exactly one query, at most 256 instructions and 2,048 code bytes. VM-zero
  completion is required before consuming/overwriting results or ending.
  LGKM, EXP and store waits do not release those results.
- Four selected ready result/constant registers are returned as raw words for
  every pixel. Coordinate readback, arbitrary gradients, divergent quads,
  zero footprints, fractional LOD and other resource/sampler states reject.

The generated fragment shader calls Metal's actual clamped and unclamped LOD
queries. It does not substitute a host-computed LOD answer. The native backend
checks `supportsQueryTextureLOD`, creates the exact texture and sampler itself,
and preserves raw readback bits with an RGBA32Uint target.

The exact integer-power expectations are an explicit project compatibility
policy, not a claim that every AMD implementation rounds identically. AMD
specifies the result order; Microsoft's public LOD contract and functional
specification describe derivative-based LOD while allowing implementation
latitude. The initial domain avoids zero-gradient behavior and the sampler-cap
ambiguity identified in the [research review](../research/s3-final24-deep-review.md).

## Realtime counter

`S_MEMREALTIME` (SMEM opcode 37) reads a 64-bit realtime counter into an even
normal SGPR pair. Canonical encoding has no other operands or flags. The
separate compiler admits s0…s31, one to 32 logical scalar waves, one to 16 clock
instructions, at most 256 instructions and 2,048 code bytes. Supported surrounding
instructions are scalar 32-bit moves, unsigned addition, XOR, the documented
zero waits and a final END. Two initialized even pairs form each wave's readback.
Branches, vector operations and other memory operations reject.

Each guest clock instruction splits execution into two Metal kernels. The
runtime samples the end of the preceding compute encoder, waits for that
submission to complete, then encodes a GPU resolve into a private counter
buffer. The next GPU kernel consumes that sample and resumes the guest scalar
register file. One scalar capture is broadcast to each logical wave in the
cohort; this is a declared virtual scheduling policy, not native AMD wave timing.

The selected device must be an Apple GPU with stage-boundary timestamp counters.
Apple documents that Apple Silicon GPU timestamps align with system absolute
time, unlike the frequency-varying core-clock domain in the Intel/AMD GPU timestamp domains discussed by Apple.
Xenora preserves the raw Apple timestamp domain. It assigns neither AMD/Xbox
frequency nor a nanosecond unit or epoch to the guest value. `S_MEMTIME` remains
unsupported because its distinct cycle-count behavior is not established by
this route.

Before sampling, the runtime calibrates the GPU/CPU progression ratio through
three paired-timestamp intervals of at least 1 ms. It uses that fixed ratio for
origin-relative and successive local windows of at least 1 ms, admitting a 10%
relative band. Shorter local intervals accumulate into the next window. Ordering
is checked across command gaps. This is a conservative **project admission
guard**, not an AMD accuracy tolerance or proof that every clock discontinuity
is detectable. Calibration and sampling completions over 10 seconds, or whole
runs completing after 30 seconds, reject. These checks are completion-time bounds;
`waitUntilCompleted` has no hard execution timeout. Sleep, reset and persistent
cross-run clock continuity are outside the contract.

CPU/GPU paired timestamps bracket every sampling submission. Only the GPU bounds
are uploaded as validation metadata. Before writing either guest SGPR half, the
continuation rejects zero, all-ones, reversed or out-of-bracket counter values.
The CPU checks only each wave's error word between submissions. It does not read
or inject the guest timestamp then. Counter traces are copied to CPU after the
final continuation for independent replay. Host completion does not discharge
static guest LGKM dependencies: reads, overwrites and END still require the
appropriate guest wait.

Every dispatch uses disjoint retained buffers and immutable compiler metadata.
Native errors propagate. Invalid counters stop guest register updates and cause
an error instead of returning an apparently successful result.

## Validation and sources

`crates/ref/src/image_lod.rs` and `crates/ref/src/clock.rs` independently decode
original bytes. The LOD oracle derives the integer-domain answers without
production helpers. The clock oracle replays scalar operations using the
captured trace; it does not pretend to predict nondeterministic clock values.
Tests also use explicit analytic LOD values and clock-dependent XOR/add results.

Run the CPU, LLVM encoding and native checks with:

```sh
./scripts/validate-memory.sh
```

The native tests require all four Metal validation flags; unsupported capability
is an error, not a skipped result counted as success. Current measurements are
recorded in the [local checkpoint](../testing/local-graphics-checkpoint.md).

Primary references:

- [AMD RDNA2 ISA](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf), §§7.2.3–7.4 and IMAGE_GET_LOD: realtime domain, LGKM dependencies and result ordering.
- [Microsoft LOD instruction](https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/lod--sm4-1---asm-) and [D3D11.3 functional specification](https://microsoft.github.io/DirectX-Specs/d3d/archive/D3D11_3_FunctionalSpec.htm): clamped/raw LOD and allowed footprint latitude.
- [Apple Metal Shading Language specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf), version4.1: fragment texture LOD queries.
- [Apple timestamp alignment explanation](https://developer.apple.com/videos/play/tech-talks/10001/?time=558): Apple Silicon system-time domain and lifecycle caveats.
- [Apple GPU counter resolution](https://developer.apple.com/documentation/metal/converting-a-gpus-counter-data-into-a-readable-format) and [timestamp correlation](https://developer.apple.com/documentation/metal/converting-gpu-timestamps-into-cpu-time): counter format, error sentinel and paired timestamps.

The [deeper research review](../research/s3-final24-deep-review.md) preserves
source pins, alternative routes and measured resolve-order failures. Its probes
are historical mechanism evidence; the dedicated guest tests establish the
new bounded implementation separately.
