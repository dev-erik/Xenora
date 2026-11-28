// SPDX-License-Identifier: GPL-3.0-or-later
//! Admission only: original synthetic encodings, no GPU execution.
use xenora_shader::{
    Architecture::Gfx1030, GraphicsExportType, GraphicsPipelineTypes, compile,
    compile_graphics_pipeline_typed,
};

const OPS: [u32; 2] = [336, 350];
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn setup() -> Vec<u32> {
    vec![
        0x7e0202ff, 0x3fc00000, 0x7e0402ff, 0x40000000, 0x7e0602ff, 0x3f800000, 0x7e0802ff,
        0xa193e75b,
    ]
}
fn instruction(w: &mut Vec<u32>, op: u32, dst: u32, src: [u32; 3]) {
    w.extend([
        0xd4000000 | op << 16 | dst,
        src[0] | src[1] << 9 | src[2] << 18,
    ]);
}
fn finish(mut w: Vec<u32>, dst: u32) -> Vec<u8> {
    w.extend([0xe0702000, 0x80010000 | dst << 8, 0xbbfd0000, 0xbf810000]);
    bytes(&w)
}

#[test]
fn compute_admits_each_source_alias_and_three_identical_sources() {
    for op in OPS {
        for dst in 1..=5 {
            for src in [[257, 258, 259], [257; 3], [258; 3], [259; 3]] {
                let mut w = setup();
                instruction(&mut w, op, dst, src);
                let shader = compile(Gfx1030, &finish(w, dst)).unwrap();
                assert!(shader.msl.contains(&format!("xenora_fused_math({op}u")));
                assert!(shader.disassembly.contains(if op == 336 {
                    "v_mullit_f32"
                } else {
                    "v_cvt_pk_u8_f32"
                }));
            }
        }
    }
}

#[test]
fn graphics_uses_generic_fused_helper_for_both_operations() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    for op in OPS {
        for dst in 2..=5 {
            // Graphics reserves v0/v1; initialize v2-v4 with raw literals.
            let mut w = vec![
                0x7e0402ff, 0x3fc00000, 0x7e0602ff, 0x40000000, 0x7e0802ff, 0x3f800000,
            ];
            instruction(&mut w, op, dst, [258, 259, 260]);
            w.extend([0xf800180f, dst * 0x01010101, 0xbf810000]);
            let mut types = GraphicsPipelineTypes::default();
            types.colors[0] = GraphicsExportType::Uint;
            let shader = compile_graphics_pipeline_typed(Gfx1030, vs, &bytes(&w), types).unwrap();
            assert!(
                shader
                    .shader
                    .msl
                    .contains(&format!("xenora_fused_math({op}u"))
            );
        }
    }
}

#[test]
fn partial_and_empty_exec_preserve_initialized_destinations() {
    for op in OPS {
        for mask in [0, 1, 0x80000000, 0x55555555] {
            for dst in 1..=4 {
                let mut w = setup();
                w.extend([0xbefe03ff, mask]);
                instruction(&mut w, op, dst, [257, 258, 259]);
                w.push(0xbefe03c1);
                compile(Gfx1030, &finish(w, dst)).unwrap();
            }
        }
        let mut w = setup();
        w.push(0xbefe0381);
        instruction(&mut w, op, 5, [257, 258, 259]);
        w.push(0xbefe03c1);
        assert!(compile(Gfx1030, &finish(w, 5)).is_err());
    }
}

#[test]
fn every_source_requires_initialization() {
    for op in OPS {
        for missing in 0..3 {
            let mut w = setup();
            w.drain(missing * 2..missing * 2 + 2);
            instruction(&mut w, op, 4, [257, 258, 259]);
            assert!(
                compile(Gfx1030, &finish(w, 4)).is_err(),
                "op={op} source={missing}"
            );
        }
    }
}

#[test]
fn pending_load_sources_and_destination_require_wait() {
    for op in OPS {
        for reg in 1..=4 {
            for wait in [0xbf8c3f70, 0xbc7d0000] {
                let mut w = setup();
                w.extend([0xe0302000, 0x80000000 | reg << 8]);
                let mut waited = w.clone();
                instruction(&mut w, op, 4, [257, 258, 259]);
                assert!(
                    compile(Gfx1030, &finish(w, 4)).is_err(),
                    "op={op} pending v{reg}"
                );
                waited.push(wait);
                instruction(&mut waited, op, 4, [257, 258, 259]);
                compile(Gfx1030, &finish(waited, 4)).unwrap();
            }
        }
    }
}

#[test]
fn modifiers_and_all_non_vgpr_source_positions_reject() {
    for op in OPS {
        for (lo, hi) in [
            (1 << 8, 0),
            (1 << 9, 0),
            (1 << 10, 0),
            (1 << 15, 0),
            (0, 1 << 27),
            (0, 2 << 27),
            (0, 3 << 27),
            (0, 1 << 29),
            (0, 1 << 30),
            (0, 1 << 31),
        ] {
            let mut w = setup();
            w.extend([0xd4000004 | op << 16 | lo, 257 | 258 << 9 | 259 << 18 | hi]);
            assert!(
                compile(Gfx1030, &finish(w, 4)).is_err(),
                "op={op} modifier={lo:x}/{hi:x}"
            );
        }
        for position in 0..3 {
            for source in [8, 106, 128, 193, 240, 255] {
                let mut src = [257, 258, 259];
                src[position] = source;
                let mut w = setup();
                w.push(0xbe880381); // s8 initialized: reject class, not missing data.
                instruction(&mut w, op, 4, src);
                if source == 255 {
                    w.push(0x3f800000);
                }
                assert!(
                    compile(Gfx1030, &finish(w, 4)).is_err(),
                    "op={op} src{position}={source}"
                );
            }
        }
    }
}

#[test]
fn index_memory_contract_and_numerical_mode_changes_reject() {
    for op in OPS {
        let mut w = setup();
        instruction(&mut w, op, 0, [257, 258, 259]);
        assert!(compile(Gfx1030, &finish(w, 1)).is_err());
        for mask in [0, 1] {
            let mut w = setup();
            instruction(&mut w, op, 4, [257, 258, 259]);
            w.extend([0xbefe03ff, mask]);
            assert!(compile(Gfx1030, &finish(w, 4)).is_err());
        }
        for store in [0x80010401, 0x80000400, 0x80190400] {
            let mut w = setup();
            instruction(&mut w, op, 4, [257, 258, 259]);
            w.extend([0xe0702000, store, 0xbbfd0000, 0xbf810000]);
            assert!(compile(Gfx1030, &bytes(&w)).is_err());
        }
        // LLVM corpus encodings: full MODE immediate and MODE[4:11] from s0.
        for mode in [
            vec![0xba80f801, 0],
            vec![0xba80f801, 0xffffffff],
            vec![0xbe800380, 0xb9803901],
        ] {
            for before in [false, true] {
                let mut w = setup();
                if before {
                    w.extend(&mode);
                }
                instruction(&mut w, op, 4, [257, 258, 259]);
                if !before {
                    w.extend(&mode);
                }
                assert!(compile(Gfx1030, &finish(w, 4)).is_err());
            }
        }
    }
}
