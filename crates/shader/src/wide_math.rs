// SPDX-License-Identifier: GPL-3.0-or-later
//! Original integer-only FP64 MSL component; no emulator source used.
//! Public reference: AMD RDNA 2 ISA, VOP1 sections 12.8 and VOP3 shifts.
//! Bounded fixed semantics; validation evidence is recorded in the local checkpoint.
//! ABI: unary input a; 32-bit inputs use uint(a). Pair = low | (high << 32).
//! Result low = uint(result), high = uint(result >> 32). 32-bit results have
//! zero high half, including negative I32 results (two's complement low word).
//! Shifts: uint(a) count, b pair input; count masked to six bits.
//! Caller must reject unknown opcodes (default poison is NOT a supported result).
//! Fixed RNE narrowing, exact widening, gradual underflow, saturating truncation
//! to integers (NaN -> 0). No native floating-point operations or double type.
//! NaNs retain sign/payload (high payload bits on narrowing) and are quieted.
//! FREXP follows C semantics for zero/subnormals: zero exponent, signed zero
//! mantissa; subnormals normalized. Infinity mantissa unchanged, exponent zero.
//! FRACT is RNE(x-floor(x)): integral inputs -> +0; infinities -> canonical qNaN;
//! tiny negative inputs may round to 1. These explicit NaN/FREXP choices need
//! independent integration review: ISA pseudocode does not specify every bit.
//! Unsupported: guest MODE rounding/denormal controls, exception flags/traps,
//! IEEE/DX mode differences, CLAMP (including INEXACT enable), OMOD, input
//! ABS/NEG modifiers, EXEC and register validation. Caller owns/rejects these.
//! No claim of equivalence under other guest numerical modes.
pub(crate) const WIDE_MSL: &str = r#"
#include <metal_stdlib>
using namespace metal;

