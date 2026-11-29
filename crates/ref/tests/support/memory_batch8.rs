// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent bounded sample fixtures. AMD RDNA2 §§8.2.4–5 and LLVM 20.1.8
//! AMDGPUBaseInfo::getAddrSizeMIMGOp: 1D G16 has TWO gradient words.
#![allow(dead_code)]
#[path = "memory_batch.rs"]
mod foundation;
pub use foundation::{Case, END, NegativeCase, VM, VS, copy, mov, words_bytes};
pub const OPS: [u32; 50] = [
    32, 33, 34, 35, 36, 37, 38, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56,
    57, 58, 59, 60, 61, 62, 63, 104, 105, 106, 107, 108, 109, 110, 111, 162, 163, 170, 171, 178,
    179, 186, 187, 232, 233, 234,
];
// Explicit fixture rows (offset, bias, comparison, gradients, trailing LOD/clamp).
// Kept separate from the reference interpreter's opcode classification.
pub fn layout(op: u32) -> (bool, bool, bool, bool, bool) {
    let offset = matches!(op,48..=63|108..=111|178|179|186|187);
    let bias = matches!(op, 37 | 38 | 45 | 46 | 53 | 54 | 61 | 62);
    let compare = matches!(op,40..=47|56..=63|106|107|110|111|170|171|186|187|234);
    let gradient =
        matches!(op,34|35|42|43|50|51|58|59|104..=111|162|163|170|171|178|179|186|187|232..=234);
    let tail = matches!(
        op,
        33 | 35
            | 36
            | 38
            | 41
            | 43
            | 44
            | 46
            | 49
            | 51
            | 52
            | 54
            | 57
            | 59
            | 60
            | 62
            | 105
            | 107
            | 109
            | 111
            | 163
            | 171
            | 179
            | 187
            | 233
    );
    (offset, bias, compare, gradient, tail)
}
pub fn sample(op: u32, address: u32, data: u32) -> Vec<u32> {
    vec![
        0xf0000100 | (op & 127) << 18 | op >> 7,
        address | data << 8 | 4 << 21,
    ]
}
pub fn store(address: u32, data: u32) -> Vec<u32> {
    vec![0xf0240100, address | data << 8 | 2 << 16]
}
pub fn input(lanes: usize) -> Vec<u32> {
    (0..lanes)
        .flat_map(|lane| {
            (0..24).map(move |i| {
                if i < 16 {
                    ((1 + (i * 7 + lane * 3) % 31) as f32 / 8.0).to_bits()
                } else {
                    0xa5000000 | (lane as u32) << 8 | i as u32
                }
            })
        })
        .collect()
}
pub fn operands(op: u32, center: u32, offset: i32, reference: u32) -> Vec<u32> {
    let (o, b, c, g, t) = layout(op);
    let mut a = vec![];
    if o {
        a.push(offset as u32 & 63);
    }
    if b {
        a.push(0);
    }
    if c {
        a.push(reference);
    }
    if g {
        a.extend([0, 0]);
    }
    a.push(((2 * center + 1) as f32 / 32.0).to_bits());
    if t {
        a.push(0);
    }
    a
}
pub fn program(op: u32, args: &[u32], base: u32, dst: u32, cell: u32) -> Vec<u32> {
    let mut w = vec![];
    for (i, a) in args.iter().enumerate() {
        mov(&mut w, base + i as u32, *a);
    }
    w.extend(sample(op, base, dst));
    w.push(VM);
    // The store address may alias old sample operands, but not the live result.
    let outbase = if dst == 240 || dst == 241 { 230 } else { 240 };
    mov(&mut w, outbase, cell);
    mov(&mut w, outbase + 1, 0);
    w.extend(store(outbase, dst));
    w.extend([VS, END]);
    w
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut cases = vec![];
    for op in OPS {
        for n in [0, 7, 15] {
            for offset in if layout(op).0 {
                vec![-32, -16, -1, 0, 1, 15, 31]
            } else {
                vec![0]
            } {
                for reference in if layout(op).2 {
                    vec![0x3e000000, 0x3f800000, 0x40780000]
                } else {
                    vec![0x3f800000]
                } {
                    let args = operands(op, n, offset, reference);
                    let base = if n % 2 == 0 {
                        2
                    } else {
                        256 - args.len() as u32
                    };
                    let dst = if n % 3 == 0 { base } else { 100 };
                    let cell = n % 8;
                    let input = input(lanes);
                    let mut expected = input.clone();
                    let index = (n as i32 + offset).clamp(0, 15) as usize;
                    for f in expected.as_chunks_mut::<24>().0 {
                        f[16 + cell as usize] = if layout(op).2 {
                            if f32::from_bits(reference) <= f32::from_bits(f[index]) {
                                0x3f800000
                            } else {
                                0
                            }
                        } else {
                            f[index]
                        };
                    }
                    cases.push(Case {
                        label: format!("sample {op} center={n} offset={offset} ref={reference:x}"),
                        code: words_bytes(&program(op, &args, base, dst, cell)),
                        input,
                        expected,
                    });
                }
            }
        }
    }
    cases
}
pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut cases = vec![];
    for op in OPS {
        let args = operands(op, 7, 0, 0x3f800000);
        for alias in 0..args.len() {
            let dst = 10 + alias as u32;
            let mut w = vec![];
            for (i, a) in args.iter().enumerate() {
                mov(&mut w, 10 + i as u32, *a);
            }
            w.extend(sample(op, 10, dst));
            mov(&mut w, 200, 1); // unrelated MOV while VM is pending
            w.push(VM);
            copy(&mut w, 220, dst);
            mov(&mut w, 240, 7);
            mov(&mut w, 241, 0);
            w.extend(store(240, 220));
            mov(&mut w, 220, 0);
            w.push(VS);
            // New sample proves source image remained unchanged.
            mov(&mut w, 10, 15.0_f32.to_bits());
            mov(&mut w, 10, (15.0_f32 / 32.0).to_bits());
            w.extend(sample(32, 10, 255));
            w.push(VM);
            mov(&mut w, 240, 0);
            w.extend(store(240, 255));
            w.extend([VS, END]);
            let input = input(lanes);
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[23] = if layout(op).2 {
                    if 1.0 <= f32::from_bits(f[7]) {
                        0x3f800000
                    } else {
                        0
                    }
                } else {
                    f[7]
                };
                f[16] = f[7];
            }
            cases.push(Case {
                label: format!("sample {op} alias={alias} capture and immutable source"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    // One opcode covers every exact center without multiplying all opcode axes.
    for n in 0..16 {
        let input = input(lanes);
        let mut expected = input.clone();
        for frame in expected.as_chunks_mut::<24>().0 {
            frame[16] = frame[n];
        }
        cases.push(Case {
            label: format!("all centers n={n}"),
            code: words_bytes(&program(32, &operands(32, n as u32, 0, 0), 10, 255, 0)),
            input,
            expected,
        });
    }
    // Exact comparison ties, adjacent floats, positive normal endpoints and
    // values above one detect reversed comparison and accidental reference clamping.
    for texel in [0x00800000u32, 0x3f800000, 0x40000000, 0x7f7ffffe] {
        for reference in [texel - 1, texel, texel + 1]
            .into_iter()
            .filter(|bits| (0x00800000..=0x7f7fffff).contains(bits))
        {
            for op in [32, 40, 106, 170, 234] {
                let mut input = input(lanes);
                for f in input.as_chunks_mut::<24>().0 {
                    f[7] = texel;
                }
                let mut expected = input.clone();
                for f in expected.as_chunks_mut::<24>().0 {
                    f[16] = if op == 32 {
                        texel
                    } else if f32::from_bits(reference) <= f32::from_bits(texel) {
                        0x3f800000
                    } else {
                        0
                    };
                }
                cases.push(Case {
                    label: format!("float endpoint op={op} texel={texel:x} ref={reference:x}"),
                    code: words_bytes(&program(op, &operands(op, 7, 0, reference), 10, 100, 0)),
                    input,
                    expected,
                });
            }
        }
    }
    cases
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut out = vec![];
    for op in OPS {
        let args = operands(op, 7, 0, 0x3f800000);
        let good = program(op, &args, 10, 100, 0);
        let issue = args.len() * 2;
        let mut add = |name: &str, w: Vec<u32>| {
            out.push(NegativeCase {
                label: format!("{op} {name}"),
                code: words_bytes(&w),
                input: input(1),
            })
        };
        for (name, wait) in [("missing VM", VM), ("missing VS", VS)] {
            let mut w = good.clone();
            w.retain(|v| *v != wait);
            add(name, w);
        }
        for write in [false, true] {
            let mut w = good.clone();
            let mut insert = vec![];
            if write {
                mov(&mut insert, 100, 0)
            } else {
                copy(&mut insert, 150, 100)
            };
            w.splice(issue + 2..issue + 2, insert);
            add("pending destination access", w);
        }
        for bit in [1, 2, 3, 6, 7, 9, 12, 13, 14, 15, 16, 17, 25] {
            let mut w = good.clone();
            w[issue] ^= 1 << bit;
            add("sample flags", w);
        }
        for bit in [16, 21, 26, 30, 31] {
            let mut w = good.clone();
            w[issue + 1] ^= 1 << bit;
            add("resource sampler flags", w);
        }
        for i in 0..args.len() {
            let mut w = good.clone();
            w[i * 2 + 1] = 0x80000000;
            add("invalid address word", w);
            let mut w = good.clone();
            w.drain(i * 2..i * 2 + 2);
            add("uninitialized address word", w);
        }
        let mut w = good.clone();
        w.pop();
        add("missing end", w);
        let mut w = good.clone();
        w.push(END);
        add("trailing end", w);
        let mut w = good.clone();
        w.insert(0, 0xbf820000);
        add("branch even if fallthrough", w);
        let mut w = good.clone();
        w[issue + 1] = (w[issue + 1] & !255) | 255;
        add("address span or unknown", w);
        for dst in [0, 1] {
            let mut w = good.clone();
            w[issue + 1] = (w[issue + 1] & !0xff00) | (dst << 8);
            add("reserved destination", w);
        }
        // Output descriptor only, coordinate <=7 and mip zero.
        for (name, delta) in [("write source", 0u32), ("wrong output resource", 4)] {
            let mut w = good.clone();
            let pos = w.len() - 3;
            w[pos] = (w[pos] & !0x1f0000) | delta << 16;
            add(name, w);
        }
        let mut w = good.clone();
        let pos = w.len() - 7;
        w[pos] = 8;
        add("output coordinate", w);
        let mut w = good.clone();
        let pos = w.len() - 5;
        w[pos] = 1;
        add("output mip", w);
        let mut w = good.clone();
        w.insert(0, 0xbf8cc07f);
        add("unrelated LGKM wait", w);
    }
    out
}
pub fn input_negative_cases() -> Vec<NegativeCase> {
    let code = words_bytes(&program(32, &operands(32, 0, 0, 0), 10, 100, 0));
    let mut out = vec![];
    for lane in 0..13 {
        for texel in 0..16 {
            for bits in [
                0, 0x80000000, 1, 0x007fffff, 0xbf800000, 0x7f800000, 0xff800000, 0x7fc00000,
                0x7f800001,
            ] {
                let mut input = input(13);
                input[lane * 24 + texel] = bits;
                out.push(NegativeCase {
                    label: format!("invalid input lane={lane} texel={texel} bits={bits:x}"),
                    code: code.clone(),
                    input,
                });
            }
        }
    }
    out
}
