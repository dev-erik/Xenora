// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{
    Architecture::Gfx1030, CompileError, GlobalAddtidConfig, WaveSize, compile,
    compile_global_addtid, compile_graphics,
};
const VM: u32 = 0xbf8c3f70;
const VS: u32 = 0xbbfd0000;
const END: u32 = 0xbf810000;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn run(w: &[u32], wave: WaveSize) -> Result<xenora_shader::CompiledGlobalAddtid, CompileError> {
    compile_global_addtid(&bytes(w), GlobalAddtidConfig { wave })
}
#[test]
fn all_admitted_planes_and_frame_bounds() {
    for (wave, n) in [(WaveSize::Wave32, 32), (WaveSize::Wave64, 64)] {
        for plane in 0..1024 / n {
            let offset = (plane * n * 4 - 2048i32) as u32 & 4095;
            let words = [
                0xdc588000 | offset,
                0xff000000,
                VM,
                0xdc5c8000 | offset,
                0x0000ff00,
                VS,
                END,
            ];
            let c = run(&words, wave).unwrap();
            assert_eq!(c.wave_size(), wave);
            assert_eq!(c.frame_words(), 1152);
            for f in [1, 2, 3, 32] {
                c.validate_input(&vec![0; f * 1152]).unwrap();
            }
            for len in [0, 1151, 1153, 33 * 1152] {
                assert!(c.validate_input(&vec![0; len]).is_err());
            }
        }
    }
}
#[test]
fn pending_and_contract_rejections_are_verify_errors() {
    let cases = vec![
        vec![0xdc588000, 0x03000000, END],
        vec![0xdc588000, 0x03000000, VS, END],
        vec![0xdc588000, 0x03000000, 0xbf8cc07f, END],
        vec![0xdc588000, 0x03000000, 0xbcfd0000, END],
        vec![0xdc588000, 0x03000000, 0x7e080303, VM, END],
        vec![0xdc588000, 0x03000000, 0x7e060280, VM, END],
        vec![0xdc5c8000, 0x300, VM, END],
        vec![0xdc5c8000, 0x300, 0xdc588000, 0x03000000, VS, VM, END],
        vec![0xdc588000, 0x08000000, 0xdc5c8000, 0x300, VM, VS, END],
        vec![0xdc5c8000, 0x800, VS, END],
        vec![0xdc588000, 0x02000000, VM, END],
        vec![0xdc588004, 0x03000000, VM, END],
        vec![0xdc588000, 0x03020000, VM, END],
        vec![0xdc588000, 0x037f0000, VM, END],
        vec![0xdc588000, 0x03000000, VM, END, END],
        vec![0xdc588000, 0x03000000, VM],
        vec![0xbf820000, 0xdc588000, 0x03000000, VM, END],
        vec![0x7e040280, 0xdc588000, 0x03000000, VM, END],
        vec![0xdc588000, 0x03000000, VM, 0xbf8a0000, END],
    ];
    for wave in [WaveSize::Wave32, WaveSize::Wave64] {
        for (i, c) in cases.iter().enumerate() {
            assert!(
                matches!(run(c, wave), Err(CompileError::Verify { .. })),
                "case{i} {wave:?}"
            );
        }
    }
}
#[test]
fn waits_capture_and_isolation() {
    for wave in [WaveSize::Wave32, WaveSize::Wave64] {
        for wait in [VM, 0xbc7d0000] {
            run(
                &[
                    0xdc588000, 0x08000000, 0xdc588000, 0xff000000, wait, 0x7e0603ff, END,
                ],
                wave,
            )
            .unwrap();
        }
        run(&[0xdc5c8000, 0x300, 0x7e0602ff, 0x12345678, VS, END], wave).unwrap();
        run(&[0xdc588000, 0x03000000, VS, 0xbf8cc07f, VM, END], wave).unwrap();
    }
    let code = bytes(&[0xdc588000, 0x03000000, VM, END]);
    assert!(compile(Gfx1030, &code).is_err());
    let vs = include_bytes!("../../../fixtures/rdna2/x9-varying-vs.bin");
    assert!(compile_graphics(Gfx1030, vs, &code).is_err());
    let mut hidden = bytes(&[END]);
    hidden.extend(code);
    assert!(compile(Gfx1030, &hidden).is_err());
    assert!(compile_graphics(Gfx1030, vs, &hidden).is_err());
}