// Highest set bit; only called with nonzero input.
inline uint xenora_wide_top(ulong x) {
    uint p = 0;
    while (x > 1ul) { x >>= 1; ++p; }
    return p;
}
// Unsigned right shift with one RNE rounding, including large distances.
inline ulong xenora_wide_rshift(ulong x, uint n) {
    if (n == 0u) return x;
    if (n > 64u) return 0ul;
    if (n == 64u) return ulong(x > 0x8000000000000000ul);
    ulong q = x >> n;
    ulong r = x & ((1ul << n) - 1ul);
    ulong h = 1ul << (n - 1u);
    return q + ulong(r > h || (r == h && (q & 1ul) != 0ul));
}
// Exact encoding of m * 2^scale, m <= 2^53; all callers are finite/in range.
inline ulong xenora_wide_pack(ulong m, int scale) {
    if (m == 0ul) return 0ul;
    uint p = xenora_wide_top(m);
    int e = int(p) + scale;
    if (e < -1022) return m << uint(scale + 1074);
    return (ulong(e + 1023) << 52) |
           ((p == 53u ? (m >> 1) : (m << (52u - p))) & 0x000ffffffffffffful);
}
inline ulong xenora_wide_int(uint x, bool is_signed) {
    bool neg = is_signed && (x & 0x80000000u) != 0u;
    uint mag = neg ? (~x + 1u) : x;
    return (neg ? 0x8000000000000000ul : 0ul) | xenora_wide_pack(ulong(mag), 0);
}
inline ulong xenora_wide_to_int(ulong a, bool is_signed) {
    uint ex = uint((a >> 52) & 2047ul);
    ulong f = a & 0x000ffffffffffffful;
    bool neg = (a >> 63) != 0ul;
    if (ex == 2047u && f != 0ul) return 0ul;
    if (!is_signed && neg) return 0ul;
    int e = int(ex) - 1023;
    if (e < 0) return 0ul;
    ulong limit = is_signed ? (neg ? 0x80000000ul : 0x7ffffffful) : 0xfffffffful;
    ulong mag = e >= 32 ? limit : ((f | 0x0010000000000000ul) >> uint(52 - e));
    if (mag > limit) mag = limit;
    return ulong(neg ? uint(0u - uint(mag)) : uint(mag));
}
inline ulong xenora_wide_from_f32(uint a) {
    ulong sign = ulong(a & 0x80000000u) << 32;
    uint ex = (a >> 23) & 255u;
    uint f = a & 0x007fffffu;
    if (ex == 255u) return sign | 0x7ff0000000000000ul |
        (f != 0u ? ((ulong(f) << 29) | 0x0008000000000000ul) : 0ul);
    if (ex == 0u) return sign | xenora_wide_pack(ulong(f), -149);
    return sign | (ulong(ex + 896u) << 52) | (ulong(f) << 29);
}
inline ulong xenora_wide_to_f32(ulong a) {
    uint sign = uint(a >> 32) & 0x80000000u;
    uint ex = uint((a >> 52) & 2047ul);
    ulong f = a & 0x000ffffffffffffful;
    if (ex == 2047u) return ulong(sign | 0x7f800000u |
        (f != 0ul ? (uint(f >> 29) | 0x00400000u) : 0u));
    if (ex == 0u) return ulong(sign); // all FP64 subnormals underflow in FP32
    int e = int(ex) - 1023;
    ulong m = f | 0x0010000000000000ul;
    if (e < -126) return ulong(sign) | xenora_wide_rshift(m, uint(-e - 97));
    if (e > 127) return ulong(sign | 0x7f800000u);
    ulong q = xenora_wide_rshift(m, 29u);
    if (q == 0x01000000ul) { q >>= 1; ++e; }
    if (e > 127) return ulong(sign | 0x7f800000u);
    return ulong(sign | (uint(e + 127) << 23) | (uint(q) & 0x007fffffu));
}
inline ulong xenora_wide_round(uint op, ulong a) {
    ulong sign = a & 0x8000000000000000ul;
    ulong mag = a & 0x7ffffffffffffffful;
    uint ex = uint(mag >> 52);
    if (ex == 2047u) return a | ((mag & 0x000ffffffffffffful) != 0ul ? 0x0008000000000000ul : 0ul);
    int e = int(ex) - 1023;
    if (e >= 52 || mag == 0ul) return a;
    if (e < 0) {
        bool up = (op == 408u && sign == 0ul) || (op == 410u && sign != 0ul) ||
                  (op == 409u && mag > 0x3fe0000000000000ul);
        return sign | (up ? 0x3ff0000000000000ul : 0ul);
    }
    uint n = uint(52 - e);
    ulong mask = (1ul << n) - 1ul;
    ulong r = mag & mask;
    ulong t = mag & ~mask;
    bool up = r != 0ul && ((op == 408u && sign == 0ul) || (op == 410u && sign != 0ul));
    if (op == 409u) {
        ulong h = 1ul << (n - 1u);
        up = r > h || (r == h && ((t >> n) & 1ul) != 0ul);
    }
    return sign | (t + (up ? (1ul << n) : 0ul));
}
inline ulong xenora_wide_frexp(uint op, ulong a) {
    ulong sign = a & 0x8000000000000000ul;
    uint ex = uint((a >> 52) & 2047ul);
    ulong f = a & 0x000ffffffffffffful;
    if (ex == 2047u) return op == 444u ? 0ul : (a | (f != 0ul ? 0x0008000000000000ul : 0ul));
    if (ex == 0u && f == 0ul) return op == 444u ? 0ul : a;
    int e = int(ex) - 1022;
    if (ex == 0u) {
        uint p = xenora_wide_top(f);
        e = int(p) - 1073;
        f = (f << (52u - p)) & 0x000ffffffffffffful;
    }
    return op == 444u ? ulong(uint(e)) : (sign | 0x3fe0000000000000ul | f);
}
inline ulong xenora_wide_fract(ulong a) {
    uint ex = uint((a >> 52) & 2047ul);
    ulong f = a & 0x000ffffffffffffful;
    if (ex == 2047u) return f != 0ul ? (a | 0x0008000000000000ul) : 0x7ff8000000000000ul;
    int e = ex == 0u ? -1022 : int(ex) - 1023;
    if (e >= 52) return 0ul;
    ulong m = ex == 0u ? f : (f | 0x0010000000000000ul);
    uint k = uint(52 - e);
    if (k < 64u) m &= (1ul << k) - 1ul;
    if (m == 0ul) return 0ul;
    if ((a >> 63) == 0ul) return xenora_wide_pack(m, -int(k));
    // 1 - fractional magnitude. For k > 53 the result lies in [0.5,1],
    // whose grid is 2^-53. RNE ties have the same parity after subtraction.
    if (k > 53u) return xenora_wide_pack((1ul << 53) - xenora_wide_rshift(m, k - 53u), -53);
    return xenora_wide_pack((1ul << k) - m, -int(k));
}
inline ulong xenora_wide_math(uint op, ulong a, ulong b) {
    switch (op) {
        case 387u: return xenora_wide_to_int(a, true);
        case 388u: return xenora_wide_int(uint(a), true);
        case 399u: return xenora_wide_to_f32(a);
        case 400u: return xenora_wide_from_f32(uint(a));
        case 405u: return xenora_wide_to_int(a, false);
        case 406u: return xenora_wide_int(uint(a), false);
        case 407u: case 408u: case 409u: case 410u: return xenora_wide_round(op, a);
        case 444u: case 445u: return xenora_wide_frexp(op, a);
        case 446u: return xenora_wide_fract(a);
        case 767u: return b << (uint(a) & 63u);
        case 768u: return b >> (uint(a) & 63u);
        case 769u: {
            uint n = uint(a) & 63u;
            if (n == 0u) return b;
            return (b >> n) | ((b >> 63) != 0ul ? (~0ul << (64u - n)) : 0ul);
        }
        default: return 0x7ff8000000000000ul;
    }
}
"#;
