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
    match op {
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

// Literal (op,a,b,c,expected) answers exercised by CPU and native tests.
pub(crate) const FUSED_VECTORS: &[(u32, u32, u32, u32, u32)] = &[
    (262, 0x3f7fffff, 0x00800000, 1, 0x00800000), // round to normal BEFORE output FTZ
    (299, 0x3f800001, 0x3f7ffffe, 0xbf800000, 0xa8800000), // -2^-46
    (331, 0x00800000, 0x3f000000, 0, 0),          // output FTZ
    (299, 1, 0x7f800000, 0, 0x7fc00000),          // input FTZ then 0*inf
    (262, 0, 0x7f800000, 0x3f800000, 0x3f800000),
    (320, 0, 0x7fc01234, 0x40000000, 0x40000000),
    (300, 0x40000000, 0x40400000, 0x40800000, 0x41200000),
    (301, 0x40000000, 0x40400000, 0x40800000, 0x41200000),
    (310, 0x3c01, 0x3bfe, 0xbc00, 0x8010), // -2^-20
    (843, 0x3e00, 0x3956, 0x0001, 0x3c01), // above midpoint: fma32 double-rounds to 3c00
    (311, 0x4000, 0x4200, 0x4400, 0x4900),
    (312, 0x4000, 0x4200, 0x4400, 0x4900),
    (310, 1, 0x3c00, 0, 1), // preserved smallest subnormal
    (310, 1, 0x3800, 0, 0), // even underflow tie
    (310, 3, 0x3800, 0, 2),
    (310, 0x8000, 0x3c00, 0x8000, 0x8000),
    (310, 0x7bff, 0x4000, 0xfbff, 0x7bff), // no intermediate half overflow
    (310, 0, 0x7c00, 0, 0x7e00),
    (316, 0x40003c00, 0x42004000, 0x3c003c00, 0x47004200),
    (1015, 0x40003c00, 0x42004000, 0, 0x45004200),
    (1016, 0x80003c00, 0x3c004000, 0, 0x80004000),
    (1017, 0x00007e01, 0x80003c00, 0, 0x80003c00),
    (1018, 0x00007d01, 0x80003c00, 0, 0x00007f01),
    (269, 0x807fff01, 0x010102ff, 0, 0xfffffffc),
    (269, 0x01010101, 0x01010101, 0xfffffffe, 2),
];

// Fixed contract: RNE, signed FP32 input/output FTZ, preserved half subnormals.
// Arithmetic NaNs canonicalized; IEEE-mode min/max selection. Parent owns
// decoder, literal normalization, captured old destination and half merging.
// Source: public RDNA2 ISA sections 6.4, 12.7, 12.10 and 12.11.
// This separately implemented oracle is not independent reviewer certification.
