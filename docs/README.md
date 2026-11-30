# Xenora documentation

## Getting started

Start with the [project README](../README.md) for scope and build commands,
then read the [interface contracts](interfaces.md). Reproduce an
[original guest test program](../experiments/x1/README.md) or run the
[independent validation suite](../tests/validation/README.md) before changing
either path. The [changelog](../CHANGELOG.md) records notable changes.

## Compatibility target

- [Xbox Series X|S compatibility coverage map](xbox-compatibility.md) — Master target, 58 feature areas, known foundations, unresolved Xbox contracts and completion criteria. Its PS5 compatibility inventory does not define this Xbox target.

- [Compatibility feasibility research](research/compatibility-feasibility.md) — Public findings, architecture alternatives, eight prioritized research tasks and validation limits.

- [Final arithmetic contracts](research/remaining-arithmetic.md) — Bounded TRIG, lighting multiply and byte packing; numerical evidence and remaining mode limits.

## Architecture and technical design

- [Original guest graphics calls](graphics-call-v1.md) — Versioned synthetic resource, pipeline, transfer and command descriptors.
- [Interface contracts](interfaces.md) — Translated shader stages, guest services, native command submission, and synthetic textures.
- [Fixture memory model](adr/0003-demo-memory-model.md) and [CPU boundary](adr/0004-cpu-boundary.md) — Buffer bindings, guest address translation, and dependency direction.

- [WRITELANE constant-data plan](superpowers/plans/2026-11-27-writelane-constants.md) — Scope and validation for inline and literal lane-write data.
- [Explicit Wave64 compute plan](superpowers/plans/2026-11-27-wave64-compute.md) — Implemented complete-wave configuration, 64-bit masks and half-wave transfer rules, with independent native validation and remaining limits.

- [Full S3 roadmap and effort map](shaders/stage3-roadmap.md) — All shader stages, remaining work packages and shared prerequisites.

## Native Metal graphics

