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
// Original normalized-integer reciprocal and restoring square root.
inline ulong xenora_wide_rcp(ulong a) {
    ulong sign=a&0x8000000000000000ul,mag=a&0x7ffffffffffffffful;
    if(mag>0x7ff0000000000000ul)return a|0x0008000000000000ul;
    if(mag==0x7ff0000000000000ul)return sign;
    if(mag==0ul)return sign|0x7ff0000000000000ul;
    uint ex=uint(mag>>52u);ulong m=mag&0x000ffffffffffffful;
    int e=int(ex)-1023;
    if(ex!=0u)m|=0x0010000000000000ul;
    else {e=-1022;while(m<0x0010000000000000ul){m<<=1u;--e;}}
    // For a power of two, choose exponent -e; otherwise normalize 2/m.
    bool power=m==0x0010000000000000ul;
    int out=-e-(power?0:1);
    uint numerator=power?104u:105u;
    ulong q=0ul,rem=0ul;
    for(int i=int(numerator);i>=0;--i){rem=(rem<<1u)|ulong(uint(i)==numerator);q<<=1u;if(rem>=m){rem-=m;q|=1ul;}}
    if(out < -1022){
        uint shift=uint(-1022-out); // at most two for finite binary64 reciprocal
        ulong mask=(1ul<<shift)-1ul,tail=q&mask,midpoint=1ul<<(shift-1u);
        q>>=shift;
        if(tail>midpoint||(tail==midpoint&&(rem!=0ul||(q&1ul)!=0ul)))++q;
        return sign|q;
    }
    if(rem*2ul>m||(rem*2ul==m&&(q&1ul)!=0ul))++q;
    if(q==0x0020000000000000ul){q>>=1u;++out;}
    if(out>1023)return sign|0x7ff0000000000000ul;
    return sign|(ulong(out+1023)<<52u)|(q&0x000ffffffffffffful);
}
inline ulong xenora_wide_sqrt(ulong a) {
    ulong mag=a&0x7ffffffffffffffful;
    if(mag>0x7ff0000000000000ul)return a|0x0008000000000000ul;
    if(mag==0ul)return a;
    if((a>>63u)!=0ul)return 0x7ff8000000000000ul;
    if(mag==0x7ff0000000000000ul)return a;
    uint ex=uint(a>>52u);ulong m=a&0x000ffffffffffffful;
    int e=int(ex)-1023;
    if(ex!=0u)m|=0x0010000000000000ul;
    else{e=-1022;while(m<0x0010000000000000ul){m<<=1u;--e;}}
    if((e&1)!=0){m<<=1u;--e;}
    // The radicand is m*2^52 (up to106 bits). Extract pairs without uint128.
    ulong root=0ul,rem=0ul;
    for(int i=52;i>=0;--i){
        uint bit=uint(i)*2u;
        ulong pair=bit>=52u?(m>>(bit-52u))&3ul:0ul;
        rem=(rem<<2u)|pair;ulong trial=(root<<2u)|1ul;root<<=1u;
        if(rem>=trial){rem-=trial;root|=1ul;}
    }
    // sqrt(N) lies above root+1/2 exactly when integer remainder > root.
    if(rem>root)++root;
    int out=e/2;
    if(root==0x0020000000000000ul){root>>=1u;++out;}
    return (ulong(out+1023)<<52u)|(root&0x000ffffffffffffful);
}

// AMD RDNA2 section 12.12: original exact binary64 scaling implementation.
// Fixed RNE, gradual underflow, payload-preserving quiet NaNs. No MODE controls.
inline ulong xenora_wide_ldexp(ulong a, uint exponent_bits) {
    ulong sign = a & 0x8000000000000000ul;
    ulong mag = a & 0x7ffffffffffffffful;
    uint ex = uint(mag >> 52);
    ulong m = mag & 0x000ffffffffffffful;
    if (ex == 2047u) return a | (m != 0ul ? 0x0008000000000000ul : 0ul);
    if (mag == 0ul) return a;
    // Clamp before addition to avoid signed overflow for INT_MIN/MAX.
    int n = clamp(as_type<int>(exponent_bits), -4096, 4096);
    int e = ex == 0u ? -1022 : int(ex) - 1023;
    if (ex != 0u) m |= 0x0010000000000000ul;
    uint shift = 52u - xenora_wide_top(m);
    m <<= shift;
    e += n - int(shift);
    if (e > 1023) return sign | 0x7ff0000000000000ul;
    if (e < -1022) return sign | xenora_wide_rshift(m, uint(-1022 - e));
    return sign | (ulong(e + 1023) << 52) | (m & 0x000ffffffffffffful);
}
// First 1152 fractional bits of 2/pi, generated using Machin's identity.
// Public AMD RDNA2 scaling, checked against LLVM gfx1030 constant evaluation.
// Caller proves (segment & 31)<=2. Larger segments are not admitted.
constant uint xenora_two_over_pi[36] = {
    0xa2f9836eu, 0x4e441529u, 0xfc2757d1u, 0xf534ddc0u, 0xdb629599u, 0x3c439041u,
    0xfe5163abu, 0xdebbc561u, 0xb7246e3au, 0x424dd2e0u, 0x06492eeau, 0x09d1921cu,
    0xfe1deb1cu, 0xb129a73eu, 0xe88235f5u, 0x2ebb4484u, 0xe99c7026u, 0xb45f7e41u,
    0x3991d639u, 0x835339f4u, 0x9c845f8bu, 0xbdf9283bu, 0x1ff897ffu, 0xde05980fu,
    0xef2f118bu, 0x5a0a6d1fu, 0x6d367ecfu, 0x27cb09b7u, 0x4f463f66u, 0x9e5fea2du,
    0x7527bac7u, 0xebe5f17bu, 0x3d0739f7u, 0x8a5292eau, 0x6bfb5fb1u, 0x1f8d5d08u
};
inline ulong xenora_trig_preop(ulong a, uint segment) {
    uint e = uint(a >> 52) & 2047u;
    uint start = 53u * (segment & 31u) + (e > 1077u ? e - 1077u : 0u);
    uint word = start / 32u, bit = start % 32u;
    ulong window = (ulong(xenora_two_over_pi[word]) << 32u) | ulong(xenora_two_over_pi[word+1u]);
    if (bit != 0u) window = (window << bit) | (ulong(xenora_two_over_pi[word+2u]) >> (32u-bit));
    ulong m = window >> 11u;
    int scale = -53-int(start)+(e >= 1968u ? 128 : 0);
    // The admitted domain produces exact normal values or zero; no rounding.
    return xenora_wide_pack(m, scale);
}

inline ulong xenora_wide_math(uint op, ulong a, ulong b) {
    switch (op) {
        case 431u:return xenora_wide_rcp(a);
        case 433u:return xenora_wide_rcp(xenora_wide_sqrt(a));
        case 436u:return xenora_wide_sqrt(a);
        case 360u: return xenora_wide_ldexp(a, uint(b));
        case 372u: return xenora_trig_preop(a, uint(b));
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
