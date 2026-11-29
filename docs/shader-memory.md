# Bounded shader byte memory

The first five S3.5 batches add 250 desktop gfx1030 encoding forms: 22 GLOBAL
transfers, 22 FLAT transfers, 22 SCRATCH transfers and 52 integer atomics, plus 82 local-memory forms and 50 additional buffer forms. This is an executable synthetic compute
contract, not general guest addressing or Xbox compatibility. Independent
semantic acceptance remains pending.

## Forms

GLOBAL and FLAT support opcodes 8–15 (unsigned/signed byte and halfword,
dword and two/three/four dword loads), 24–31 (byte/halfword/dword and
multiword stores, including high-half byte/halfword stores), and 32–37
(byte/halfword loads into either destination half). SCRATCH supports the same transfer opcodes (8–15 and 24–37).
D16 loads retain the opposite destination half. Signed byte D16 loads
sign-extend to 16 bits; ordinary signed loads extend to 32 bits.

## Integer atomic forms

GLOBAL and FLAT each support 26 integer atomic forms: 32-bit SWAP, CMPSWAP,
ADD, SUB, signed/unsigned MIN/MAX, AND, OR, XOR, INC and DEC, plus 64-bit
SWAP, CMPSWAP, ADD, SUB, signed/unsigned MIN/MAX, AND, OR, XOR, INC and DEC. This is 52 forms; return and nonreturn modes
are both supported but do not add separate inventory counts.

GLC selects whether the original memory value is returned. A returning atomic
owns its complete pending destination range until VM completion; a nonreturning
atomic requires VSCNT completion. FLAT additionally requires LGKM completion.
Inputs are captured before memory or destinations change, including when
sources overlap the return range. Compare-and-swap takes replacement first,
then comparison; its 64-bit form reads four consecutive source VGPRs. ADD/SUB
wrap at the operation width. INC resets to zero at or above its unsigned limit;
DEC resets to the limit when the old value is zero or above that limit.

All atomic addresses remain inside the lane's exclusive 64-byte GLOBAL window;
FLAT aliases that window. The compiler uses integer read-modify-write expressions
on its private byte array. This implements atomic instruction results only
under exclusive addressing: it does **not** provide shared-address atomicity,
inter-lane contention, device atomic scopes or cache coherence. Four-byte
alignment and complete 4/8-byte span validation apply. Floating-point atomics,
CSUB and unsupported flags are rejected.

## Exclusive local memory

The initial DS subset supports opcodes 0–13, 32–44, 54 and 57–60: 32-bit integer
updates with and without old-value returns, a dword write, and dword or
signed/unsigned byte/halfword reads. RSUB subtracts memory from its operand.
MSKOR clears DATA0 mask bits then ORs the entire DATA1 value; DATA1 is not
masked. Signed reads extend to 32 bits.

A program containing DS operations selects a separate interpretation of the
same 24-word frame: the first 64 bytes initialize an **exclusive local-memory
slice per logical lane**, and the final 32 bytes are preserved. Output returns
the complete frame. DS and GLOBAL/FLAT/SCRATCH operations cannot be mixed.
This is a restricted LDS execution subset; it does not implement shared
workgroup storage, cross-lane addressing, contention or barriers.

The gfx1030 DS encoding uses OP bits 25:18, GDS bit 17 and reserved bit 16,
confirmed against the pinned AMD machine-readable inventory and LLVM assembly.
The older guide's Table 94 shows different field positions; those are not used
for gfx1030 decoding.

DS addresses use v2 (initially zero), updated only by constant moves, plus
unsigned byte OFFSET0. The complete naturally aligned access must fit 64
bytes. Single-access forms require OFFSET1 zero; GDS and unused operand fields must be zero. Data and return
registers are v3–v255; MSKOR captures both data registers before any write,
including when either overlaps the return register. Every DS operation,
including nonreturning writes, requires LGKM completion before another
transfer or termination. Returned registers cannot be consumed or overwritten
before completion; nonreturning sources may be changed after issue.

## Wide, paired and D16 local memory

The next 50 DS forms add opcodes 14, 16, 30, 31, 45, 46, 48, 55;
64–78 and 80; 96–110, 112, 118, 119; and 160–167. They cover 64-bit
integer updates and reads/writes, 32/64-bit compare-and-store and exchange,
paired transfers, byte/halfword stores and D16 transfers.

