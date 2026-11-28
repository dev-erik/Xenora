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
