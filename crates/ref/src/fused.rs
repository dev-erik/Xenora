// SPDX-License-Identifier: GPL-3.0-or-later
// Original independent CPU reference from public RDNA2 arithmetic descriptions.
// Same bounded contract as the MSL candidate; no production conversion helpers.
// f64 has ample precision at every binary16 rounding boundary: a half product
// has <=22 significant bits; an addend too distant to be exact cannot change
// the half rounding except at a midpoint, whose relevant perturbation is still
// retained in f64. No f32 intermediate is used for half results.
pub(crate) fn fused_value(op: u32, a: u32, b: u32, c: u32) -> u32 {
    fn ftz(x: u32) -> u32 {
        if x & 0x7fff_ffff < 0x0080_0000 {
            x & 0x8000_0000
        } else {
            x
        }
    }
    fn decode(h: u32) -> f64 {
        let h = h & 0xffff;
        let e = (h >> 10) & 31;
        let m = h & 1023;
        let v = match e {
            0 => (m as f64) * 2.0f64.powi(-24),
            31 => {
                if m == 0 {
                    f64::INFINITY
                } else {
                    f64::NAN
                }
            }
            _ => ((1024 + m) as f64) * 2.0f64.powi(e as i32 - 25),
        };
        if h & 0x8000 != 0 { -v } else { v }
    }
    fn encode(v: f64) -> u32 {
        if v.is_nan() {
            return 0x7e00;
        }
        let sign = if v.is_sign_negative() { 0x8000 } else { 0 };
        let v = v.abs();
        if v >= 65520.0 {
            return sign | 0x7c00;
        }
        if v == 0.0 {
            return sign;
        }
        // Choose the binary16 lattice spacing without logarithm approximation.
        let mut step = 2.0f64.powi(-24);
        let mut exponent = 0u32;
        while v >= step * 2048.0 {
            step *= 2.0;
            exponent += 1;
        }
        let scaled = v / step;
        let floor = scaled.floor();
        let fraction = scaled - floor;
        let mut n = floor as u32;
        if fraction > 0.5 || (fraction == 0.5 && n & 1 != 0) {
            n += 1;
        }
        if n == 2048 {
            n = 1024;
            exponent += 1;
        }
        if exponent == 0 && n < 1024 {
            return sign | n;
        }
        sign | ((exponent + 1) << 10) | (n & 1023)
    }
    fn select(a: u32, b: u32, maximum: bool) -> u32 {
        let a = a & 0xffff;
        let b = b & 0xffff;
        for h in [a, b] {
            if h & 0x7fff > 0x7c00 && h & 0x0200 == 0 {
                return h | 0x0200;
            }
        }
        let x = decode(a);
        let y = decode(b);
        if x.is_nan() {
            return b;
        }
        if y.is_nan() {
            return a;
        }
        if x == 0.0 && y == 0.0 {
            return if maximum { a & b } else { a | b };
        }
        if (maximum && x >= y) || (!maximum && x < y) {
            a
        } else {
            b
        }
    }
    if matches!(op, 258 | 351 | 863 | 1014 | 1019 | 1032..=1034) {
        return extra_math(op, a, b, c);
    }
    match op {
        336 => {
            // Legacy AMD MUL_LIT predicate: docs/research/remaining-arithmetic.md.
            // Public measurement prose: AnyPS5 PRs 501, 2046, 2839; mode
            // limitations: issue 981. Original reference, no emulator code used.
            // Bounded RNE, FP32 input/output flush, IEEE=1 quieting.
            let (a, b, c) = (ftz(a), ftz(b), ftz(c));
            let x = f32::from_bits(a);
            let y = f32::from_bits(b);
            let z = f32::from_bits(c);
            if b == 0xff7fffff || b == 0xff800000 || y.is_nan() || z <= 0.0 || z.is_nan() {
                return 0xff7fffff;
            }
            if x == 0.0 || y == 0.0 {
                return 0;
            }
            if x.is_nan() {
                return a | 0x00400000;
            }
            // A binary32 product has at most 48 significant bits, so this is
            // exact in f64, including products outside the f32 exponent range.
            let product = f64::from(x) * f64::from(y);
            // With an unbounded exponent, the 24-bit value immediately below
            // 2^-126 is 2^-126 - 2^-150. Its midpoint is therefore
            // 2^-126 - 2^-151, and the tie rounds up to the even significand.
            // This is NOT the wider midpoint of gradual f32 underflow.
            let normal_boundary = 2.0f64.powi(-126) - 2.0f64.powi(-151);
            if product.abs() < normal_boundary {
                (a ^ b) & 0x80000000
            } else {
                (product as f32).to_bits()
            }
        }
        350 => {
            let x = f64::from(f32::from_bits(ftz(a)));
            let byte = if x.is_nan() || x <= 0.0 {
                0
            } else if x >= 255.0 {
                255
            } else {
                x.round_ties_even() as u32
            };
            let shift = (b & 3) * 8;
            (c & !(255 << shift)) | (byte << shift)
        }
        269 => (0..4).fold(c, |sum, i| {
            let x = (a >> (8 * i)) as u8 as i8 as i32;
            let y = (b >> (8 * i)) as u8 as i8 as i32;
            sum.wrapping_add((x * y) as u32)
        }),
        310 | 311 | 312 | 843 => encode(decode(a).mul_add(decode(b), decode(c))),
        316 | 1015..=1018 => {
            let mut result = 0;
            for i in 0..2 {
                let x = (a >> (16 * i)) & 0xffff;
                let y = (b >> (16 * i)) & 0xffff;
                let z = (c >> (16 * i)) & 0xffff;
                let h = match op {
                    316 => encode(decode(x).mul_add(decode(y), decode(z))),
                    1015 => encode(decode(x) + decode(y)),
                    1016 => encode(decode(x) * decode(y)),
                    _ => select(x, y, op == 1018),
                };
                result |= h << (16 * i);
            }
            result
        }
        262 | 299 | 300 | 301 | 320 | 331 => {
            let mut x = f32::from_bits(ftz(a));
            let mut y = f32::from_bits(ftz(b));
            let z = f32::from_bits(ftz(c));
            if matches!(op, 262 | 320) && (x == 0.0 || y == 0.0) {
                x = 0.0;
                y = 0.0;
            }
            let result = x.mul_add(y, z);
            if result.is_nan() {
                0x7fc0_0000
            } else {
                ftz(result.to_bits())
            }
        }
        _ => panic!("unsupported fused opcode: {}", op),
    }
}

