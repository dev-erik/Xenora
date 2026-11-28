// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent public-ISA reference. SCALE predicates use host IEEE division;
//! FMAS uses signed individual binary digits and u128 products, not MSL limbs.
//! Fixed RNE, gradual underflow, no guest exceptions. Effective normalized
//! biased exponents for subnormals; NaNs -> canonical qNaN and no SCALE flag.
//! FMAS applies the guide's literal 2^32/2^64 factor before rounding once.
pub(crate) fn value(op: u16, raw: [u64; 3], flag: bool) -> (u64, bool) {
    let single = matches!(op, 365 | 367);
    let values = raw.map(|b| {
        if single {
            f64::from(f32::from_bits(b as u32))
        } else {
            f64::from_bits(b)
        }
    });
    if op >= 367 {
        return (
            fused(
                values,
                single,
                if flag {
                    if single { 32 } else { 64 }
                } else {
                    0
                },
            ),
            false,
        );
    }
    let [x, d, n] = values;
    let nan = if single {
        0x7fc00000
    } else {
        0x7ff8000000000000
    };
    if d == 0.0 || n == 0.0 || d.is_nan() || n.is_nan() {
        return (nan, false);
    }
    let exponent = |v: f64| {
        if v.is_infinite() {
            return if single { 255 } else { 2047 };
        }
        let v = v.abs();
        let e = if v.is_subnormal() {
            (((v * 4503599627370496.0).to_bits() >> 52) & 2047) as i32 - 1075
        } else {
            ((v.to_bits() >> 52) & 2047) as i32 - 1023
        };
        e + if single { 127 } else { 1023 }
    };
    let denormal = |v: f64| {
        if single {
            (v as f32).is_subnormal()
        } else {
            v.is_subnormal()
        }
    };
    let divide = |a: f64, b: f64| {
        if single {
            f64::from(a as f32 / b as f32)
        } else {
            a / b
        }
    };
    let reciprocal_denorm = denormal(divide(1.0, d));
    let quotient_denorm = denormal(divide(n, d));
    let amount = if single { 64 } else { 128 };
    let mut power = 0;
    let mut output_flag = false;
    if exponent(n) - exponent(d) >= if single { 96 } else { 768 } {
        output_flag = true;
        if x == d {
            power = amount;
        }
    } else if denormal(d) {
        power = amount;
    } else if reciprocal_denorm && quotient_denorm {
        output_flag = true;
        if x == d {
            power = amount;
        }
    } else if reciprocal_denorm {
        power = -amount;
    } else if quotient_denorm {
        output_flag = true;
        if x == n {
            power = amount;
        }
    } else if exponent(n) <= if single { 23 } else { 53 } {
        power = amount;
    }
    let bits = if single {
        u64::from(((x * 2.0f64.powi(power)) as f32).to_bits())
    } else {
        super::reference_ldexp_f64(raw[0], power)
    };
    (bits, output_flag)
}

// Each coefficient is an independently signed bit of the exact product/addend.
// Euclidean carry propagation determines sign, then a second pass forms magnitude.
fn fused(values: [f64; 3], single: bool, scale: usize) -> u64 {
    let [a, b, c] = values;
    let special = a.mul_add(b, c);
    if !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return if special.is_nan() {
            if single {
                0x7fc00000
            } else {
                0x7ff8000000000000
            }
        } else if single {
            u64::from((special as f32).to_bits())
        } else {
            special.to_bits()
        };
    }
    let parts = |x: f64| {
        let bits = x.to_bits();
        let e = ((bits >> 52) & 2047) as i32;
        let m = u128::from(bits & 0x000fffffffffffff) | if e == 0 { 0 } else { 1u128 << 52 };
        (
            m,
            if e == 0 { -1074 } else { e - 1075 },
            if bits >> 63 != 0 { -1i32 } else { 1 },
        )
    };
    let (am, ae, sa) = parts(a);
    let (bm, be, sb) = parts(b);
    let (cm, ce, sc) = parts(c);
    let mut coefficients = vec![0i32; 4300];
    for (m, e, s) in [(am * bm, ae + be, sa * sb), (cm, ce, sc)] {
        let start = (e + 2148) as usize + scale;
        for bit in 0..128 {
            if (m >> bit) & 1 != 0 {
                coefficients[start + bit] += s;
            }
        }
    }
    let normalize = |polarity: i32| {
        let mut carry = 0;
        let digits: Vec<u8> = coefficients
            .iter()
            .map(|&v| {
                let n = v * polarity + carry;
                carry = n.div_euclid(2);
                n.rem_euclid(2) as u8
            })
            .collect();
        (digits, carry)
    };
    let (mut digits, carry) = normalize(1);
    let negative = carry < 0;
    if negative {
        digits = normalize(-1).0;
    }
    let sign = if negative {
        if single { 1u64 << 31 } else { 1u64 << 63 }
    } else {
        0
    };
    let Some(top) = digits.iter().rposition(|&b| b != 0) else {
        return if sa * sb == sc && sc < 0 {
            if single { 1u64 << 31 } else { 1u64 << 63 }
        } else {
            0
        };
    };
    let fraction: usize = if single { 23 } else { 52 };
    let minimum: usize = if single { 1999 } else { 1074 };
    let mut cut = minimum.max(top.saturating_sub(fraction));
    let mut m = (0..=fraction).fold(0u64, |m, i| m | u64::from(digits[cut + i]) << i);
    let sticky = digits[..cut - 1].iter().any(|&b| b != 0);
    if digits[cut - 1] != 0 && (sticky || m & 1 != 0) {
        m += 1;
    }
    if m == 1u64 << (fraction + 1) {
        m >>= 1;
        cut += 1;
    }
    let exponent = cut as i32 - 2148 + fraction as i32 + if single { 127 } else { 1023 };
    if exponent >= if single { 255 } else { 2047 } {
        return sign
            | if single {
                0x7f800000
            } else {
                0x7ff0000000000000
            };
    }
    if cut == minimum && m < 1u64 << fraction {
        return sign | m;
    }
    sign | ((exponent as u64) << fraction) | (m & ((1u64 << fraction) - 1))
}
