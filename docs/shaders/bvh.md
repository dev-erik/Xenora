# Bounded BVH box intersections

This contract covers the FP32 box-node subset of RDNA2's
`IMAGE_BVH_INTERSECT_RAY` and `IMAGE_BVH64_INTERSECT_RAY`.
It is not a complete ray-tracing implementation or evidence of Xbox execution.

## Source evidence

The RDNA2 ISA guide, sections 8.2.10 and 12.16, defines instruction operands,
four-word returns and the four-SGPR resource descriptor. Additional public AMD
sources resolve node layout and pointer interpretation:

- [FP32 node layout](https://github.com/GPUOpen-Drivers/gpurt/blob/7b226d48b46b7e92fec3b9ecc5712e5bf2bf3dd9/src/shadersClean/common/gfx10/BoxNode1_0.hlsli): a 128-byte node, four child pointers followed by four min/max XYZ pairs.
- [Pointer definition](https://github.com/GPUOpen-Drivers/gpurt/blob/7b226d48b46b7e92fec3b9ecc5712e5bf2bf3dd9/src/shadersClean/common/ShaderDefs.hlsli): type 5 selects FP32 boxes; the tagged pointer addresses 64-byte units.
- [Intersection and sorting evidence](https://github.com/GPUOpen-Drivers/gpurt/blob/7b226d48b46b7e92fec3b9ecc5712e5bf2bf3dd9/src/shaders/IntersectCommon.hlsl): slab intervals, clipping to the ray extent, nearest-first sorting and invalid children after hits.
- [Invalid-node value](https://github.com/GPUOpen-Drivers/gpurt/blob/7b226d48b46b7e92fec3b9ecc5712e5bf2bf3dd9/src/shadersClean/common/Common.hlsli): `0xffffffff`.
- [Descriptor construction](https://github.com/GPUOpen-Drivers/pal/blob/c5e800072a32f68b6ccc4422936d96167c6e0728/src/core/hw/gfxip/gfx9/gfx9Device.cpp): zero-base tagged addressing and node-count-minus-one size.

The inspected AMD files carry MIT license headers. These are primary research
sources for an original implementation, not copied or ported emulator code.
AMD's software fallback is evidence for the admitted mathematical model; it is
not a complete hardware rounding specification.

## Admitted numerical and resource domain

Use integer origins and box bounds in [-64,64], strictly ordered bounds,
direction and reciprocal direction components of matching +1 or -1, and an
integer ray extent in [1,128]. Reject tangencies and equal clamped hit-entry
distances. These limits make subtraction and multiplication exact in FP32.

The descriptor is exactly `[0, 0x80000000, 0xffffffff, 0x800003ff]`:
zero base, zero box growth, sorting enabled, maximum 42-bit size and type 8.
The adapter binds a private node arena. It checks the entire 128-byte fetch at
`(pointer >> 3) * 64`; it does not dereference a host address. Maximum descriptor
size deliberately excludes unresolved hardware resource-boundary behavior.
BVH64 initially requires a zero upper pointer word. Pointer flags, FP16 nodes,
triangles, alternate sort modes and arbitrary floating-point inputs are outside
this contract.

The GPU must fetch the node, compute intersections and sort results. CPU input
admission must not replace execution with uploaded intersection answers.


## Program and binding interface

`compile_bvh(Architecture::Gfx1030, code, BvhConfig)` produces an immutable
program for `NativeCompute::run_compiled_bvh`. Configuration fixes 32–128 lanes
in multiples of 32, a 128–4096-byte arena in multiples of 64, and four readback
registers. The resource uses s[0:3]. Exactly one BVH query uses VADDR v2;
plain moves, supported zero-count waits and a final END surround it. Four
result registers remain pending until VM zero; other wait domains do not
release them. Overlapping inputs are captured before result writes.

Each `BvhLane` supplies twelve raw words initializing v2–v13. BVH32 uses eleven
query words (pointer, extent, origin XYZ, direction XYZ, inverse XYZ) and a
zero trailing input word. BVH64 inserts a zero high pointer word after its low
word. Pre-query moves may change the consumed values; admission checks those
actual operands. A second query and uninitialized or pending reads are rejected.

The packed input contains four descriptor words, the arena, and sixteen words
per lane: twelve unchanged input words and four output slots. Readback checks
that the descriptor, complete arena and lane inputs are preserved. The arena's
node padding must be zero; child payloads must not equal the invalid sentinel.
The adapter does not follow returned child pointers or traverse a tree.

## Independent known answer

For origin (0,0,0), direction (1,1,1) and extent 16, use four children:
A has bounds [6,7] on all axes; B has [2,3]; C has X/Z [4,5] and Y [8,9];
D has [10,11]. The expected order is B, A, D, invalid. Extent 8 removes D;
extent 1 yields four invalid words. Mirrored directions and child permutations
must produce corresponding geometric results. This exercises memory fetch,
intersection, extent clipping and ordering without exceptional arithmetic.

Local validation and independent acceptance are reported separately in the
[validation checkpoints](../testing/local-graphics-checkpoint.md).
