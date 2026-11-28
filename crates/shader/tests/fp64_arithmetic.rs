// SPDX-License-Identifier: GPL-3.0-or-later
fn program(bits: u64, n: i32, dst: u32, high: bool) -> Vec<u8> {
    let words = [
        0x7e0202ff,
        bits as u32, // v1: low word
        0x7e0402ff,
        (bits >> 32) as u32, // v2: high word
        0x7e0602ff,
        n as u32, // v3: exponent
        0xd5680000 | dst,
        257 | 259 << 9 | 128 << 18,
        0xe0702000,
        0x80010000 | (dst + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ];
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
fn captures_pair_and_exponent_before_writes() {
    for dst in 1..=4 {
        let shader = xenora_shader::compile(
            xenora_shader::Architecture::Gfx1030,
            &program(0x001fffffffffffff, -1, dst, true),
        )
        .unwrap();
        assert!(shader.msl.contains("xenora_wide_math(360u"));
        assert!(shader.msl.contains("xenora_wide_ldexp"));
        assert!(shader.disassembly.contains("v_ldexp_f64"));
    }
}

#[test]
fn rejects_uninitialized_high_exponent_and_index_destination() {
    for source in [259u32 | 259 << 9 | 128 << 18, 257 | 260 << 9 | 128 << 18] {
        let mut code = program(1, 0, 4, false);
        code[28..32].copy_from_slice(&source.to_le_bytes());
        assert!(xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).is_err());
    }
    assert!(
        xenora_shader::compile(
            xenora_shader::Architecture::Gfx1030,
            &program(1, 0, 0, false)
        )
        .is_err()
    );
}

#[test]
fn partial_exec_requires_both_old_destination_words() {
    for dst in [1, 2, 3, 4] {
        let mut code = program(0x001fffffffffffff, -1, dst, false);
        code.splice(24..24, 0xbefe0381u32.to_le_bytes()); // EXEC = lane zero
        // Restore full EXEC before the store.
        code.splice(36..36, 0xbefe03c1u32.to_le_bytes());
        assert_eq!(
            xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).is_ok(),
            dst <= 2
        );
    }
}

fn arithmetic_program(op: u32, args: [u64; 3], dst: u32, high: bool) -> Vec<u8> {
    let mut words = Vec::new();
    for (i, bits) in args.into_iter().enumerate() {
        for part in 0..2 {
            let reg = 1 + i as u32 * 2 + part;
            words.extend([0x7e0002ff | reg << 17, (bits >> (part * 32)) as u32]);
        }
    }
    words.extend([
        0xd4000000 | op << 16 | dst,
        257 | 259 << 9 | (if matches!(op, 332 | 352) { 261 } else { 128 }) << 18,
        0xe0702000,
        0x80010000 | (dst + u32::from(high)) << 8,
        0xbbfd0000,
        0xbf810000,
    ]);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
fn arithmetic_lowering_captures_all_source_pairs() {
    for op in [332, 352, 356, 357, 358, 359] {
        for dst in 1..=7 {
            let code = arithmetic_program(op, [0x3ff0000000000000; 3], dst, true);
            let shader =
                xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).unwrap();
            assert!(
                shader
                    .msl
                    .contains(&format!("xenora_fp64_arithmetic({op}u"))
            );
            assert!(shader.msl.contains("ulong p[66]"));
        }
        let mut code = arithmetic_program(op, [1; 3], 7, false);
        code.splice(48..48, 0xbefe0381u32.to_le_bytes());
        code.splice(60..60, 0xbefe03c1u32.to_le_bytes());
        assert!(xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).is_err());
        for position in 0..if matches!(op, 332 | 352) { 3 } else { 2 } {
            let mut code = arithmetic_program(op, [1; 3], 7, false);
            let mut tail = u32::from_le_bytes(code[52..56].try_into().unwrap());
            tail = (tail & !(511 << (position * 9))) | (262 << (position * 9)); // v6:v7, high missing
            code[52..56].copy_from_slice(&tail.to_le_bytes());
            assert!(xenora_shader::compile(xenora_shader::Architecture::Gfx1030, &code).is_err());
        }
    }
}

#[test]
fn graphics_pairs_require_integer_exports() {
    use xenora_shader::{
        Architecture::Gfx1030, GraphicsExportType, GraphicsPipelineTypes,
        compile_graphics_pipeline_typed,
    };
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    for op in [332u32, 352, 356, 357, 358, 359] {
        let mut words = Vec::new();
        for r in 8..14u32 {
            words.extend([
                0x7e0002ff | r << 17,
                if r % 2 == 0 { 1 } else { 0x3ff00000 },
            ]);
        }
        words.extend([
            0xd4000000 | op << 16 | 9,
            264 | 266 << 9 | (if matches!(op, 332 | 352) { 268 } else { 128 }) << 18,
            0xf800180f,
            0x0a090a09,
            0xbf810000,
        ]);
        let ps: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut types = GraphicsPipelineTypes::default();
        types.colors[0] = GraphicsExportType::Uint;
        let shader = compile_graphics_pipeline_typed(Gfx1030, vs, &ps, types).unwrap();
        assert!(
            shader
                .shader
                .msl
                .contains(&format!("xenora_fp64_arithmetic({op}u"))
        );
        assert!(
            compile_graphics_pipeline_typed(Gfx1030, vs, &ps, GraphicsPipelineTypes::default())
                .is_err()
        );
    }
}
