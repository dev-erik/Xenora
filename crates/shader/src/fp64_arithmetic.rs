// SPDX-License-Identifier: GPL-3.0-or-later
//! Original integer-only binary64 arithmetic from public AMD RDNA2 §12.12.
//! Fixed RNE, gradual underflow, IEEE-mode min/max. Arithmetic NaNs use a
//! canonical quiet NaN; selection quiets the first signaling NaN with payload.
//! No guest MODE/exception controls or modifiers. Caller snapshots all pairs.
//! 66 limbs in units of 2^-2148 retain the exact product and addend, including
//! overflow cancellation; only the final binary64 encoding is rounded.
pub(crate) const MSL: &str = r#"
inline bool xenora_fp64_bit(thread const ulong *v, uint bit) {
    return ((v[bit / 64u] >> (bit % 64u)) & 1ul) != 0ul;
}
inline void xenora_fp64_insert(thread ulong *v, ulong x, uint shift) {
    uint limb = shift / 64u, n = shift % 64u;
    v[limb] |= x << n;
    if (n != 0u) v[limb + 1u] |= x >> (64u - n);
}
__attribute__((noinline)) ulong xenora_fp64_fma_format(ulong a, ulong b, ulong c, uint scale, bool single) {
    const ulong signbit = 0x8000000000000000ul;
    const ulong inf = 0x7ff0000000000000ul;
    const ulong frac = 0x000ffffffffffffful;
    ulong aa = a & ~signbit, bb = b & ~signbit, cc = c & ~signbit;
    ulong ps = (a ^ b) & signbit, cs = c & signbit;
    if (aa > inf || bb > inf || cc > inf) return single ? 0x7fc00000ul : 0x7ff8000000000000ul;
    if ((aa == inf && bb == 0ul) || (bb == inf && aa == 0ul)) return single ? 0x7fc00000ul : 0x7ff8000000000000ul;
    if (aa == inf || bb == inf) {
        if (cc == inf && ps != cs) return single ? 0x7fc00000ul : 0x7ff8000000000000ul;
        return single ? ((ps >> 32u) | 0x7f800000ul) : (ps | inf);
    }
    if (cc == inf) return single ? ((cs >> 32u) | 0x7f800000ul) : c;
    uint ae = uint(aa >> 52u), be = uint(bb >> 52u), ce = uint(cc >> 52u);
    ulong am = (aa & frac) | (ae != 0u ? 0x0010000000000000ul : 0ul);
    ulong bm = (bb & frac) | (be != 0u ? 0x0010000000000000ul : 0ul);
    ulong cm = (cc & frac) | (ce != 0u ? 0x0010000000000000ul : 0ul);
    // Exact 53x53 multiplication using four 32-bit partial products.
    ulong a0 = am & 0xfffffffful, a1 = am >> 32u;
    ulong b0 = bm & 0xfffffffful, b1 = bm >> 32u;
    ulong t0 = a0 * b0;
    ulong t1 = a1 * b0 + (t0 >> 32u);
    ulong t2 = a0 * b1 + (t1 & 0xfffffffful);
    ulong lo = (t2 << 32u) | (t0 & 0xfffffffful);
    ulong hi = a1 * b1 + (t1 >> 32u) + (t2 >> 32u);
    ulong p[66] = {0ul}, q[66] = {0ul}, v[66] = {0ul};
    uint sp = max(ae, 1u) + max(be, 1u) - 2u;
    uint sq = max(ce, 1u) + 1073u;
    xenora_fp64_insert(p, lo, sp);
    xenora_fp64_insert(p, hi, sp + 64u);
    xenora_fp64_insert(q, cm, sq);
    ulong sign = ps;
    if (ps == cs) {
        ulong carry = 0ul;
        #pragma clang loop unroll(disable)
        for (uint i = 0u; i < 66u; ++i) {
            ulong sum = p[i] + q[i];
            bool overflow = sum < p[i];
            v[i] = sum + carry;
            carry = ulong(overflow || v[i] < sum);
        }
    } else {
        bool less = false;
        #pragma clang loop unroll(disable)
        for (int i = 65; i >= 0; --i) {
            if (p[i] != q[i]) { less = p[i] < q[i]; break; }
        }
        if (less) {
            #pragma clang loop unroll(disable)
        for (uint i = 0u; i < 66u; ++i) { ulong t = p[i]; p[i] = q[i]; q[i] = t; }
            sign = cs;
        }
        ulong borrow = 0ul;
        #pragma clang loop unroll(disable)
        for (uint i = 0u; i < 66u; ++i) {
            ulong diff = p[i] - q[i];
            bool under = p[i] < q[i];
            v[i] = diff - borrow;
            borrow = ulong(under || diff < borrow);
        }
    }
    int top = -1;
    #pragma clang loop unroll(disable)
    for (int i = 65; i >= 0; --i) {
        if (v[i] != 0ul) { top = i * 64 + 63 - int(clz(v[i])); break; }
    }
    // RNE cancellation is +0; two same-sign zero terms preserve their sign.
    if (top < 0) return ps == cs ? (single ? ps >> 32u : ps) : 0ul;
    uint precision = single ? 24u : 53u;
    uint minimum = (single ? 1999u : 1074u) - scale;
    uint shift = max(minimum, uint(top) >= precision ? uint(top) - precision + 1u : 0u);
    ulong sig = 0ul;
    for (uint i = 0u; i < precision; ++i) if (xenora_fp64_bit(v, shift + i)) sig |= 1ul << i;
    bool sticky = false;
    for (uint i = 0u; i < (shift - 1u) / 64u; ++i) sticky = sticky || v[i] != 0ul;
    uint rem = (shift - 1u) % 64u;
    if (rem != 0u) sticky = sticky || (v[(shift - 1u) / 64u] & ((1ul << rem) - 1ul)) != 0ul;
    if (xenora_fp64_bit(v, shift - 1u) && (sticky || (sig & 1ul) != 0ul)) ++sig;
    if (sig == (1ul << precision)) { sig >>= 1u; ++shift; }
    ulong outsign = single ? sign >> 32u : sign;
    if (shift + scale >= (single ? 2253u : 3120u)) return outsign | (single ? 0x7f800000ul : inf);
    ulong hidden = 1ul << (precision - 1u);
    if (shift == minimum && sig < hidden) return outsign | sig;
    return outsign | (ulong(shift + scale - (single ? 1998u : 1073u)) << (precision - 1u)) | (sig & (hidden - 1ul));
}
inline ulong xenora_fp64_fma(ulong a, ulong b, ulong c) {
    return xenora_fp64_fma_format(a, b, c, 0u, false);
}

