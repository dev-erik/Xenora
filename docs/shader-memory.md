# Bounded shader byte memory

The first S3.5 batch adds 50 desktop gfx1030 encoding forms: 22 GLOBAL,
22 FLAT and six SCRATCH loads. This is an executable synthetic compute
contract, not general guest addressing or Xbox compatibility. Independent
semantic acceptance remains pending.

## Forms

GLOBAL and FLAT support opcodes 8–15 (unsigned/signed byte and halfword,
dword and two/three/four dword loads), 24–31 (byte/halfword/dword and
multiword stores, including high-half byte/halfword stores), and 32–37
(byte/halfword loads into either destination half). SCRATCH supports 8–13.
D16 loads retain the opposite destination half. Signed byte D16 loads
sign-extend to 16 bits; ordinary signed loads extend to 32 bits.

## Host and guest contract

Each logical lane consumes and produces **24 u32 words**. Words 0–15 are
64 global bytes; words 16–23 are 32 private scratch bytes. The byte order is
little-endian. Input initializes both regions; output returns the complete
frame, preserving untouched bytes. Call `NativeCompute::run_compiled_words`
with compiled shaders; `CompiledShader::memory_frame_words()` returns 24.
The existing one-word ABI remains in use for programs without these forms.

GLOBAL/FLAT addresses use immutable v[0:1], representing a lane's disjoint
64-byte global window. FLAT resolves only to that global window and aliases
GLOBAL. SCRATCH uses v2, initially zero, plus its immediate displacement.
Only an immediate V_MOV_B32 may update v2. Transfer data uses v3–v255;
complete multiword spans must fit. Global base registers v0/v1 cannot be read as data; v2 may be copied to a data VGPR.
SGPR address bases, caches/modifiers, LDS destinations, other apertures and
cross-lane memory access are rejected.

The full access must fit its region. Alignment is the smaller of access
width and four bytes; this is a selected DWORD_STRICT-style policy, not a
claim that hardware forbids all unaligned accesses. GLOBAL/SCRATCH offsets
are signed 12-bit values; FLAT admits canonical nonnegative 11-bit offsets.
FLAT bit 11 is ignored by hardware but rejected here as a noncanonical encoding.
Known scratch base plus displacement is checked before translation.

Only plain e32 V_MOV_B32, admitted transfers, zero-counter waits and a final
S_ENDPGM may appear. There is one outstanding transfer at most. Load results
are unavailable until completion; pending destinations cannot be read or
overwritten. Stores capture their source values. GLOBAL/SCRATCH loads require
VM completion; stores require VSCNT completion. FLAT additionally requires
LGKM completion. This conservative FLAT rule is an admission policy; the
implementation does not model asynchronous hardware counters or cache scopes.
Every transfer must complete before another transfer or termination.

Wave32 may use partial populations. Full-wave requests count logical frames,
not host words; Wave64 requires complete 64-lane populations. Existing
1–4096-word and 1024-byte program limits apply. The Metal kernel has one
active invocation per 24-word frame, operates on a private byte array, then
writes its disjoint output frame. This preserves the admitted aliasing and
ordering contract; it does not implement shared global memory.

## Validation and remaining work

Run `./scripts/validate-memory.sh` on native ARM64 macOS. Tests include raw
encoding/LLVM checks, an independently implemented byte reference, boundary
transfers, signed loads, half preservation, multiword access and native Metal
readback. Metal API and shader validation are required. The generated
[coverage map](shaders/shader-checklist.md) records bounded implementation
separately from acceptance.

Remaining work includes the other SCRATCH forms, general addressing and
resource descriptors, shared memory, atomics, images, barriers/cache visibility,
graphics interfaces, composition with arithmetic/control flow and independent
acceptance. These 50 forms do not close S3.5.

## Public sources

- [AMD RDNA2 ISA guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf), chapters 9 and 12.18: addressing, transfer widths and half-register behavior.
- [AMD machine-readable ISA](https://gpuopen.com/machine-readable-isa/): pinned RDNA2 instruction identities/fields in the repository inventory.
- [LLVM AMDGPU documentation](https://llvm.org/docs/AMDGPUUsage.html): gfx1030 assembler cross-checks and wait-counter context.
