// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, compile, compile_graphics};
#[path = "support/interpolation_e64.rs"]
mod cases;
const VS: &[u8] = include_bytes!("../../../fixtures/rdna2/x9-varying-vs.bin");
#[test]
fn every_encoding_pair_uses_real_perspective_varying() {
    let baseline = compile_graphics(Gfx1030, VS, &cases::pixel(false, false)).unwrap();
    for (a, b) in [(true, true), (true, false), (false, true)] {
        let bytes = cases::pixel(a, b);
        let shader = compile_graphics(Gfx1030, VS, &bytes).unwrap();
        assert_eq!(shader.msl, baseline.msl);
        let operations = |ir: &str| {
            ir.lines()
                .map(|line| {
                    line.split_once(": ")
                        .map_or(line, |(_, operation)| operation)
                        .to_owned()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(operations(&shader.ir), operations(&baseline.ir));
        assert!(shader.disassembly.contains("_e64"));
        assert!(shader.msl.contains("center_perspective"));
        assert!(compile(Gfx1030, &bytes).is_err());
        assert!(compile_graphics(Gfx1030, &bytes, &cases::pixel(false, false)).is_err());
    }
}
#[test]
fn rejects_observable_intermediates_wrong_operands_and_branch_entry() {
    for (a, b) in [(true, true), (true, false), (false, true)] {
        for (dst, coord, attr, component) in
            [(3, 1, 0, 0), (2, 0, 0, 0), (2, 1, 1, 0), (2, 1, 0, 1)]
        {
            let mut code = cases::instruction(false, a, 2, 0, 0, 0);
            code.extend(cases::instruction(true, b, dst, coord, attr, component));
            code.extend(cases::pixel(false, false));
            assert!(compile_graphics(Gfx1030, VS, &code).is_err());
        }
        for (dst, coord, attr) in [(2, 1, 0), (2, 0, 1), (0, 0, 0), (1, 0, 0)] {
            let mut code = cases::instruction(false, a, dst, coord, attr, 0);
            code.extend(cases::instruction(true, b, dst, 1, attr, 0));
            code.extend(cases::pixel(false, false));
            assert!(compile_graphics(Gfx1030, VS, &code).is_err());
        }
        let first = cases::instruction(false, a, 2, 0, 0, 0);
        let mut observable = first.clone();
        observable.extend(0x7e0c0302u32.to_le_bytes()); // move v6,v2 between phases
        observable.extend(cases::instruction(true, b, 2, 1, 0, 0));
        observable.extend(cases::pixel(false, false));
        assert!(compile_graphics(Gfx1030, VS, &observable).is_err());
        let mut branch = (0xbf820000u32 | (first.len() as u32 / 4))
            .to_le_bytes()
            .to_vec();
        branch.extend(cases::pixel(a, b));
        let error = compile_graphics(Gfx1030, VS, &branch).unwrap_err();
        assert!(error.to_string().contains("second interpolation phase"));
        if a {
            let mut middle = 0xbf820001u32.to_le_bytes().to_vec();
            middle.extend(cases::pixel(a, b));
            let error = compile_graphics(Gfx1030, VS, &middle).unwrap_err();
            assert!(
                matches!(error, xenora_shader::CompileError::GraphicsStage {error,..} if matches!(*error, xenora_shader::CompileError::Decode(xenora_decoder::DecodeError {kind:xenora_decoder::DecodeErrorKind::InvalidBranchTarget {target:8},..})))
            );
        }
        let mut orphan = cases::instruction(true, b, 2, 1, 0, 0);
        orphan.extend(cases::pixel(a, b));
        assert!(compile_graphics(Gfx1030, VS, &orphan).is_err());
    }
}
