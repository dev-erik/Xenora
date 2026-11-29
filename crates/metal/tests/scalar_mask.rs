// SPDX-License-Identifier: GPL-3.0-or-later
// Original tests derived from AMD RDNA2 ISA guide 70648, sections 3.1, 12.3
// and 13.1.3: https://docs.amd.com/v/u/en-US/rdna2-shader-instruction-set-architecture
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::NativeCompute;
use xenora_shader::{
    Architecture::Gfx1030, WaveConfig, WaveLaunch, WaveSize, compile_with_wave_config,
};
fn forms() -> Vec<u32> {
    [9, 10]
        .into_iter()
        .chain(36..=43)
        .chain([55, 56])
        .chain(60..=69)
        .collect()
}
fn wide(op: u32) -> bool {
    matches!(op, 10 | 36..=43 | 55 | 56)
}
fn encoding(op: u32, dst: u32, src: u32) -> u32 {
    0xbe800000 | dst << 16 | op << 8 | src
}
fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn mov(dst: u32, value: u32) -> [u32; 2] {
    [encoding(3, dst, 255), value]
}
// Per-bit truth tables indexed by (source_bit * 2 + exec_bit), derived
// independently from section 12.3. No ISA evaluate helper or reference decoder.
fn expected(op: u32, source: u64, exec: u64) -> (u64, u64, bool) {
    let bits = if wide(op) { 64 } else { 32 };
    if op <= 10 {
        let mut d = 0u64;
        for bit in 0..bits {
            if (0..4).any(|j| source & (1u64 << ((bit / 4) * 4 + j)) != 0) {
                d |= 1u64 << bit;
            }
        }
        return (d, exec, d != 0);
    }
    let truth = match op {
        36 | 60 => 0b1000,
        37 | 61 => 0b1110,
        38 | 62 => 0b0110,
        39 | 63 => 0b0100,
        40 | 64 => 0b1101,
        41 | 65 => 0b0111,
        42 | 66 => 0b0001,
        43 | 67 => 0b1001,
        55 | 68 => 0b0010,
        56 | 69 => 0b1011,
        _ => unreachable!(),
    };
    let mut result = 0u64;
    for bit in 0..bits {
        let input = ((source >> bit) & 1) * 2 + ((exec >> bit) & 1);
        if truth & (1 << input) != 0 {
            result |= 1u64 << bit;
        }
    }
    (exec, result, result != 0)
}
// Outputs 0/1 read both saved words (or the untouched adjacent B32 SGPR).
// Output 2 encodes SCC in bit 1 and the immediate masked write in bit 0.
fn program(op: u32, w64: bool, source: u64, exec: u64, alias: bool, output: u32) -> Vec<u8> {
    let dst = if alias { 16 } else { 20 };
    let mut w = vec![0x7e020280]; // initialized inactive v1 = 0
    w.extend(mov(16, source as u32));
    w.extend(mov(17, (source >> 32) as u32));
    if !alias {
        w.extend(mov(21, 0x13579bdf));
    }
    w.extend(mov(126, exec as u32));
    if w64 {
        w.extend(mov(127, (exec >> 32) as u32));
    }
    w.push(encoding(op, dst, 16));
    w.push(0x7e020281); // active lanes v1=1; preserves SCC
    w.extend(mov(24, 2));
    w.push(0xbf850001); // SCC1 skips setting s24=0
    w.push(encoding(3, 24, 128));
    w.push(0xbefe03c1);
    if w64 {
        w.push(0xbeff03c1);
    }
    if output < 2 {
        w.push(0x7e020200 | (dst + output));
    } else {
        w.push(0x4a020218);
    } // v_or_b32 v1, s24, v1
    w.extend([0xe0702000, 0x80010100, 0xbbfd0000, 0xbf810000]);
    bytes(&w)
}
#[test]
#[ignore = "requires native Metal"]
fn all_22_native_destination_exec_scc_and_alias_results() {
    assert_eq!(std::env::var("MTL_DEBUG_LAYER").as_deref(), Ok("1"));
    assert_eq!(std::env::var("MTL_SHADER_VALIDATION").as_deref(), Ok("1"));
    let gpu = NativeCompute::new().unwrap();
    assert_eq!(forms().len(), 22);
    // Zero/full/sparse EXEC, both SCC outcomes, high-only WQM and asymmetric
    // halves. Equal and disjoint operands discriminate all ten truth tables.
    let cases = [
        (0, 0),
        (u64::MAX, 0),
        (0, u64::MAX),
        (u64::MAX, u64::MAX),
        (0xaaaa5555_aaaa5555, 0xcccc3333_cccc3333),
        (0x80000001_00000000, 0x00000000_80000001),
        (0x80000000_00000018, 0x40000002_00000001),
    ];
    for op in forms() {
        for w64 in [false, true] {
            if op > 10 && wide(op) != w64 {
                continue;
            }
            let config = WaveConfig {
                size: if w64 {
                    WaveSize::Wave64
                } else {
                    WaveSize::Wave32
                },
                launch: WaveLaunch::FullWavesRequired,
            };
            for (source, exec) in cases {
                let exec = if w64 { exec } else { exec & 0xffffffff };
                let (dest, new_exec, scc) = expected(op, source, exec);
                for alias in [false, true] {
                    for output in 0..3 {
                        let code = program(op, w64, source, exec, alias, output);
                        let shader = compile_with_wave_config(Gfx1030, &code, config).unwrap();
                        let expected: Vec<u32> = (0..if w64 { 64 } else { 32 })
                            .map(|lane| match output {
                                0 => dest as u32,
                                1 if wide(op) => (dest >> 32) as u32,
                                1 if alias => (source >> 32) as u32,
                                1 => 0x13579bdf,
                                _ => u32::from(scc) * 2 + ((new_exec >> lane) & 1) as u32,
                            })
                            .collect();
                        assert_eq!(
                            gpu.run_compiled_words(&shader, &vec![0; expected.len()])
                                .unwrap(),
                            expected,
                            "op={op} w64={w64} source={source:016x} exec={exec:016x} alias={alias} output={output}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn native_programs_compile_without_gpu() {
    for op in forms() {
        for w64 in [false, true] {
            if op > 10 && wide(op) != w64 {
                continue;
            }
            let config = WaveConfig {
                size: if w64 {
                    WaveSize::Wave64
                } else {
                    WaveSize::Wave32
                },
                launch: WaveLaunch::FullWavesRequired,
            };
            for exec in [0, u64::MAX, 0x80000001_40000002] {
                for alias in [false, true] {
                    for output in 0..3 {
                        let code = program(op, w64, 0x80000001_00000018, exec, alias, output);
                        compile_with_wave_config(Gfx1030, &code, config).unwrap_or_else(|e| {
                            panic!("op={op} w64={w64} alias={alias} output={output}: {e}")
                        });
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "requires native Metal"]
fn saveexec32_preserves_explicit_exec_high_without_using_it_as_a_lane_mask() {
    let gpu = NativeCompute::new().unwrap();
    for op in 60..=69 {
        let mut words = Vec::from(mov(127, 0xa55a1234));
        words.extend(mov(16, 0));
        words.push(encoding(op, 20, 16));
        words.extend([
            0xbefe03c1, 0x7e02027f, 0xe0702000, 0x80010100, 0xbbfd0000, 0xbf810000,
        ]);
        let shader = compile_with_wave_config(
            Gfx1030,
            &bytes(&words),
            WaveConfig {
                size: WaveSize::Wave32,
                launch: WaveLaunch::PartialAllowed,
            },
        )
        .unwrap();
        assert_eq!(
            gpu.run_compiled_words(&shader, &[0; 13]).unwrap(),
            vec![0xa55a1234; 13],
            "{op}"
        );
    }
}