// Original CPU reference; public RDNA2 ISA and the bounded contract documented
// in final50_extra_msl.rs. Include in the same module as fused_value, or import
// fused_value here. No dependencies. 258 receives old destination as c; 1034
// returns the half result shifted left 16 for the parent high-mask BFI.
// Independent of the MSL magnitude bins: host f64 products are EXACT for f32
// operands (<=48 significant bits), then a 640-bit two's-complement sum retains
// arbitrarily distant addends. Never sum in f64 or narrow through f32 for half.
fn extra_ftz(x: u32) -> u32 {
    if x & 0x7fff_ffff < 0x0080_0000 {
        x & 0x8000_0000
    } else {
        x
    }
}
fn extra_decode_half(h: u32) -> f64 {
    let h = h & 0xffff;
    let e = (h >> 10) & 31;
    let m = h & 1023;
    let v = match e {
        0 => (m as f64) * 2.0f64.powi(-24),
        31 => {
            if m == 0 {
                f64::INFINITY
            } else {
                f64::NAN
            }
        }
        _ => ((m + 1024) as f64) * 2.0f64.powi(e as i32 - 25),
    };
    if h & 0x8000 != 0 { -v } else { v }
}
fn extra_sum(terms: &[f64], half: bool) -> u32 {
    let nan = if half { 0x7e00 } else { 0x7fc0_0000 };
    let inf = if half { 0x7c00 } else { 0x7f80_0000 };
    let sign_bit = if half { 0x8000 } else { 0x8000_0000 };
    if terms.iter().any(|x| x.is_nan()) {
        return nan;
    }
    let pos_inf = terms.contains(&f64::INFINITY);
    let neg_inf = terms.contains(&f64::NEG_INFINITY);
    if pos_inf && neg_inf {
        return nan;
    }
    if pos_inf || neg_inf {
        return inf | if neg_inf { sign_bit } else { 0 };
    }
    let mut sum = [0u32; 20];
    for &x in terms {
        if x == 0.0 {
            continue;
        }
        let bits = x.to_bits();
        let mut m = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
        let mut power = ((bits >> 52) & 2047) as i32 - 1023 - 52;
        let trailing = m.trailing_zeros();
        m >>= trailing;
        power += trailing as i32;
        // Every input is an exact f32 product or a half product / f32 addend.
        assert!(power >= -298);
        let mut term = [0u32; 20];
        for bit in 0..64 {
            if m & (1u64 << bit) != 0 {
                let k = (power + 298) as usize + bit;
                term[k / 32] |= 1 << (k % 32);
            }
        }
        if x.is_sign_negative() {
            let mut carry = 1u64;
            for word in &mut term {
                let v = (!*word as u64) + carry;
                *word = v as u32;
                carry = v >> 32;
            }
        }
        let mut carry = 0u64;
        for (dst, src) in sum.iter_mut().zip(term) {
            let v = *dst as u64 + src as u64 + carry;
            *dst = v as u32;
            carry = v >> 32;
        }
    }
    if sum.iter().all(|&w| w == 0) {
        return if terms.iter().all(|x| x.is_sign_negative()) {
            sign_bit
        } else {
            0
        };
    }
    let negative = sum[19] & 0x8000_0000 != 0;
    if negative {
        let mut carry = 1u64;
        for word in &mut sum {
            let v = (!*word as u64) + carry;
            *word = v as u32;
            carry = v >> 32;
        }
    }
    let sign = if negative { sign_bit } else { 0 };
    let bit = |i: usize| sum[i / 32] & (1 << (i % 32)) != 0;
    let top = (0..640).rev().find(|&i| bit(i)).unwrap();
    let precision = if half { 11usize } else { 24 };
    let min_shift = if half { 274usize } else { 149 };
    let mut shift = min_shift.max(top.saturating_sub(precision - 1));
    let mut sig = 0u32;
    for i in 0..precision {
        if bit(shift + i) {
            sig |= 1 << i;
        }
    }
    if bit(shift - 1) && ((0..shift - 1).any(bit) || sig & 1 != 0) {
        sig += 1;
    }
    if sig == 1 << precision {
        sig >>= 1;
        shift += 1;
    }
    if half {
        if shift >= 304 {
            return sign | inf;
        }
        if shift == 274 && sig < 1024 {
            return sign | sig;
        }
        sign | (((shift - 273) as u32) << 10) | (sig & 1023)
    } else {
        if shift >= 403 {
            return sign | inf;
        }
        if shift == 149 && sig < 0x800000 {
            return sign;
        }
        sign | (((shift - 148) as u32) << 23) | (sig & 0x7fffff)
    }
}
fn extra_fixup_ref(a: u32, b: u32, c: u32, half: bool) -> u32 {
    let (a, b, c, sign, inf, quiet) = if half {
        (a & 0xffff, b & 0xffff, c & 0xffff, 0x8000, 0x7c00, 0x0200)
    } else {
        (
            extra_ftz(a),
            extra_ftz(b),
            extra_ftz(c),
            0x8000_0000,
            0x7f80_0000,
            0x0040_0000,
        )
    };
    let denominator = b & (sign - 1);
    let numerator = c & (sign - 1);
    let out_sign = (b ^ c) & sign;
    if numerator > inf {
        return c | quiet;
    }
    if denominator > inf {
        return b | quiet;
    }
    if (numerator == 0 && denominator == 0) || (numerator == inf && denominator == inf) {
        return sign | inf | quiet;
    }
    if denominator == 0 || numerator == inf {
        return out_sign | inf;
    }
    if denominator == inf || numerator == 0 {
        return out_sign;
    }
    if !half {
        if (numerator >> 23) as i32 - ((denominator >> 23) as i32) < -150 {
            return out_sign;
        }
        // Literal guide branch; unreachable after preceding classifications.
        if denominator >> 23 == 255 {
            return out_sign | inf;
        }
    }
    out_sign | (a & (sign - 1))
}
pub(crate) fn extra_math(op: u32, a: u32, b: u32, c: u32) -> u32 {
    match op {
        351 | 863 => extra_fixup_ref(a, b, c, op == 863),
        1014 => fused_value(316, a, b, c),
        1032 => fused_value(331, a, b, c),
        1033 | 1034 => {
            let x = f32::from_bits(extra_ftz(a)) as f64;
            let y = f32::from_bits(extra_ftz(b)) as f64;
            let z = f32::from_bits(extra_ftz(c)) as f64;
            let result = extra_sum(&[x * y, z], true);
            if op == 1034 { result << 16 } else { result }
        }
        258 | 1019 => extra_sum(
            &[
                extra_decode_half(a) * extra_decode_half(b),
                extra_decode_half(a >> 16) * extra_decode_half(b >> 16),
                f32::from_bits(extra_ftz(c)) as f64,
            ],
            false,
        ),
        _ => panic!("unsupported extra opcode: {}", op),
    }
}