- [Bounded trigonometric preprocessing](testing/local-graphics-checkpoint.md#stage-31-bounded-trigonometric-preprocessing) — Exact compiler-oracle and native compute results for TRIG segments 0–2; broader semantics remain open.


- [Full-word MAD16 literal validation](testing/local-graphics-checkpoint.md#stage-31-increment-full-word-mad16-literals) — Negative and shared literals with operand-specific widths, native checks and pending independent review.

- [Signed addition and byte permutation](testing/local-graphics-checkpoint.md#stage-31-increment-signed-addition-and-byte-permutation) — New bounded arithmetic forms, native validation commands and pending independent acceptance.

- [Signed subtraction validation](testing/local-graphics-checkpoint.md#stage-31-increment-signed-subtraction-saturation) — Bounded S3.1 arithmetic, wrapping and saturation cases, with separate review status.

- [Bounded resource dependencies](interfaces.md#bounded-resource-dependency-contract) — Version selection, failure/lifetime rules and [acceptance checklist](superpowers/plans/2026-11-27-resource-graph-acceptance.md).

- [Four-queue resource graphs](interfaces.md#four-queue-graph-increment) — Expanded opt-in queue admission, recovery and [increment checklist](superpowers/plans/2026-11-27-four-queue-graphs.md).

- [Guest resource synchronization](graphics-call-v1.md#explicit-guest-resource-synchronization) — Packed texture/buffer bindings and atomic import/export; [completion plan](superpowers/plans/2026-11-27-guest-synchronization.md).

- [Guest-backed image sources](graphics-call-v1.md#guest-backed-buffer-image-sources) — Checked submission-time buffer snapshots for pitched, mip/array and typed transfers; [implementation plan](superpowers/plans/2026-11-27-guest-image-sources.md).

- [Descriptor tables and runtime indexing](descriptor-tables.md) — Immutable recorded revisions, four-slot bindings, selector rules and validation commands.

- [Selected shader storage](graphics-call-v1.md#bounded-shader-storage-views) — Ordered pixel-address stores, exact prior contents and atomic full-root publication.

- [Writable attachment transactions](graphics-call-v1.md#writable-attachment-views-and-complete-root-transactions) — Selected color/depth rendering, complete-root publication and admission limits.

- [Array-range descriptors](graphics-call-v1.md#array-range-descriptors-and-selected-2d-children) — Nested layer/mip ranges and independently retained 2D children; [implementation plan](superpowers/plans/2026-11-26-array-range-views.md).

- [Typed resource formats and roles](resource-formats.md) — Finite format matrix, native selected-view color Load, representation rules and exclusions.
- [Selected color-view Load plan](superpowers/plans/2026-11-26-selected-color-loads.md) — Immutable render/copy composition and remaining writable-view integration.

- [Multi-node queued graphs](interfaces.md#opt-in-multi-node-queued-graphs) — Bounded transitive dependencies, exact resource versions and legacy backend limits.

- [Translated offscreen stages](interfaces.md#translated-offscreen-stages) — Translated vertex and pixel stages for the bounded gfx1030 subset.
- [Blend and depth passes](interfaces.md) — Native blend and depth graphics passes with per-draw state.
- [Apple GPU evidence](research/apple-gpu.md) and [host lab record](research/host-lab.md) — Observed behavior and historical floating-point results.

## RDNA 2 decoding and shader translation

- [Fragment LOD and realtime continuations](shaders/lod-clock.md) — Exact bounded fragment policy, GPU timestamp scheduling, independent replay and remaining clock limitations.
- [Bounded BVH box intersections](shaders/bvh.md) — Primary AMD layout evidence, exact numerical subset and private arena binding for the two ray-intersection forms.
- [Horizontal image experiments](testing/horizontal-image-experiments.md) — Offline exact-byte plans and readback classification for five unresolved forms; AMD execution is still required.
- [Native Metal multisample research probe](testing/metal-msaa-probe.md) — Distinct per-sample writes and explicit reads; guest sample mapping remains unresolved.
- [Native Metal LOD research probe](testing/metal-lod-probe.md) — Reproduce fragment LOD queries; this research does not count as guest instruction support.
- [Deep review of the final 24 forms](research/s3-final24-deep-review.md) — Tested timestamp continuations, bounded LOD compatibility and a discriminating RDNA2 MSAA experiment.
- [Final shader-memory forms](shaders/memory-final-forms.md) — The final 45-form inventory, required runtime work and unresolved semantic evidence.

- [Control, wave and memory scope](shaders/control-wave-memory.md) — S3.2/S3.4/S3.5 boundaries, implemented subsets, wave/lane-first execution order and architectural closure requirements.

- [GPU-produced geometry](interfaces.md#gpu-produced-geometry-in-queued-draws) — Exact queued buffer versions, guarded GPU gathering and atomic validation failure.
- [Bounded graphics countdowns](interfaces.md#bounded-countdown-loops-in-original-graphics-stages) — Original unsigned and signed-positive constant/MIN-bounded nested loops and early exits, typed carried values, native evidence and explicit admission limits.
- [Instruction coverage](shaders/instruction-coverage.md) — Desktop gfx1030 instruction forms, operand limits, and CPU and GPU results.
- [Semantic coverage](shaders/semantic-coverage.md) — Generated per-family counts of identified, declared, decoded, lowered and verified gfx1030 forms.
- [Canonical integer e64 aliases](shaders/vop3-aliases.md) — Alternate encodings, source operands and integer saturation modes.
- [Scalar bit operations and conditional writes](shaders/scalar-conditional.md) — Masked bit updates/tests, lazy conditional writes and loop state.
- [SOP2 scalar ALU](shaders/scalar-alu.md) — Supported scalar arithmetic, bitwise and half-word packing forms, their SCC rules and sources.
- [Semantic registry](shaders/semantic-registry.md) — How to add an instruction form: registry fields, validation, generation and the independence rule.
- [Complete shader conversion checklist](shaders/shader-checklist.md) — Every pinned RDNA2 form, family summaries, Stage 3 planning map and generated conversion graphic.
- [Vector products, bitfields and three-source integer arithmetic](shaders/vop3-integer.md) — Checked VOP3 sources, scalar-bus limits and bit-preserving lowering; including multiply-add and packed absolute differences.
- [Integer vector unary instructions](shaders/vector-unary.md) — Bit operations, scan sentinels, sources and preserved execution state.
- [Vector comparisons and execution masks](shaders/vector-compare.md#current-contract-final-carry-and-borrow-forms) — All 419 inventoried S3.3 forms now have bounded implementations (1405/1465 overall after the latest memory/interface additions). The last seven add unsigned carry/borrow arithmetic; static EXEC, fixed VCC and plain VGPR limits apply. Broader integration and independent acceptance remain open; see the [checkpoint](testing/local-graphics-checkpoint.md#stage-33-final-carry-and-borrow-forms).
- [Bounded shader byte memory](shader-memory.md) — S3.5 reaches 487/509 bounded forms, including queued GWS synchronization, GLOBAL ADDTID, explicit parameter interpolation, a single-active-lane ordered-counter domain, shared LDS counters/barriers and paired e64 interpolation, alongside 2D gathers, thread-ID addressing, bounded cache/wait controls, fixed point sampling, finite-normal floating updates, fixed 1D images, typed/packed buffers, wave-uniform scalar loads, larger local frames and fixed-descriptor buffer transfers, exclusive-window integer atomics and local-memory operations, host frame layout, operand restrictions, synchronization and validation script.
- [Metal Shading Language generation](shaders/msl.md) and [independent CPU reference](shaders/reference-interpreter.md) — Translation rules and separate CPU execution models.

## Guest CPU and runtime experiments

- [Guest experiment guide](../experiments/x1/README.md) — Bounded x86-64 execution, executable loading, experimental services, native compute, and offscreen rendering.
- [x86-64 instruction registry](cpu/instruction-registry.md) — Shared decoder, generated tables, semantics, native lowering and how to add a verified instruction form.
- [Runtime service registry](runtime/registry.md) and [generated coverage](runtime/services.md) — Import resolution, typed Win64 adapters and how to add a tested service.
- [Guest CPU research](research/cpu-boundary.md) — Public specifications and unresolved console requirements.
- [Synthetic import fixtures](../tests/compat_fixtures/README.md) — Reproducible PE32+ builds and expected service behavior.

## Testing, validation, and benchmarks

- [Engineering progress](progress.md) — Verification commands, metric definitions, and open release gates.
- [Integrated Stage 2 acceptance](testing/stage2-integrated-acceptance.md) — Seven resource contracts, cross-workstream evidence and final acceptance limits.
- [Register pairs and fused arithmetic](testing/local-graphics-checkpoint.md#stage-31-batch-register-pairs-and-fused-arithmetic) — Fifty bounded forms and their validation scope.
- [Normalized packing, scalar pairs and trigonometry](testing/local-graphics-checkpoint.md#stage-31-batch-normalized-packing-scalar-pairs-and-trigonometry) — Fifty bounded forms and their validation scope.
- [Fifty math, scaling and cube forms: local validation](testing/local-graphics-checkpoint.md#stage-31-batch-fifty-math-scaling-and-cube-forms).
- [Float selection and additional conversions](testing/local-graphics-checkpoint.md#stage-31-batch-float-selection-and-additional-conversions) — Twenty forms with signaling-NaN, signed-zero, alias and mask checks.
- [Float conversions and decomposition](testing/local-graphics-checkpoint.md#stage-31-batch-float-conversions-and-decomposition) — Twenty forms with rounding-boundary, saturation and native validation.
- [Binary16 rounding and exponents](testing/local-graphics-checkpoint.md#stage-31-batch-binary16-rounding-and-exponents) — Ten forms with exhaustive binary16 checks and retained-half writes.
- [FP32 rounding and signed-nibble conversion](testing/local-graphics-checkpoint.md#stage-31-batch-fp32-rounding-and-signed-nibble-conversion) — Fixed numerical contract, exponent sweep and native readbacks for ten encoding forms.
- [Halfword ternaries and integer packing](testing/local-graphics-checkpoint.md#stage-31-batch-halfword-ternaries-and-integer-packing) — Ten arithmetic forms, retained destination bits, saturation and native validation.
- [Byte conversions and signed-halfword validation](testing/local-graphics-checkpoint.md#stage-31-batch-byte-conversions-and-signed-halfwords) — Exhaustive byte values, exact FP32 bits and native evidence for ten forms.
- [Retained-half integer arithmetic validation](testing/local-graphics-checkpoint.md#stage-31-batch-retained-half-integer-arithmetic) — Ten low-half forms, retained destination bits and native Metal evidence.
- [Packed integer dot-product validation](testing/local-graphics-checkpoint.md#stage-31-batch-packed-integer-dot-products) — Signed-width, wrapping and native Metal evidence for six forms.
- [Packed multiply-add validation](testing/local-graphics-checkpoint.md#stage-31-batch-packed-multiply-add) — Default packed halves, native readback evidence and reproduction commands.
- [Local graphics checkpoint](testing/local-graphics-checkpoint.md) — Bounded acceptance, reproducible gates, local results and evidence limitations.
- [Mixed-width multiply-add validation](testing/local-graphics-checkpoint.md#stage-31-increment-width-dependent-mad16-inline-constants) — S3.1 MAD16 inline widths, native readback evidence and reproduction commands.
- [XOR-add and packed-byte arithmetic validation](testing/local-graphics-checkpoint.md#stage-31-increment-xor-add-byte-average-and-masked-differences) — Bounded S3.1 native compute/graphics evidence and reproduction commands.
- [Selective upstream imports](testing/upstream-imports.md) — Source commits, licensing, adaptations and deferred changes.
- [Test inventory comparison](testing/test-inventory.md) — Detect missing or newly ignored Cargo tests across commits.
- [Persistent resource and translated rendering acceptance](testing/x9-acceptance.md) — Pinned upstream tests, native ARM64 results and unsupported cases.
- [Baseline acceptance](testing/phase-02-baseline.md), [Phase 01 assurance](testing/phase01-assurance.md), and [independent reviews](testing/review-log.md) — Candidate-specific results and release findings.
- [Mutation testing](testing/mutation.md) and [benchmark protocol](testing/benchmarks.md) — Test sensitivity, benchmark inputs, and timing requirements.

## Research and engineering decisions

- [Public sources](research/sources.md), [RDNA 2 notes](research/rdna2.md), and [Xbox GPU evidence](research/xbox-gpu.md) — Specifications, evidence scope, and unknown console behavior.
- [Shader inputs](research/shader-containers.md) and [risk register](risk-register.md) — Input provenance and unresolved engineering risks.
- [Synthetic integration and upstream evidence](research/synthetic-integration.md) — Audited source snapshots and remaining commercial startup prerequisites.

## Security, licensing, and contributions

- [Threat model](threat-model.md) and [security reporting](../SECURITY.md) — Execution limits and disclosure instructions.
- [Legal scope](legal.md), [dependency licensing](licenses.md), and [third-party notices](../THIRD_PARTY_NOTICES.md) — Input policy, attribution, and redistribution findings.
- [Contribution guidelines](../CONTRIBUTING.md) — Original authorship, Developer Certificate of Origin sign-off, and evidence requirements.
- [Agent task queue](coordination/agent-tasks.md) — Areas, claiming, leases, upstream sync, verification and the security model for parallel contributors and coding agents.
- [CPU/runtime expansion campaign ledger](coordination/cpu-campaign-ledger.md) — Progress ledger for the Xenora native CPU and runtime compatibility campaign: starting/current commits, completed batches, new forms, verification evidence and the next implementation target.
- [Infrastructure QA ownership](coordination/infrastructure-qa-ownership.md) — Non-overlapping paths for infrastructure and QA tooling.
- [Agent queue smoke evidence](coordination/agent-queue-smoke.md) — Live Actions results from the disposable smoke repository.
- [Infrastructure QA tooling](testing/infrastructure/README.md) — Advisory orchestration, PR validation, benchmark analysis and release checks.

- [Resource-view completion plan](superpowers/plans/2026-11-26-view-completion.md) — remaining S2.4 integration and acceptance criteria.

Shader-indexed array bindings and their validated layer contract are documented in the
[guest graphics call reference](graphics-call-v1.md#shader-indexed-array-sampling).

The latest [relative-register and extended arithmetic checkpoint](testing/local-graphics-checkpoint.md#stage-31-relative-registers-and-extended-arithmetic)
records the fixed operand/numerical subsets and reproducible local validation.
