// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{GlobalAddtidConfig, WaveSize, compile_global_addtid};
const VM: u32 = 0xbf8c3f70;
const END: u32 = 0xbf810000;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
#[test]
fn independent_cpu_known_answers_and_fixture() {
    let fixture = include_bytes!("../../../fixtures/rdna2/global-addtid.bin");
    for (wave, n) in [(WaveSize::Wave32, 32), (WaveSize::Wave64, 64)] {
        compile_global_addtid(fixture, GlobalAddtidConfig { wave }).unwrap();
        let mut input = vec![0xdeadbeef; 1152 * 2];
        for f in 0..2 {
            for i in 0..1024 {
                input[f * 1152 + i] = 0x10000000 + (f as u32) * 0x10000 + i as u32;
            }
        }
        let mut expected = input.clone();
        for f in 0..2 {
            for lane in 0..n {
                expected[f * 1152 + 512 + lane] = input[f * 1152 + lane];
                expected[f * 1152 + 1024 + lane] = input[f * 1152 + lane];
            }
        }
        assert_eq!(
            xenora_ref::global_addtid::execute(fixture, &input, n).unwrap(),
            expected
        );
        let load = bytes(&[0xdc588000, 0x03000000, VM, END]);
        let actual = xenora_ref::global_addtid::execute(&load, &input, n).unwrap();
        assert_eq!(actual[1024], 0x10000200);
        assert_eq!(actual[1024 + 31], 0x1000021f);
        assert_eq!(actual[1152 + 1024], 0x10010200);
        if n == 64 {
            assert_eq!(actual[1056], 0x10000220);
            assert_eq!(actual[1087], 0x1000023f);
        }
    }
}