#[cfg(test)]
mod extra_tests {
    use super::extra_math;
    #[test]
    fn rounding_boundaries() {
        // A tiny addend breaks a half midpoint: an intermediate f32 OR f64
        // sum would lose it and wrongly round this result down to 1.
        for op in [1033, 1034] {
            let extra_math = |op, a, b, c| {
                let r = super::extra_math(op, a, b, c);
                if op == 1034 {
                    assert_eq!(r & 0xffff, 0);
                    r >> 16
                } else {
                    r
                }
            };
            assert_eq!(extra_math(op, 0x3f801000, 0x3f800000, 0x00800000), 0x3c01);
            assert_eq!(extra_math(op, 0x3f801000, 0x3f800000, 0), 0x3c00);
            assert_eq!(extra_math(op, 0x33000000, 0x3f800000, 0), 0);
            assert_eq!(extra_math(op, 0x33000000, 0x3f800000, 0x00800000), 1);
            assert_eq!(
                extra_math(op, 65520f32.to_bits(), 1f32.to_bits(), 0),
                0x7c00
            );
            assert_eq!(
                extra_math(op, 65520f32.to_bits(), 1f32.to_bits(), 0x80800000),
                0x7bff
            );
            assert_eq!(extra_math(op, 0x80000000, 0x3f800000, 0x80000000), 0x8000);
        }
        // (1+2^-10)*(1-2^-11) - 1, then accumulator -2^-11.
        // Exact cancellation leaves -2^-21. Also preserve minimum half denorms.
        for op in [258, 1019] {
            assert_eq!(
                extra_math(op, 0xbc003c01, 0x3c003bff, 0xba000000),
                0xb5000000
            );
            assert_eq!(extra_math(op, 1, 1, 0), 0x27800000);
            assert_eq!(extra_math(op, 0, 0, 1), 0);
            // Two unit products cancel an accumulator exactly.
            assert_eq!(extra_math(op, 0x3c003c00, 0x3c003c00, 0xc0000000), 0);
        }
    }
    #[test]
    fn fixup_cases() {
        assert_eq!(extra_math(351, 0, 0x7f800001, 0xff800123), 0xffc00123);
        assert_eq!(extra_math(351, 0, 0, 0), 0xffc00000);
        assert_eq!(extra_math(351, 0, 0x80000000, 0x3f800000), 0xff800000);
        assert_eq!(extra_math(351, 0x7f800000, 0x7f7fffff, 0x00800000), 0);
        assert_eq!(extra_math(863, 0, 0x7c01, 0xfc23), 0xfe23);
        assert_eq!(extra_math(863, 0, 0, 0), 0xfe00);
        assert_eq!(extra_math(863, 0x8001, 0x3c00, 1), 1);
    }
}