A 64-bit value occupies consecutive VGPRs, low word first; odd starts are
allowed, but every source and result word must fit v3–v255. Paired 64-bit
returns occupy four VGPRs. All pending result words are unreadable and cannot
be overwritten until LGKM completion. Inputs and both original memory values
are captured before any memory or register write. Compare-and-store takes
DATA0 as comparison and DATA1 as replacement, opposite to the GLOBAL/FLAT
compare-and-swap ordering. Returning updates expose the original memory value.

Paired operations use independently checked OFFSET0/OFFSET1 values multiplied
by their element width (4 or 8 bytes), then added to known v2. Both naturally
aligned spans must fit the 64-byte slice. Offset order may be reversed; equal
offsets reject because the hardware's collapsed-access return contract is
outside this subset. This is an admission restriction, not a claim that equal
offsets are invalid encodings. Single 64-bit accesses require eight-byte alignment.

D16 reads retain the opposite half of an initialized destination. Signed byte
reads extend to 16 bits before replacing the chosen half. High-half stores
select the source's upper half; byte stores use its low eight bits after that
selection. Ordinary byte/halfword stores preserve neighboring bytes.

This adds no shared LDS, workgroup barriers, general address-space composition
or floating-point local atomics. The existing host frame and launch rules apply.

## Fixed buffer descriptors

The fifth batch adds 50 MUBUF forms: eight formatted transfers, sixteen further
unformatted transfers and twenty-six integer atomics. The six existing buffer
forms also accept this byte-offset contract without increasing the inventory.
Their original indexed, one-word contract remains available separately.

Buffer programs use the 24-word frame with 64 exclusive buffer bytes and 32
preserved bytes. They cannot mix with the other memory contracts. Four implicit,
immutable resource descriptors alias the same exclusive buffer:

| SGPR range | Format | Channels |
| --- | --- | --- |
| s[0:3] | 32_UINT (20) | X |
| s[4:7] | 32_32_UINT (62) | XY |
| s[8:11] | 32_32_32_UINT (72) | XYZ |
| s[12:15] | 32_32_32_32_UINT (75) | XYZW |

Each descriptor has zero stride and NUM_RECORDS=64, measured in bytes because
stride is zero. Swizzle and thread-ID addition are disabled; component selection
is identity for the declared width and bounds checking is raw. Formatted
instructions require the descriptor matching their component count. This
implements complete unsigned 32-bit component transfers; it does not implement
arbitrary format conversion or runtime descriptor updates. Unformatted and
atomic operations require s[0:3]. No guest SGPR contents are imported.

Only OFFEN is enabled, with v2 supplying a known byte offset and inline zero
SOFFSET. The unsigned 12-bit instruction displacement is added without wrapping.
The entire access must fit the 64-byte window and be naturally aligned up to
four bytes. Out-of-bounds programs reject rather than emulate hardware zero
loads or suppressed writes. IDXEN, LDS, TFE, cache flags and reserved bits reject;
GLC is accepted only to select an atomic's old-value return. Data starts at v3
or later and every source/result word must fit the register bank.

Returning atomics capture all inputs before replacing VDATA with the old memory
value. Compare-and-swap uses replacement then comparison, including four source
words for its 64-bit form. Loads and returning atomics require VM completion;
stores and nonreturning atomics require VSCNT completion. D16 reads preserve the
other initialized half. Source capture, pending spans and exclusive-address
limitations are the same as the earlier byte-memory contract. No cross-lane
atomicity or graphics-stage integration is added.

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

Only plain e32 V_MOV_B32, admitted transfers/atomics, zero-counter waits and a final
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

Remaining work includes general addressing and
resource descriptors, shared memory, atomics, images, barriers/cache visibility,
graphics interfaces, composition with arithmetic/control flow and independent
acceptance. These 250 forms do not close S3.5.

## Public sources

- [AMD RDNA2 ISA guide](https://www.amd.com/content/dam/amd/en/documents/radeon-tech-docs/instruction-set-architectures/rdna2-shader-instruction-set-architecture.pdf), chapters 9 and 12.18: addressing, transfer widths and half-register behavior.
- [AMD machine-readable ISA](https://gpuopen.com/machine-readable-isa/): pinned RDNA2 instruction identities/fields in the repository inventory.
- [LLVM AMDGPU documentation](https://llvm.org/docs/AMDGPUUsage.html): gfx1030 assembler cross-checks and wait-counter context.