inline ulong xenora_fp64_select(ulong a, ulong b, bool maximum) {
    const ulong signbit = 0x8000000000000000ul, inf = 0x7ff0000000000000ul;
    const ulong quiet = 0x0008000000000000ul;
    ulong aa = a & ~signbit, bb = b & ~signbit;
    bool an = aa > inf, bn = bb > inf;
    if (an && (a & quiet) == 0ul) return a | quiet;
    if (bn && (b & quiet) == 0ul) return b | quiet;
    if (an) return b;
    if (bn) return a;
    if (aa == 0ul && bb == 0ul) return maximum ? (a & b) : (a | b);
    bool less = ((a ^ b) & signbit) != 0ul ? (a & signbit) != 0ul :
        ((a & signbit) != 0ul ? aa > bb : aa < bb);
    return maximum ? (less ? b : a) : (less ? a : b);
}
// Explicit fixed contract for the guide's ambiguous exponent() wording:
// finite nonzero subnormals use their effective normalized unbiased exponent.
// RNE underflow below the -1075 difference threshold becomes signed zero;
// at the threshold the supplied quotient is retained. Exceptions are not modeled.
inline int xenora_fp64_exponent(ulong magnitude) {
    uint ex = uint(magnitude >> 52u);
    return ex != 0u ? int(ex) - 1023 : 63 - int(clz(magnitude)) - 1074;
}
inline ulong xenora_fp64_fixup(ulong quotient, ulong denominator, ulong numerator) {
    const ulong signbit = 0x8000000000000000ul, inf = 0x7ff0000000000000ul;
    ulong d = denominator & ~signbit, n = numerator & ~signbit;
    ulong sign = (denominator ^ numerator) & signbit;
    if (n > inf) return numerator | 0x0008000000000000ul;
    if (d > inf) return denominator | 0x0008000000000000ul;
    if ((d == 0ul && n == 0ul) || (d == inf && n == inf)) return 0xfff8000000000000ul;
    if (d == 0ul || n == inf) return sign | inf;
    if (d == inf || n == 0ul) return sign;
    if (xenora_fp64_exponent(n) - xenora_fp64_exponent(d) < -1075) return sign;
    return sign | (quotient & ~signbit);
}
inline ulong xenora_fp64_arithmetic(uint op, ulong a, ulong b, ulong c) {
    if (op == 352u) return xenora_fp64_fixup(a, b, c);
    if (op == 332u) return xenora_fp64_fma(a, b, c);
    if (op == 356u) return xenora_fp64_fma(a, 0x3ff0000000000000ul, b);
    // Same-sign zero addend preserves the sign of an exact zero product.
    if (op == 357u) return xenora_fp64_fma(a, b, (a ^ b) & 0x8000000000000000ul);
    if (op == 358u || op == 359u) return xenora_fp64_select(a, b, op == 359u);
    return 0x7ff8000000000000ul; // caller rejects unknown operations
}
"#;
