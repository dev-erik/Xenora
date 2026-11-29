// SPDX-License-Identifier: GPL-3.0-or-later
//! Batch6 literal memory cases, derived from AMD RDNA2 §§7,10.4,12.13.
#![allow(dead_code)]
#[path = "memory_batch.rs"]
mod foundation;
pub use foundation::{Case, END, LGKM, NegativeCase, VS, mov, words_bytes};
pub const DS_OPS: [u32; 11] = [15, 47, 56, 79, 111, 120, 222, 223, 254, 255, 52];
pub const SMEM_OPS: [u32; 10] = [0, 1, 2, 3, 4, 8, 9, 10, 11, 12];
pub fn st64(op: u32) -> bool {
    matches!(op, 15 | 47 | 56 | 79 | 111 | 120)
}
pub fn ds(op: u32, data: u32, data1: u32, dst: u32, offset: u32) -> Vec<u32> {
    vec![
        0xd8000000 | op << 18 | offset,
        2 | data << 8 | data1 << 16 | dst << 24,
    ]
}
pub fn smem(op: u32, data: u32, offset: i32) -> Vec<u32> {
    vec![
        0xf4000000 | op << 18 | data << 6,
        0xfa000000 | (offset as u32 & 0x1fffff),
    ]
}
fn base_matrix(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    for op in DS_OPS {
        let expanded = st64(op);
        let frame = if expanded { 264 } else { 24 };
        let width = match op {
            79 | 111 | 120 => 8,
            222 | 254 => 12,
            223 | 255 => 16,
            _ => 4,
        };
        let n = width / 4;
        let read = matches!(op, 56 | 120 | 254 | 255);
        let ret = read || matches!(op, 47 | 111 | 52);
        let dual = expanded;
        for reverse in [false, true] {
            let mut w = vec![];
            for i in 0..n {
                mov(&mut w, 3 + i as u32, 0x12345678 + i as u32);
                mov(&mut w, 8 + i as u32, 0xaabbccdd + i as u32);
            }
            let encoded = if dual {
                if reverse { 1 } else { 256 }
            } else {
                0
            };
            w.extend(ds(
                op,
                if read { 0 } else { 3 },
                if dual && !read || op == 52 { 8 } else { 0 },
                if ret { 16 } else { 0 },
                encoded,
            ));
            w.push(LGKM);
            if ret {
                let result = n * if dual { 2 } else { 1 };
                for i in 0..result {
                    w.extend(ds(13, 16 + i as u32, 0, 0, (32 + i * 4) as u32));
                    w.push(LGKM);
                }
            }
            w.push(END);
            let input: Vec<u32> = (0..lanes * frame).map(|i| 0x80000000 + i as u32).collect();
            let mut expected = input.clone();
            for (lane, f) in expected.chunks_exact_mut(frame).enumerate() {
                let a = if dual && reverse { width * 64 / 4 } else { 0 };
                let b = if dual && !reverse { width * 64 / 4 } else { 0 };
                if ret {
                    for i in 0..n {
                        f[8 + i] = input[lane * frame + a + i];
                        if dual {
                            f[8 + n + i] = input[lane * frame + b + i];
                        }
                    }
                }
                if !read {
                    if op == 52 {
                        f[0] = input[lane * frame].wrapping_sub(0x12345678);
                    } else {
                        for i in 0..n {
                            f[a + i] = 0x12345678 + i as u32;
                            if dual {
                                f[b + i] = 0xaabbccdd + i as u32;
                            }
                        }
                    }
                }
            }
            out.push(Case {
                label: format!("DS batch6 op={op} reverse={reverse}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    for op in SMEM_OPS {
        let n = 1usize << (op % 8);
        for offset in [0, 64 - n * 4] {
            let mut w = smem(op, 4, offset as i32);
            w.push(LGKM);
            for i in 0..n {
                w.push(0x7e060200 | (4 + i as u32));
                w.extend(foundation::memory(2, 28, 3, (i * 4) as i16));
                w.push(VS);
            }
            w.push(END);
            let input = foundation::input(lanes);
            let mut expected = input.clone();
            let wave = if lanes == 64 { 64 } else { 32 };
            for (lane, f) in expected.as_chunks_mut::<24>().0.iter_mut().enumerate() {
                let base = (lane / wave) * wave * 24 + offset / 4;
                f[..n].copy_from_slice(&input[base..base + n]);
            }
            out.push(Case {
                label: format!("SMEM op={op} offset={offset}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    out
}
fn base_interactions(lanes: usize) -> Vec<Case> {
    let mut out = vec![];
    // Source region stays immutable even when the first lane overwrites its output.
    let mut w = vec![];
    mov(&mut w, 3, 0xdeadbeef);
    w.extend(foundation::memory(2, 28, 3, 0));
    w.push(VS);
    w.extend(smem(0, 4, 0));
    w.push(LGKM);
    w.push(0x7e080204);
    w.extend(foundation::memory(2, 28, 4, 4));
    w.extend([VS, END]);
    let input = foundation::input(lanes);
    let mut expected = input.clone();
    let wave = if lanes == 64 { 64 } else { 32 };
    for (lane, f) in expected.as_chunks_mut::<24>().0.iter_mut().enumerate() {
        f[0] = 0xdeadbeef;
        f[1] = input[(lane / wave) * wave * 24];
    }
    out.push(Case {
        label: "SMEM immutable uniform source separate from private output".into(),
        code: words_bytes(&w),
        input,
        expected,
    });
    // Scalar and vector register numbers belong to separate readiness banks.
    let mut w = smem(0, 4, 0);
    mov(&mut w, 4, 0x12345678);
    w.push(LGKM);
    w.push(0x7e060204);
    w.extend(foundation::memory(2, 28, 3, 4));
    w.extend([VS, END]);
    let input = foundation::input(lanes);
    let mut expected = input.clone();
    for (lane, f) in expected.as_chunks_mut::<24>().0.iter_mut().enumerate() {
        f[1] = input[(lane / wave) * wave * 24];
    }
    out.push(Case {
        label: "SMEM scalar/vector bank independence".into(),
        code: words_bytes(&w),
        input,
        expected,
    });
    out
}
fn base_negatives() -> Vec<NegativeCase> {
    let mut out = vec![];
    let mut add = |label: String, w: Vec<u32>, frame: usize| {
        out.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: vec![0x12345678; frame],
        })
    };
    for op in SMEM_OPS {
        let n = 1usize << (op % 8);
        for displacement in [-4, 1, (68 - n * 4) as i32, 64, 0xfffff] {
            let mut w = smem(op, 4, displacement);
            w.extend([LGKM, END]);
            add(format!("SMEM bounds/alignment {op} {displacement}"), w, 24);
        }
        for i in 0..n {
            let mut w = smem(op, 4, 0);
            w.push(0x7e060200 | (4 + i as u32));
            w.extend([LGKM, END]);
            add(format!("SMEM pending word {op} {i}"), w, 24);
        }
        for wait in [0, foundation::VM, VS] {
            let mut w = smem(op, 4, 0);
            if wait != 0 {
                w.push(wait);
            }
            w.push(END);
            add(format!("SMEM wrong wait {op} {wait}"), w, 24);
        }
        for (field, bit) in [
            (0, 13),
            (0, 14),
            (0, 15),
            (0, 16),
            (0, 17),
            (1, 21),
            (1, 24),
            (1, 25),
        ] {
            let mut w = smem(op, 4, 0);
            w[field] ^= 1 << bit;
            w.extend([LGKM, END]);
            add(format!("SMEM flag {op} {field} {bit}"), w, 24);
        }
        for base in [2, 4, 104, 106] {
            let mut w = smem(op, 4, 0);
            w[0] |= base / 2;
            w.extend([LGKM, END]);
            add(format!("SMEM base {op} {base}"), w, 24);
        }
        for data in [0, 2, 105, 106] {
            if data == 105 && n == 1 {
                continue;
            }
            let mut w = smem(op, data, 0);
            w.extend([LGKM, END]);
            add(format!("SMEM destination {op} {data}"), w, 24);
        }
        for segment in [0, 1] {
            let mut w = smem(op, 4, 0);
            w.push(LGKM);
            w.extend(foundation::memory(segment, 12, 3, 0));
            w.extend([foundation::VM, LGKM, END]);
            add(format!("SMEM forbidden memory {op} {segment}"), w, 24);
        }
    }
    for op in DS_OPS {
        let expanded = st64(op);
        let frame = if expanded { 264 } else { 24 };
        let size = match op {
            79 | 111 | 120 => 8,
            222 | 254 => 12,
            223 | 255 => 16,
            _ => 4,
        };
        let read = matches!(op, 56 | 120 | 254 | 255);
        let ret = read || matches!(op, 47 | 111 | 52);
        let n = size / 4;
        let mut prefix = vec![];
        for i in 0..n {
            mov(&mut prefix, 3 + i as u32, 1);
            mov(&mut prefix, 8 + i as u32, 2);
        }
        for disp in if expanded {
            vec![0, 0x0101, 0x0200, 0xff00]
        } else {
            vec![64, 1, 52]
        } {
            if !expanded && size == 4 && disp == 52 {
                continue;
            }
            if expanded && size == 4 && disp == 0x0200 {
                continue;
            }
            let mut w = prefix.clone();
            w.extend(ds(
                op,
                if read { 0 } else { 3 },
                if expanded && !read || op == 52 { 8 } else { 0 },
                if ret { 16 } else { 0 },
                disp,
            ));
            w.extend([LGKM, END]);
            add(format!("DS span {op} {disp}"), w, frame);
        }
        let raw = ds(
            op,
            if read { 0 } else { 3 },
            if expanded && !read || op == 52 { 8 } else { 0 },
            if ret { 16 } else { 0 },
            if expanded { 256 } else { 0 },
        );
        for wait in [0, foundation::VM, VS] {
            let mut w = prefix.clone();
            w.extend(&raw);
            if wait != 0 {
                w.push(wait);
            }
            w.push(END);
            add(format!("DS wait {op} {wait}"), w, frame);
        }
        if ret {
            for i in 0..n * if expanded { 2 } else { 1 } {
                let mut w = prefix.clone();
                w.extend(&raw);
                mov(&mut w, 16 + i as u32, 0);
                w.extend([LGKM, END]);
                add(format!("DS pending word {op} {i}"), w, frame);
            }
        }
    }
    out
}

pub fn buffer(op: u32, data: u32, offset: u32) -> Vec<u32> {
    let resource = if matches!(op, 38 | 39) {
        0
    } else {
        (op % 4) * 4
    };
    vec![
        0xe0001000 | op << 18 | offset,
        0x80000002 | data << 8 | (resource / 4) << 16,
    ]
}
pub fn typed(op: u32, data: u32, offset: u32) -> Vec<u32> {
    let format = [20, 62, 72, 75][(op % 4) as usize];
    vec![
        0xe8001000 | (op & 7) << 16 | format << 19 | offset,
        0x80000002 | data << 8 | (op >> 3) << 21,
    ]
}
fn raw_store(n: usize, data: u32, offset: u32) -> Vec<u32> {
    vec![
        0xe0001000 | [28, 29, 31, 30][n - 1] << 18 | offset,
        0x80000002 | data << 8,
    ]
}
pub fn matrix(lanes: usize) -> Vec<Case> {
    let mut out = base_matrix(lanes);
    out.insert(
        0,
        Case {
            label: "DS_NOP canonical".into(),
            code: words_bytes(&[0xd8500000, 0, END]),
            input: foundation::input(lanes),
            expected: foundation::input(lanes),
        },
    );
    for global in [false, true] {
        for ret in [false, true] {
            if global && !ret {
                continue;
            }
            for (old, src, new) in [
                (3, 5, 0),
                (5, 5, 0),
                (9, 5, 4),
                (0xffffffff, 1, 0xfffffffe),
                (0x80000000, 0x7fffffff, 1),
                (0x7fffffff, 0x80000000, 0),
            ] {
                let mut w = vec![];
                mov(&mut w, 3, src);
                w.extend(if global {
                    vec![
                        0xdcd08000 | u32::from(ret) << 16,
                        0x007d0300 | if ret { 4 << 24 } else { 0 },
                    ]
                } else {
                    vec![0xe0d01000 | u32::from(ret) << 14, 0x80000302]
                });
                if !ret || global {
                    mov(&mut w, 3, 0xdeadbeef);
                }
                w.push(if ret { foundation::VM } else { VS });
                if ret {
                    w.extend(if global {
                        foundation::memory(2, 28, 4, 16)
                    } else {
                        raw_store(1, 3, 16)
                    });
                    w.push(VS);
                }
                w.push(END);
                let mut input = foundation::input(lanes);
                for f in input.as_chunks_mut::<24>().0 {
                    f[0] = old;
                }
                let mut expected = input.clone();
                for f in expected.as_chunks_mut::<24>().0 {
                    f[0] = new;
                    if ret {
                        f[4] = old;
                    }
                }
                out.push(Case {
                    label: format!("CSUB global={global} ret={ret} old={old:x} src={src:x}"),
                    code: words_bytes(&w),
                    input,
                    expected,
                });
            }
        }
    }

    for typed_mode in [false, true] {
        let ops: Vec<u32> = if typed_mode {
            (0..16).collect()
        } else {
            vec![38, 39, 128, 129, 130, 131, 132, 133, 134, 135]
        };
        for op in ops {
            let d16 = !typed_mode || op >= 8;
            let n = if matches!(op, 38 | 39) {
                1
            } else {
                op as usize % 4 + 1
            };
            let store = if typed_mode {
                op % 8 >= 4
            } else {
                op == 39 || op >= 132
            };
            let hi = matches!(op, 38 | 39);
            for offset in [0, 64 - n * 4] {
                let mut w = vec![];
                let src = [0x8001ffff, 0x12340000, 0x87654321, 0xfedcba98];
                for (i, v) in src.into_iter().enumerate() {
                    mov(&mut w, 3 + i as u32, v);
                }
                let emit = |op, data, offset| {
                    if typed_mode {
                        typed(op, data, offset)
                    } else {
                        buffer(op, data, offset)
                    }
                };
                if !store {
                    if d16 {
                        w.extend(emit(
                            if typed_mode {
                                op + 4
                            } else if hi {
                                39
                            } else {
                                op + 4
                            },
                            3,
                            offset as u32,
                        ));
                        w.push(VS);
                    }
                    if !d16 {
                        for i in 0..n {
                            mov(&mut w, 16 + i as u32, 0xa5c3e187);
                        }
                    }
                }
                w.extend(emit(op, if store { 3 } else { 16 }, offset as u32));
                w.push(if store { VS } else { foundation::VM });
                if !store {
                    w.extend(if d16 {
                        emit(if hi { 39 } else { op + 4 }, 16, 32)
                    } else {
                        raw_store(n, 16, 32)
                    });
                    w.push(VS);
                }
                w.push(END);
                let input = foundation::input(lanes);
                let mut expected = input.clone();
                for (lane, f) in expected.as_chunks_mut::<24>().0.iter_mut().enumerate() {
                    if d16 {
                        let components = if hi {
                            vec![0x8001]
                        } else {
                            vec![0xffff, 0x8001, 0, 0x1234]
                        };
                        f[offset / 4..offset / 4 + n].copy_from_slice(&components[..n]);
                        if !store {
                            f[8..8 + n].copy_from_slice(&components[..n]);
                        }
                    } else if store {
                        f[offset / 4..offset / 4 + n].copy_from_slice(&src[..n]);
                    } else {
                        f[8..8 + n].copy_from_slice(
                            &input[lane * 24 + offset / 4..lane * 24 + offset / 4 + n],
                        );
                    }
                }
                out.push(Case {
                    label: format!(
                        "typed={typed_mode} op={op} offset={offset} D16 proven store/load"
                    ),
                    code: words_bytes(&w),
                    input,
                    expected,
                });
            }
        }
    }
    out
}

fn prior_interactions(lanes: usize) -> Vec<Case> {
    let mut out = base_interactions(lanes);
    // A two/four-wave dispatch proves that uniform source selection restarts per wave.
    let wave = if lanes == 64 { 64 } else { 32 };
    let mut w = smem(0, 4, 0);
    w.extend([LGKM, 0x7e060204]);
    w.extend(foundation::memory(2, 28, 3, 4));
    w.extend([VS, END]);
    let input = foundation::input(128);
    let mut expected = input.clone();
    for (lane, f) in expected.as_chunks_mut::<24>().0.iter_mut().enumerate() {
        f[1] = input[(lane / wave) * wave * 24];
    }
    out.push(Case {
        label: format!("SMEM 128 logical frames wave={wave}"),
        code: words_bytes(&w),
        input,
        expected,
    });
    for (old, a, b, new) in [
        (3, 5, 7, 10),
        (5, 5, 7, 0),
        (9, 5, 7, 4),
        (0xfffffffe, 0xffffffff, 5, 3),
        (0x80000000, 1, 7, 0x7fffffff),
    ] {
        let mut w = vec![];
        mov(&mut w, 3, a);
        mov(&mut w, 4, b);
        w.extend(ds(52, 3, 4, 3, 0));
        w.extend([0xd8500000, 0]);
        mov(&mut w, 4, 0xdeadbeef);
        mov(&mut w, 2, 4);
        w.push(LGKM);
        mov(&mut w, 2, 0);
        w.extend(ds(13, 3, 0, 0, 16));
        w.extend([LGKM, END]);
        let mut input = foundation::input(lanes);
        for f in input.as_chunks_mut::<24>().0 {
            f[0] = old;
        }
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[0] = new;
            f[4] = old;
        }
        out.push(Case {
            label: format!("WRAP literal alias/capture {old:x}/{a:x}/{b:x}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    for op in [47, 111] {
        let n = if op == 47 { 1 } else { 2 };
        let mut w = vec![];
        for i in 0..n {
            mov(&mut w, 3 + i as u32, 0x11223344 + i as u32);
            mov(&mut w, 5 + i as u32, 0xaabbccdd + i as u32);
        }
        w.extend(ds(op, 3, 5, 3, 256));
        w.extend([0xd8500000, 0]);
        mov(&mut w, 2, 128);
        w.push(LGKM);
        mov(&mut w, 2, 0);
        for i in 0..n * 2 {
            w.extend(ds(13, 3 + i as u32, 0, 0, (32 + i * 4) as u32));
            w.push(LGKM);
        }
        w.push(END);
        let input: Vec<u32> = (0..lanes * 264).map(|i| 0x80000000 + i as u32).collect();
        let mut expected = input.clone();
        for (lane, f) in expected.as_chunks_mut::<264>().0.iter_mut().enumerate() {
            for i in 0..n {
                f[8 + i] = input[lane * 264 + i];
                f[8 + n + i] = input[lane * 264 + n * 64 + i];
                f[i] = 0x11223344 + i as u32;
                f[n * 64 + i] = 0xaabbccdd + i as u32;
            }
        }
        out.push(Case {
            label: format!("ST64 complete source/result alias op={op}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    // Proof survives a disjoint write, and is restored by a later D16 store.
    for restore in [false, true] {
        let mut w = vec![];
        mov(&mut w, 3, 0x8001ffff);
        w.extend(buffer(133, 3, 0));
        w.push(VS);
        mov(&mut w, 4, 0xdeadbeef);
        w.extend(raw_store(1, 4, if restore { 0 } else { 16 }));
        w.push(VS);
        if restore {
            w.extend(buffer(133, 3, 0));
            w.push(VS);
        }
        w.extend(buffer(129, 5, 0));
        w.push(foundation::VM);
        w.extend(raw_store(1, 5, 32));
        w.extend([VS, END]);
        let input = foundation::input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[0] = 65535;
            f[1] = 32769;
            if !restore {
                f[4] = 0xdeadbeef;
            }
            f[8] = 0x8001ffff;
        }
        out.push(Case {
            label: format!("D16 disjoint/restored proof restore={restore}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    out
}
fn prior_negatives() -> Vec<NegativeCase> {
    let mut out = base_negatives();
    let mut add = |label: String, w: Vec<u32>| {
        out.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: foundation::input(1),
        })
    };
    for typed_mode in [false, true] {
        let ops: Vec<u32> = if typed_mode {
            (0..16).collect()
        } else {
            vec![38, 39, 128, 129, 130, 131, 132, 133, 134, 135]
        };
        for op in ops {
            let d16 = !typed_mode || op >= 8;
            let n = if matches!(op, 38 | 39) {
                1
            } else {
                op as usize % 4 + 1
            };
            let store = if typed_mode {
                op % 8 >= 4
            } else {
                op == 39 || op >= 132
            };
            let emit = |o, d, a| {
                if typed_mode {
                    typed(o, d, a)
                } else {
                    buffer(o, d, a)
                }
            };
            let mut prefix = vec![];
            for i in 0..4 {
                mov(&mut prefix, 3 + i, 0x12345678);
                mov(&mut prefix, 16 + i, 0xa5c30000);
            }
            let storeop = if typed_mode {
                op + 4
            } else if op == 38 {
                39
            } else {
                op + 4
            };
            if d16 && !store {
                let mut w = prefix.clone();
                w.extend(emit(op, 16, 0));
                w.extend([foundation::VM, END]);
                add(format!("unproven D16 typed={typed_mode} op={op}"), w);
                for byte in 0..n * 4 {
                    let mut w = prefix.clone();
                    w.extend(emit(storeop, 3, 0));
                    w.push(VS);
                    w.extend([0xe0601000 | byte as u32, 0x80000302]);
                    w.push(VS);
                    w.extend(emit(op, 16, 0));
                    w.extend([foundation::VM, END]);
                    add(
                        format!(
                            "raw byte invalidates proof typed={typed_mode} op={op} byte={byte}"
                        ),
                        w,
                    );
                }
                for cell in 0..n {
                    let mut w = prefix.clone();
                    w.extend(emit(storeop, 3, 0));
                    w.push(VS);
                    w.extend([0xe0c81000 | (cell * 4) as u32, 0x80000302]);
                    w.push(VS);
                    w.extend(emit(op, 16, 0));
                    w.extend([foundation::VM, END]);
                    add(
                        format!("atomic invalidates proof typed={typed_mode} op={op} cell={cell}"),
                        w,
                    );
                }

                prefix.extend(emit(storeop, 3, 0));
                prefix.push(VS);
            }
            let wait = if store { VS } else { foundation::VM };
            let raw = emit(op, if store { 3 } else { 16 }, 0);
            for wrong in [0, LGKM, if store { foundation::VM } else { VS }] {
                let mut w = prefix.clone();
                w.extend(&raw);
                if wrong != 0 {
                    w.push(wrong);
                }
                w.push(END);
                add(format!("typed wait {typed_mode} {op} {wrong}"), w);
            }
            for displacement in [1, 65 - n as u32 * 4, 4095] {
                let mut w = prefix.clone();
                w.extend(emit(op, if store { 3 } else { 16 }, displacement));
                w.extend([wait, END]);
                add(format!("typed span {typed_mode} {op} {displacement}"), w);
            }
            for (field, bit) in if typed_mode {
                vec![(0, 13), (0, 14), (0, 15), (1, 22), (1, 23), (1, 24)]
            } else {
                vec![
                    (0, 13),
                    (0, 14),
                    (0, 15),
                    (0, 16),
                    (0, 17),
                    (1, 21),
                    (1, 22),
                    (1, 23),
                    (1, 24),
                ]
            } {
                let mut w = prefix.clone();
                let mut bad = raw.clone();
                bad[field] ^= 1 << bit;
                w.extend(bad);
                w.extend([wait, END]);
                add(format!("typed fields {typed_mode} {op} {field}/{bit}"), w);
            }
            let words = if d16 { n.div_ceil(2) } else { n };
            if !store {
                for i in 0..words {
                    let mut w = prefix.clone();
                    w.extend(&raw);
                    mov(&mut w, 16 + i as u32, 0);
                    w.extend([wait, END]);
                    add(format!("typed pending {typed_mode} {op} {i}"), w);
                }
            }
            if typed_mode {
                for fmt in [0, 11, 27, 34, 20, 62, 72, 75] {
                    if fmt == [20, 62, 72, 75][op as usize % 4] {
                        continue;
                    }
                    let mut w = prefix.clone();
                    let mut bad = raw.clone();
                    bad[0] = (bad[0] & !0x03f80000) | fmt << 19;
                    w.extend(bad);
                    w.extend([wait, END]);
                    add(format!("typed format {op} {fmt}"), w);
                }
            }
        }
    }
    for (field, bit) in [
        (0, 0),
        (0, 8),
        (0, 16),
        (0, 17),
        (1, 0),
        (1, 8),
        (1, 16),
        (1, 24),
    ] {
        let mut w = vec![0xd8500000, 0];
        w[field] |= 1 << bit;
        w.push(END);
        add(format!("NOP unused fields {field}/{bit}"), w);
    }
    let mut w = vec![];
    mov(&mut w, 3, 1);
    w.extend(ds(13, 3, 0, 0, 0));
    w.extend([0xd8500000, 0, END]);
    add("NOP cannot replace LGKM".into(), w);
    let mut w = vec![];
    mov(&mut w, 3, 5);
    w.extend([0xdcd08000, 0x007d0300, VS, END]);
    add("GLOBAL CSUB requires GLC".into(), w);
    add(
        "FLAT opcode52 does not exist".into(),
        vec![0xdcd00000, 0x007d0300, VS, LGKM, END],
    );
    out
}

pub fn interaction_cases(lanes: usize) -> Vec<Case> {
    let mut out = prior_interactions(lanes);
    // A full overwrite defines both halves after an odd formatted load.
    for (typed_mode, op) in [
        (false, 38),
        (false, 128),
        (false, 130),
        (true, 8),
        (true, 10),
    ] {
        let emit = |o, d, a| {
            if typed_mode {
                typed(o, d, a)
            } else {
                buffer(o, d, a)
            }
        };
        let store = if op == 38 { 39 } else { op + 4 };
        let n = if op == 38 { 1 } else { op as usize % 4 + 1 };
        let mut w = vec![];
        mov(&mut w, 3, 0x8001ffff);
        mov(&mut w, 4, 0x12340000);
        w.extend(emit(store, 3, 0));
        w.push(VS);
        w.extend(emit(op, 16, 0));
        w.push(foundation::VM);
        mov(&mut w, 16 + (n / 2) as u32, 0xdeadbeef);
        w.extend(raw_store(1, 16 + (n / 2) as u32, 32));
        w.extend([VS, END]);
        let input = foundation::input(lanes);
        let mut expected = input.clone();
        for f in expected.as_chunks_mut::<24>().0 {
            f[..n].copy_from_slice(if op == 38 {
                &[32769]
            } else {
                &[65535, 32769, 0][..n]
            });
            f[8] = 0xdeadbeef;
        }
        out.push(Case {
            label: format!("D16 full overwrite restores defined word typed={typed_mode} op={op}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }

    for typed_mode in [false, true] {
        for n in 1usize..=4 {
            let words = n.div_ceil(2);
            let data = 256 - words as u32;
            let mut w = vec![];
            for i in 0..words {
                mov(&mut w, data + i as u32, [0x8001ffff, 0x12340000][i]);
            }
            w.extend(if typed_mode {
                typed(11 + n as u32, data, 0)
            } else {
                buffer(131 + n as u32, data, 0)
            });
            w.push(VS);
            for i in 0..words {
                mov(&mut w, data + i as u32, 0xa5c3e187);
            }
            w.extend(if typed_mode {
                typed(7 + n as u32, data, 0)
            } else {
                buffer(127 + n as u32, data, 0)
            });
            w.push(foundation::VM);
            w.extend(if typed_mode {
                typed(11 + n as u32, data, 32)
            } else {
                buffer(131 + n as u32, data, 32)
            });
            w.extend([VS, END]);
            let input = foundation::input(lanes);
            let mut expected = input.clone();
            for f in expected.as_chunks_mut::<24>().0 {
                f[..n].copy_from_slice(&[65535, 32769, 0, 4660][..n]);
                f[8..8 + n].copy_from_slice(&[65535, 32769, 0, 4660][..n]);
            }
            out.push(Case {
                label: format!("D16 high register typed={typed_mode} n={n}"),
                code: words_bytes(&w),
                input,
                expected,
            });
        }
    }
    for op in [15, 47, 56, 79, 111, 120, 222, 223, 254, 255] {
        let wide = st64(op);
        let frame = if wide { 264 } else { 24 };
        let n = match op {
            79 | 111 | 120 => 2,
            222 | 254 => 3,
            223 | 255 => 4,
            _ => 1,
        };
        let base = if wide { 1024 - 64 * n * 4 - n * 4 } else { 48 };
        let read = matches!(op, 56 | 120 | 254 | 255);
        let ret = read || matches!(op, 47 | 111);
        let data = 256 - n;
        let dst = 256 - n * if wide { 2 } else { 1 };
        let mut w = vec![];
        mov(&mut w, 2, base as u32);
        for i in 0..n {
            mov(&mut w, (data + i) as u32, 0x11223344 + i as u32);
            mov(&mut w, 8 + i as u32, 0xaabbccdd + i as u32);
        }
        w.extend(ds(
            op,
            if read { 0 } else { data as u32 },
            if wide && !read { 8 } else { 0 },
            if ret { dst as u32 } else { 0 },
            if wide { 256 } else { 0 },
        ));
        if !ret {
            for i in 0..n {
                mov(&mut w, (data + i) as u32, 0);
            }
        }
        mov(&mut w, 2, 0);
        w.push(LGKM);
        if ret {
            for i in 0..n * if wide { 2 } else { 1 } {
                w.extend(ds(13, (dst + i) as u32, 0, 0, (i * 4) as u32));
                w.push(LGKM);
            }
        }
        w.push(END);
        let input: Vec<u32> = (0..lanes * frame).map(|i| 0x80000000 + i as u32).collect();
        let mut expected = input.clone();
        for (lane, f) in expected.chunks_exact_mut(frame).enumerate() {
            if !read {
                for i in 0..n {
                    f[base / 4 + i] = 0x11223344 + i as u32;
                    if wide {
                        f[base / 4 + 64 * n + i] = 0xaabbccdd + i as u32;
                    }
                }
            }
            if ret {
                for i in 0..n {
                    f[i] = input[lane * frame + base / 4 + i];
                    if wide {
                        f[n + i] = input[lane * frame + base / 4 + 64 * n + i];
                    }
                }
            }
        }
        out.push(Case {
            label: format!("DS high regs end span op={op} base={base}"),
            code: words_bytes(&w),
            input,
            expected,
        });
    }
    out
}
pub fn negative_cases() -> Vec<NegativeCase> {
    let mut out = prior_negatives();
    let mut add = |label: String, w: Vec<u32>| {
        out.push(NegativeCase {
            label,
            code: words_bytes(&w),
            input: foundation::input(1),
        })
    };
    for (typed_mode, op) in [
        (false, 38),
        (false, 128),
        (false, 130),
        (true, 8),
        (true, 10),
    ] {
        let emit = |o, d, a| {
            if typed_mode {
                typed(o, d, a)
            } else {
                buffer(o, d, a)
            }
        };
        let store = if op == 38 { 39 } else { op + 4 };
        let n = if op == 38 { 1 } else { op as usize % 4 + 1 };
        let last = 16 + (n / 2) as u32;
        for use_kind in 0..3 {
            let mut w = vec![];
            mov(&mut w, 3, 0x8001ffff);
            mov(&mut w, 4, 0x12340000);
            mov(&mut w, last, 0xa5c3e187);
            w.extend(emit(store, 3, 0));
            w.push(VS);
            w.extend(emit(op, 16, 0));
            w.push(foundation::VM);
            match use_kind {
                0 => w.extend(raw_store(1, last, 32)),
                1 => w.extend(buffer(if op == 38 { 132 } else { 39 }, last, 32)),
                _ => w.push(0x7e280300 | last),
            }
            w.extend([VS, END]);
            add(
                format!("D16 undefined half consumption typed={typed_mode} op={op} use={use_kind}"),
                w,
            );
        }
    }
    let mut w = smem(0, 4, 0);
    w.extend([LGKM, 0xd5810003, 0x02010004, END]);
    add("scalar V_MOV e64 forbidden".into(), w);

    for typed_mode in [false, true] {
        for op in if typed_mode {
            (0..16).collect::<Vec<_>>()
        } else {
            vec![38, 39, 128, 129, 130, 131, 132, 133, 134, 135]
        } {
            let store = if typed_mode {
                op % 8 >= 4
            } else {
                op == 39 || op >= 132
            };
            let n = if op < 40 && !typed_mode {
                1
            } else {
                op as usize % 4 + 1
            };
            let d16 = !typed_mode || op >= 8;
            let words = if d16 { n.div_ceil(2) } else { n };
            let emit = |o, d| {
                if typed_mode {
                    typed(o, d, 0)
                } else {
                    buffer(o, d, 0)
                }
            };
            let mut prefix = vec![];
            for i in 0..4 {
                mov(&mut prefix, 3 + i, 0);
                mov(&mut prefix, 16 + i, 0);
            }
            if d16 && !store {
                prefix.extend(emit(if op == 38 { 39 } else { op + 4 }, 3));
                prefix.push(VS);
            }
            let expected = if typed_mode || op < 40 {
                0
            } else {
                (op % 4) * 4
            };
            for resource in [0, 4, 8, 12, 100, 104, 124] {
                if resource == expected {
                    continue;
                }
                let mut w = prefix.clone();
                let mut raw = emit(op, if store { 3 } else { 16 });
                raw[1] = (raw[1] & !0x1f0000) | (resource / 4) << 16;
                w.extend(raw);
                w.extend([if store { VS } else { foundation::VM }, END]);
                add(
                    format!("resource typed={typed_mode} op={op} resource={resource}"),
                    w,
                );
            }
            if !store {
                for i in 0..words {
                    let mut w = prefix.clone();
                    for j in 0..words {
                        mov(&mut w, (256 - words + j) as u32, 0);
                    }
                    w.extend(emit(op, (256 - words) as u32));
                    mov(&mut w, (256 - words + i) as u32, 0);
                    w.extend([foundation::VM, END]);
                    add(
                        format!("high pending typed={typed_mode} op={op} word={i}"),
                        w,
                    );
                }
            }
            if words > 1 {
                let mut w = prefix.clone();
                w.extend(emit(op, (257 - words) as u32));
                w.extend([if store { VS } else { foundation::VM }, END]);
                add(format!("register overrun typed={typed_mode} op={op}"), w);
            }
        }
    }
    for op in SMEM_OPS {
        let mut w = smem(op, 4, 0);
        w.extend(smem(0, 32, 0));
        w.extend([LGKM, END]);
        add(format!("SMEM second before completion op={op}"), w);
    }
    out
}
