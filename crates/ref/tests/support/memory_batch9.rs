// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent batch-9 encodings and expectations. No production ISA/compiler imports.
//! Gather footprint: Microsoft gather4 SM5, (-,+),(+,+),(+,-),(-,-), half-texel
//! displacements. AMD RDNA3 corroborates lower-left/counter-clockwise ordering;
//! applying that order to RDNA2 is an explicit inference in this synthetic contract.
//! https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/gather4--sm5---asm-
//! AMD RDNA2 §§8.2.3–5 supplies address ordering and signed six-bit offsets.
#![allow(dead_code)]
#[path = "memory_batch.rs"]
mod foundation;
pub use foundation::{Case, END, LGKM, NegativeCase, VM, VM_ALT, VS, copy, mov, words_bytes};
pub const SAMPLE_OPS: [u32; 5] = [235, 236, 237, 238, 239];
pub const GATHER_OPS: [u32; 24] = [
    64, 65, 68, 69, 70, 71, 72, 73, 76, 77, 78, 79, 80, 81, 84, 85, 86, 87, 88, 89, 92, 93, 94, 95,
];
pub const PACKED_OPS: [u32; 5] = [3, 4, 5, 10, 11];
pub const OPS: [u32; 34] = [
    235, 236, 237, 238, 239, 64, 65, 68, 69, 70, 71, 72, 73, 76, 77, 78, 79, 80, 81, 84, 85, 86,
    87, 88, 89, 92, 93, 94, 95, 3, 4, 5, 10, 11,
];
pub fn input(lanes: usize) -> Vec<u32> {
    (0..lanes)
        .flat_map(|lane| {
            (0..24).map(move |i| {
                if i < 16 {
                    (i as f32 + 1.0 + lane as f32 / 32.0).to_bits()
                } else {
                    0xa5000000 | (lane as u32) << 8 | i as u32
                }
            })
        })
        .collect()
}
pub fn sample(op: u32, address: u32, data: u32) -> Vec<u32> {
    vec![
        0xf0000100 | (op & 127) << 18 | op >> 7,
        address | data << 8 | 4 << 21,
    ]
}
pub fn gather(op: u32, address: u32, data: u32) -> Vec<u32> {
    vec![0xf0000108 | op << 18, address | data << 8 | 4 << 21]
}
pub fn store(address: u32, data: u32) -> Vec<u32> {
    vec![0xf0241100, address | data << 8 | 2 << 16]
}
pub fn packed(op: u32, data: u32) -> Vec<u32> {
    vec![0xf0001100 | op << 18, 2 | data << 8]
}
// Explicit operand profiles, separate from the reference's opcode normalization.
pub fn gather_operands(op: u32, x: u32, y: u32, dx: i32, dy: i32, reference: u32) -> Vec<u32> {
    let mut a = vec![];
    if op >= 80 {
        a.push((dx as u32 & 63) | (dy as u32 & 63) << 8);
    }
    if matches!(op, 69 | 70 | 77 | 78 | 85 | 86 | 93 | 94) {
        a.push(0);
    }
    if matches!(op,72|73|76..=79|88|89|92..=95) {
        a.push(reference);
    }
    a.extend([(x as f32 / 4.0).to_bits(), (y as f32 / 4.0).to_bits()]);
    if matches!(
        op,
        65 | 68 | 70 | 73 | 76 | 78 | 81 | 84 | 86 | 89 | 92 | 94
    ) {
        a.push(0);
    }
    a
}
pub fn sample_operands(op: u32, center: u32, delta: i32, reference: u32) -> Vec<u32> {
    let mut a = vec![];
    if op != 235 {
        a.push(delta as u32 & 63);
    }
    if matches!(op, 235 | 238 | 239) {
        a.push(reference);
    }
    a.extend([0, 0, ((2 * center + 1) as f32 / 32.0).to_bits()]);
    if matches!(op, 235 | 237 | 239) {
        a.push(0);
    }
    a
}
pub fn program(op: u32, args: &[u32], base: u32, dst: u32, cell: u32) -> Vec<u32> {
    let mut w = vec![];
    for (i, a) in args.iter().enumerate() {
        mov(&mut w, base + i as u32, *a);
    }
    let gather_op = GATHER_OPS.contains(&op);
    w.extend(if gather_op {
        gather(op, base, dst)
    } else {
        sample(op, base, dst)
    });
    w.push(VM);
    // Pick a scratch pair outside both complete result ranges.
    let outbase = if (237..=241).contains(&dst) { 220 } else { 240 };
    mov(&mut w, outbase + 1, 0);
    for i in 0..if gather_op { 4 } else { 1 } {
        mov(&mut w, outbase, cell + i);
        w.extend(store(outbase, dst + i));
        w.push(VS);
    }
    w.push(END);
    w
}
fn compare(op: u32) -> bool {
    matches!(op,72|73|76..=79|88|89|92..=95|235|238|239)
}
#[allow(clippy::too_many_arguments)] // Fixture axes stay explicit at each call site.
fn sampled_case(
    op: u32,
    x: u32,
    y: u32,
    dx: i32,
    dy: i32,
    reference: u32,
    base: u32,
    dst: u32,
    cell: u32,
    lanes: usize,
) -> Case {
    let is_gather = GATHER_OPS.contains(&op);
    let args = if is_gather {
        gather_operands(op, x, y, dx, dy, reference)
    } else {
        sample_operands(op, x, dx, reference)
    };
    let input = input(lanes);
    let mut expected = input.clone();
    // Oracle uses the documented half-texel positions as real coordinates,
    // then floors the point-sampling positions and clamps each axis separately.
    let points: Vec<usize> = if is_gather {
        [(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)]
            .map(|(sx, sy)| {
                let px = ((x as f32 + sx).floor() as i32 + dx).clamp(0, 3) as usize;
                let py = ((y as f32 + sy).floor() as i32 + dy).clamp(0, 3) as usize;
                py * 4 + px
            })
            .to_vec()
    } else {
        vec![(x as i32 + dx).clamp(0, 15) as usize]
    };
    for f in expected.as_chunks_mut::<24>().0 {
        for (i, p) in points.iter().enumerate() {
            f[16 + cell as usize + i] = if compare(op) {
                if f32::from_bits(reference) <= f32::from_bits(f[*p]) {
                    1f32.to_bits()
                } else {
                    0
                }
            } else {
                f[*p]
            };
        }
    }
    Case {
        label: format!(
            "op={op} xy={x},{y} offset={dx},{dy} ref={reference:x} base={base} dst={dst}"
        ),
        code: words_bytes(&program(op, &args, base, dst, cell)),
        input,
        expected,
    }
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for op in GATHER_OPS {
        for (x, y) in [(1, 1), (2, 2), (3, 3), (1, 3), (3, 1)] {
            for (dx, dy) in if op >= 80 {
                vec![(0, 0), (-32, 31), (31, -32), (-1, 1), (1, -1)]
            } else {
                vec![(0, 0)]
            } {
                for reference in if compare(op) {
                    vec![1f32.to_bits(), 6f32.to_bits(), 16f32.to_bits()]
                } else {
                    vec![1f32.to_bits()]
                } {
                    out.push(sampled_case(op, x, y, dx, dy, reference, 10, 100, 0, lanes));
                }
            }
        }
    }
    for op in SAMPLE_OPS {
        for x in [0, 7, 15] {
            for dx in if op == 235 {
                vec![0]
            } else {
                vec![-32, -1, 0, 1, 31]
            } {
                for reference in if compare(op) {
                    vec![1f32.to_bits(), 8f32.to_bits(), 16f32.to_bits()]
                } else {
                    vec![1f32.to_bits()]
                } {
                    out.push(sampled_case(op, x, 0, dx, 0, reference, 10, 255, 7, lanes));
                }
            }
        }
    }
    for op in PACKED_OPS {
        for position in [0, 15] {
            for bits in [0, 1, 0x80000000, 0xffffffff, 0x7fc00001, 0x1234abcd] {
                let mut w = vec![];
                mov(&mut w, 2, position);
                mov(&mut w, 3, 0);
                let store = op >= 10;
                if store {
                    mov(&mut w, 255, bits);
                }
                w.extend(packed(op, 255));
                w.push(if store { VS } else { VM });
                if !store {
                    mov(&mut w, 2, 8);
                    w.extend(packed(11, 255));
                    w.push(VS);
                }
                w.push(END);
                let mut input = foundation::input(lanes);
                for f in input.as_chunks_mut::<24>().0 {
                    f[position as usize] = if store { !bits } else { bits };
                }
                let mut expected = input.clone();
                for f in expected.as_chunks_mut::<24>().0 {
                    f[if store { position as usize } else { 8 }] = bits;
                }
                out.push(Case {
                    label: format!("packed {op} position={position} bits={bits:x}"),
                    code: words_bytes(&w),
                    input,
                    expected,
                });
            }
        }
    }
    out
}
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for op in GATHER_OPS.into_iter().chain(SAMPLE_OPS) {
        let g = GATHER_OPS.contains(&op);
        let args = if g {
            gather_operands(op, 2, 2, 0, 0, 6f32.to_bits())
        } else {
            sample_operands(op, 7, 0, 8f32.to_bits())
        };
        let count = if g { 4 } else { 1 };
        for dst in (if g { 7 } else { 10 }..10 + args.len() as u32).chain(if g {
            vec![237, 256 - count]
        } else {
            vec![256 - count]
        }) {
            let mut c = sampled_case(
                op,
                if g { 2 } else { 7 },
                2,
                0,
                0,
                if g { 6f32.to_bits() } else { 8f32.to_bits() },
                10,
                dst,
                if g { 4 } else { 7 },
                lanes,
            );
            let mut w: Vec<u32> = c
                .code
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect();
            let issue = args.len() * 2;
            // Capture addresses before aliasing destinations, and allow unrelated writes.
            let mut moves = vec![];
            mov(&mut moves, 200, 99);
            w.splice(issue + 2..issue + 2, moves);
            for word in &mut w {
                if *word == VM {
                    *word = VM_ALT;
                }
            }
            c.code = words_bytes(&w);
            c.label.push_str(" alias and alternate wait");
            out.push(c);
        }
        // Highest legal address tuple, including v255 as the final address.
        out.push(sampled_case(
            op,
            if g { 2 } else { 7 },
            2,
            0,
            0,
            6f32.to_bits(),
            256 - args.len() as u32,
            100,
            0,
            lanes,
        ));
    }
    // Every interior boundary pair, with a visibly asymmetric ramp.
    for x in 1..=3 {
        for y in 1..=3 {
            out.push(sampled_case(64, x, y, 0, 0, 0, 10, 100, 0, lanes));
        }
    }
    // Comparison equality and adjacent positive-normal values in each footprint cell.
    for texel in [0x00800001u32, 0x3f800000, 0x7f7ffffe] {
        for r in [texel - 1, texel, texel + 1] {
            let mut c = sampled_case(72, 2, 2, 0, 0, r, 10, 100, 0, lanes);
            for f in c.input.as_chunks_mut::<24>().0 {
                for p in [9, 10, 6, 5] {
                    f[p] = texel;
                }
            }
            c.expected = c.input.clone();
            for f in c.expected.as_chunks_mut::<24>().0 {
                f[16..20].fill(if f32::from_bits(r) <= f32::from_bits(texel) {
                    1f32.to_bits()
                } else {
                    0
                });
            }
            c.label = format!("gather comparison endpoints texel={texel:x} reference={r:x}");
            out.push(c);
        }
    }
    // Store snapshots one result before its VGPR changes. A second gather reads
    // the original source image, and copied results survive all subsequent stores.
    for op in GATHER_OPS {
        let args = gather_operands(op, 2, 2, 0, 0, 7f32.to_bits());
        let mut c = sampled_case(op, 2, 2, 0, 0, 7f32.to_bits(), 10, 100, 0, lanes);
        let mut w = vec![];
        for (i, a) in args.iter().enumerate() {
            mov(&mut w, 10 + i as u32, *a);
        }
        w.extend(gather(op, 10, 100));
        w.push(VM);
        for i in 0..4 {
            copy(&mut w, 200 + i, 100 + i);
        }
        mov(&mut w, 241, 0);
        for i in 0..4 {
            mov(&mut w, 240, i);
            w.extend(store(240, 200 + i));
            mov(&mut w, 200 + i, 0xdeadbeef);
            w.push(VS);
        }
        w.extend(gather(op, 10, 100));
        w.push(VM);
        for i in 0..4 {
            mov(&mut w, 240, 4 + i);
            w.extend(store(240, 100 + i));
            w.push(VS);
        }
        w.push(END);
        c.code = words_bytes(&w);
        for f in c.expected.as_chunks_mut::<24>().0 {
            let values: [u32; 4] = f[16..20].try_into().unwrap();
            f[20..24].copy_from_slice(&values);
        }
        c.label = format!("gather {op} source snapshot and immutable input");
        out.push(c);
    }
    // Plain load and mip store use UNRM too; each packed form interoperates
    // with a plain transfer without conversion of any of the 32 source bits.
    for op in PACKED_OPS {
        let mut w = vec![];
        mov(&mut w, 2, 15);
        mov(&mut w, 3, 0);
        w.extend(packed(if op >= 10 { 0 } else { op }, 255));
        w.push(VM);
        mov(&mut w, 2, 0);
        w.extend(packed(if op >= 10 { op } else { 9 }, 255));
        w.push(VS);
        w.push(END);
        let input = foundation::input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[0] = f[15];
        }
        out.push(Case {
            label: format!("packed {op} interoperates with plain UNRM transfer"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    // Packed stores capture their source at issue; bit patterns are not floats.
    for op in [10, 11] {
        let mut w = vec![];
        mov(&mut w, 2, 15);
        mov(&mut w, 3, 0);
        mov(&mut w, 255, 0x80000001);
        w.extend(packed(op, 255));
        mov(&mut w, 255, 0);
        w.push(VS);
        w.extend(packed(5, 3));
        w.push(VM); // destination aliases consumed mip
        mov(&mut w, 2, 0);
        w.extend(packed(10, 3));
        w.extend([VS, END]);
        let input = foundation::input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[0] = 0x80000001;
            f[15] = 0x80000001;
        }
        out.push(Case {
            label: format!("packed {op} source capture and mip alias"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    out
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut out = vec![];
    for op in GATHER_OPS.into_iter().chain(SAMPLE_OPS) {
        let g = GATHER_OPS.contains(&op);
        let args = if g {
            gather_operands(op, 2, 2, 0, 0, 6f32.to_bits())
        } else {
            sample_operands(op, 7, 0, 8f32.to_bits())
        };
        let good = program(op, &args, 10, 100, 0);
        let issue = args.len() * 2;
        let mut add = |label: &str, w: Vec<u32>| {
            out.push(NegativeCase {
                label: format!("{op} {label}"),
                code: words_bytes(&w),
                input: input(1),
            })
        };
        for wait in [VM, VS] {
            let mut w = good.clone();
            w.retain(|x| *x != wait);
            add("missing completion", w);
        }
        for r in 100..if g { 104 } else { 101 } {
            for write in [false, true] {
                let mut w = good.clone();
                let mut ins = vec![];
                if write {
                    mov(&mut ins, r, 0)
                } else {
                    copy(&mut ins, 200, r)
                };
                w.splice(issue + 2..issue + 2, ins);
                add("pending result access", w);
            }
        }
        let mut w = good.clone();
        w[issue + 2] = VS;
        add("wrong read wait", w);
        let mut w = good.clone();
        w.splice(
            issue + 2..issue + 2,
            if g {
                gather(op, 10, 110)
            } else {
                sample(op, 10, 110)
            },
        );
        add("second issue before wait", w);
        for bit in [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 25,
        ] {
            let mut w = good.clone();
            w[issue] ^= 1 << bit;
            add("noncanonical instruction fields", w);
        }
        for bit in [16, 21, 26, 27, 28, 29, 30, 31] {
            let mut w = good.clone();
            w[issue + 1] ^= 1 << bit;
            add("resource sampler or reserved fields", w);
        }
        for dst in if g {
            vec![0, 1, 253, 254, 255]
        } else {
            vec![0, 1]
        } {
            let mut w = good.clone();
            w[issue + 1] = (w[issue + 1] & !0xff00) | (dst << 8);
            add("destination range", w);
        }
        let mut w = good.clone();
        w[issue + 1] = (w[issue + 1] & !255) | 255;
        add("address range", w);
        for i in 0..args.len() {
            for bits in [0x80000000, 1, 0x7f800000, 0x7fc00000] {
                if i == 0 && ((g && op >= 80) || (!g && op != 235)) && bits == 1 {
                    continue;
                }
                let mut w = good.clone();
                w[i * 2 + 1] = bits;
                add("invalid address value", w);
            }
            let mut w = good.clone();
            w.drain(i * 2..i * 2 + 2);
            add("uninitialized address", w);
        }
        // Exact boundary requirement: reject centers, endpoints and adjacent floats.
        let coordinate = if g {
            args.len()
                - 2
                - usize::from(matches!(
                    op,
                    65 | 68 | 70 | 73 | 76 | 78 | 81 | 84 | 86 | 89 | 92 | 94
                ))
        } else {
            args.len() - 1 - usize::from(matches!(op, 235 | 237 | 239))
        };
        for bits in [
            0,
            1f32.to_bits(),
            0.125f32.to_bits(),
            0.5f32.to_bits() - 1,
            0.5f32.to_bits() + 1,
        ] {
            if !g && bits == 0.125f32.to_bits() {
                continue;
            }
            let mut w = good.clone();
            w[coordinate * 2 + 1] = bits;
            add("coordinate outside exact contract", w);
        }
        if (g && op >= 80) || (!g && op != 235) {
            for bit in [6, 7, 14, 15, 16, 31] {
                let mut w = good.clone();
                w[1] = 1 << bit;
                add("offset unused bit", w);
            }
        }
        let mut w = good.clone();
        w.pop();
        add("missing end", w);
        let mut w = good.clone();
        w.push(END);
        add("trailing instruction", w);
        let mut w = good.clone();
        w.insert(0, 0xbf820000);
        add("branch", w);
        let mut w = good.clone();
        w.insert(0, LGKM);
        add("unrelated LGKM wait", w);
        // Even a zero-valued loaded texel is not a statically known address.
        let mut w = good.clone();
        let mut ins = vec![];
        copy(&mut ins, 10, 100);
        ins.extend(if g {
            gather(op, 10, 110)
        } else {
            sample(op, 10, 110)
        });
        ins.push(VM);
        w.splice(issue + 3..issue + 3, ins);
        add("runtime result as address", w);
        let mut w = good.clone();
        let mut ins = vec![];
        if g {
            mov(&mut ins, 210, (15f32 / 32.0).to_bits());
            ins.extend(sample(32, 210, 150));
        } else {
            mov(&mut ins, 210, 0.5f32.to_bits());
            mov(&mut ins, 211, 0.5f32.to_bits());
            ins.extend(gather(64, 210, 150));
        }
        ins.push(VM);
        w.splice(issue + 3..issue + 3, ins);
        add("mixed image geometry", w);
        // Output mip/coordinate and resource are independent of source geometry.
        let mut w = good.clone();
        w[issue + 4] = 1;
        add("output mip nonzero", w);
        let mut w = good.clone();
        w[issue + 6] = 8;
        add("output coordinate eight", w);
        let mut w = good.clone();
        w[issue + 8] &= !0x1f0000;
        add("source image write", w);
    }
    for op in PACKED_OPS {
        let mut w = vec![];
        mov(&mut w, 3, 0);
        mov(&mut w, 100, 0xdeadbeef);
        w.extend(packed(op, 100));
        w.extend([if op >= 10 { VS } else { VM }, END]);
        let issue = 4;
        let mut add = |label: &str, w: Vec<u32>| {
            out.push(NegativeCase {
                label: format!("packed {op} {label}"),
                code: words_bytes(&w),
                input: foundation::input(1),
            })
        };
        for bit in [0, 1, 3, 8, 9, 12, 13, 14, 15, 16, 17, 25] {
            let mut b = w.clone();
            b[issue] ^= 1 << bit;
            add("flags", b);
        }
        for bit in [16, 21, 26, 30, 31] {
            let mut b = w.clone();
            b[issue + 1] ^= 1 << bit;
            add("descriptor flags", b);
        }
        let mut b = w.clone();
        b.remove(issue + 2);
        add("missing wait", b);
        let mut b = w.clone();
        let mut prefix = vec![];
        mov(&mut prefix, 2, 16);
        b.splice(0..0, prefix);
        add("coordinate sixteen", b);
        if matches!(op, 4 | 5 | 11) {
            let mut b = w.clone();
            b[1] = 1;
            add("nonzero mip", b);
            let mut b = w.clone();
            b.drain(..2);
            add("unknown mip", b);
        }
        if op < 10 {
            for write in [false, true] {
                let mut b = w.clone();
                let mut ins = vec![];
                if write {
                    mov(&mut ins, 100, 0)
                } else {
                    copy(&mut ins, 101, 100)
                };
                b.splice(issue + 2..issue + 2, ins);
                add("pending load", b);
            }
        } else {
            let mut b = w.clone();
            b.drain(2..4);
            add("unknown store source", b);
        }
    }
    out
}
pub fn input_negative_cases() -> Vec<NegativeCase> {
    let mut out = vec![];
    for op in [64, 72, 235, 239] {
        let args = if op < 100 {
            gather_operands(op, 2, 2, 0, 0, 6f32.to_bits())
        } else {
            sample_operands(op, 7, 0, 8f32.to_bits())
        };
        let code = words_bytes(&program(op, &args, 10, 100, 0));
        for lane in [0, 12] {
            for texel in 0..16 {
                for bits in [
                    0, 0x80000000, 1, 0x007fffff, 0xbf800000, 0x7f800000, 0xff800000, 0x7fc00000,
                    0x7f800001,
                ] {
                    let mut input = input(13);
                    input[lane * 24 + texel] = bits;
                    out.push(NegativeCase {
                        label: format!("op={op} invalid frame={lane} texel={texel} bits={bits:x}"),
                        code: code.clone(),
                        input,
                    });
                }
            }
        }
        for len in [0, 1, 23, 25, 4097] {
            out.push(NegativeCase {
                label: format!("op={op} frame length {len}"),
                code: code.clone(),
                input: vec![1f32.to_bits(); len],
            });
        }
    }
    out
}
