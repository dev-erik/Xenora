// SPDX-License-Identifier: GPL-3.0-or-later
//! Original RDNA2 §12.12 division preparation, fixed RNE and gradual denormals.
//! SCALE uses effective normalized biased exponents for finite subnormals;
//! infinity has the all-ones exponent. NaN inputs produce canonical qNaN/VCC=0.
//! DENORM predicates classify the RNE IEEE quotient: zero, infinity and NaN
//! (including finite/inf and inf/inf) are not denormals. inf/inf leaves S0 inf,
//! VCC=0. Zero numerator/denominator produces canonical qNaN/VCC=0.
//! The tiny-numerator thresholds 23/53 use biased exponents as printed.
//! FMAS uses the guide's literal scales 2^32 / 2^64 BEFORE the sole rounding;
//! inputs and outputs preserve denormals. Guest exceptions are not modeled.
pub(crate) const MSL: &str = r#"
struct XenoraDivNumber { ulong m; int e; bool finite; };
inline XenoraDivNumber xenora_div_number(ulong bits, bool single) {
    uint fraction = single ? 23u : 52u;
    uint bias = single ? 127u : 1023u;
    uint maximum = single ? 255u : 2047u;
    ulong hidden = 1ul << fraction;
    uint ex = uint((bits >> fraction) & ulong(maximum));
    ulong m = bits & (hidden - 1ul);
    int e = int(ex == 0u ? 1u : ex) - int(bias);
    if (ex != 0u) m |= hidden;
    if (ex == 0u && m != 0ul) while (m < hidden) { m <<= 1u; --e; }
    return XenoraDivNumber{m, e, ex != maximum};
}
// Classify a rounded quotient without division, using normalized significands.
inline bool xenora_div_denorm(XenoraDivNumber n, XenoraDivNumber d, bool single) {
    if (!n.finite || !d.finite || n.m == 0ul || d.m == 0ul) return false;
    int p = single ? 24 : 53, emin = single ? -126 : -1022;
    int diff = n.e - d.e;
    ulong hidden = 1ul << uint(p - 1);
    // Half-minsub ties round to zero. At the other boundary the only possible
    // midpoint is (2^p-1)/2^(p-1), which rounds up to the smallest normal.
    if (diff < emin - p || (diff == emin - p && n.m <= d.m)) return false;
    if (diff > emin || (diff == emin && n.m >= d.m)) return false;
    if (diff == emin - 1 && d.m == hidden && n.m == 2ul * hidden - 1ul) return false;
    return true;
}
inline ulong2 xenora_division(uint op, ulong x, ulong d, ulong n, bool postscale) {
    bool single = op == 365u || op == 367u;
    if (op >= 367u) {
        ulong a = single ? xenora_wide_from_f32(uint(x)) : x;
        ulong b = single ? xenora_wide_from_f32(uint(d)) : d;
        ulong c = single ? xenora_wide_from_f32(uint(n)) : n;
        return ulong2(xenora_fp64_fma_format(a, b, c,
            postscale ? (single ? 32u : 64u) : 0u, single), 0ul);
    }
    ulong magnitude = single ? 0x7ffffffful : 0x7ffffffffffffffful;
    ulong inf = single ? 0x7f800000ul : 0x7ff0000000000000ul;
    ulong dm = d & magnitude, nm = n & magnitude;
    if (dm == 0ul || nm == 0ul || dm > inf || nm > inf)
        return ulong2(single ? 0x7fc00000ul : 0x7ff8000000000000ul, 0ul);
    XenoraDivNumber den = xenora_div_number(d, single), num = xenora_div_number(n, single);
    XenoraDivNumber one = {single ? 0x800000ul : 0x0010000000000000ul, 0, true};
    bool reciprocal_denorm = xenora_div_denorm(one, den, single);
    bool quotient_denorm = xenora_div_denorm(num, den, single);
    int amount = single ? 64 : 128, power = 0;
    bool flag = false;
    if (num.e - den.e >= (single ? 96 : 768)) {
        flag = true; if (x == d) power = amount;
    } else if (dm < (single ? 0x00800000ul : 0x0010000000000000ul)) {
        power = amount;
    } else if (reciprocal_denorm && quotient_denorm) {
        flag = true; if (x == d) power = amount;
    } else if (reciprocal_denorm) {
        power = -amount;
    } else if (quotient_denorm) {
        flag = true; if (x == n) power = amount;
    } else if (num.e + (single ? 127 : 1023) <= (single ? 23 : 53)) {
        power = amount;
    }
    ulong value = single ? xenora_wide_to_f32(xenora_wide_ldexp(xenora_wide_from_f32(uint(x)), uint(power)))
                         : xenora_wide_ldexp(x, uint(power));
    return ulong2(value, ulong(flag));
}
"#;
