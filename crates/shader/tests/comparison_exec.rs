// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded runtime EXEC admission and CPU checks of generated scalar expressions.
use xenora_shader::{
    Architecture::Gfx1030, CompiledShader, WaveConfig, WaveLaunch, WaveSize, compile,
    compile_graphics, compile_with_wave_config,
};

fn cmp(wide: bool, op: u32, a: u32, b: u32) -> Vec<u32> {
    if wide {
        vec![
            0xd4000000
                | (if matches!(op, 16..=31 | 144..=152) {
                    126
                } else {
                    106
                })
                | op << 16,
            (256 + a) | (256 + b) << 9 | 128 << 18,
        ]
    } else {
        vec![0x7c000000 | op << 17 | b << 9 | (256 + a)]
    }
}
fn mov(dst: u32, src: u32) -> u32 {
    0x7e000200 | dst << 17 | src
}
fn scalar(dst: u32, bits: u32) -> [u32; 2] {
    [0xbe8003ff | dst << 16, bits]
}
fn restore(wave64: bool) -> Vec<u32> {
    let mut words = vec![0xbefe03c1];
    if wave64 {
        words.push(0xbeff03c1);
    }
    words
}
fn program(body: &[u32]) -> Vec<u8> {
    let mut words = vec![
        0xe0302000,
        0x80000100,
        0xbf8c3f70,
        mov(2, 128),
        mov(3, 255),
        0xdeadbeef,
    ];
    words.extend(body);
    words.extend([0xe0702000, 0x80010300, 0xbbfd0000, 0xbf810000]);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn shader(body: &[u32], wave64: bool) -> CompiledShader {
    compile_with_wave_config(
        Gfx1030,
        &program(body),
        WaveConfig {
            size: if wave64 {
                WaveSize::Wave64
            } else {
                WaveSize::Wave32
            },
            launch: if wave64 {
                WaveLaunch::FullWavesRequired
            } else {
                WaveLaunch::PartialAllowed
            },
        },
    )
    .unwrap()
}
fn reject(body: &[u32], reason: &str) {
    let error = compile(Gfx1030, &program(body)).unwrap_err().to_string();
    assert!(error.contains(reason), "{error}");
}

#[test]
fn fifty_cmpx_forms_compile_with_masked_writes_in_both_wave_modes() {
    for wide in [false, true] {
        for op in (16..=31).chain(144..=152) {
            for wave64 in [false, true] {
                let mut body = cmp(wide, op, 1, 2);
                body.push(mov(3, 126));
                body.extend(restore(wave64));
                let s = shader(&body, wave64);
                assert!(s.disassembly.contains("v_cmpx_"));
                assert!(s.ir.contains("merge.exec"));
                assert!(s.msl.contains("lane_index >= grid"));
                assert_eq!(s.validate_launch(31).is_ok(), !wave64);
                assert!(s.validate_launch(64).is_ok());
                if wave64 {
                    assert!(s.msl.contains("lane = 32u"));
                }
            }
        }
    }
}

#[test]
fn unsupported_runtime_consumers_fail_closed() {
    for consumer in [
        vec![0xe0302000, 0x80000400], // memory
        vec![0xd8d4001f, 0x04000001], // DS swizzle
        vec![0xbe880a08],             // WQM64
        vec![0xbf880000],
        vec![0xbf890000], // EXEC branches
        vec![0xbf860000],
        vec![0xbf870000], // VCC branches
        vec![0xbf820000], // unconditional branch
        vec![0x7e060b01], // v_cvt_f32_i32 (outside bounded arithmetic)
    ] {
        let mut body = cmp(false, 146, 1, 2);
        body.extend(consumer);
        body.extend(restore(false));
        let error = compile_with_wave_config(
            Gfx1030,
            &program(&body),
            WaveConfig {
                size: WaveSize::Wave32,
                launch: WaveLaunch::FullWavesRequired,
            },
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("runtime EXEC"), "{error}");
    }
    let mut body = cmp(false, 146, 1, 2);
    body.push(mov(4, 129));
    body.extend(restore(false));
    reject(&body, "initialized vector destination");
    let mut body = cmp(false, 146, 1, 2);
    body.push(0xbefe037e); // s_mov exec_lo, exec_lo cannot restore runtime state
    reject(&body, "runtime scalar ALU unsupported");
}

#[test]
fn wave32_high_is_unknown_after_cmpx_even_for_empty_exec() {
    for empty in [false, true] {
        let mut body = scalar(127, 0x12345678).to_vec();
        if empty {
            body.extend(scalar(126, 0));
        }
        body.extend(cmp(false, 146, 1, 2));
        body.extend(restore(false));
        body.push(mov(3, 127));
        reject(&body, "scalar source has no known value");
        body.pop();
        body.extend(scalar(127, 0xabcdef01));
        body.push(mov(3, 127));
        assert!(shader(&body, false).msl.contains("0xabcdef01u"));
    }
}

#[test]
fn wave64_requires_restoring_both_halves() {
    for half in [126, 127] {
        let mut body = cmp(true, 146, 1, 2);
        body.extend(scalar(half, u32::MAX));
        let config = WaveConfig {
            size: WaveSize::Wave64,
            launch: WaveLaunch::FullWavesRequired,
        };
        let error = compile_with_wave_config(Gfx1030, &program(&body), config)
            .unwrap_err()
            .to_string();
        assert!(error.contains("runtime EXEC"), "{error}");
        body.extend(scalar(253 - half, u32::MAX));
        shader(&body, true);
    }
}

#[test]
fn cmpx_in_runtime_branch_region_is_rejected() {
    let mut body = cmp(false, 130, 1, 2);
    body.push(0xbf860001); // skip the following one-word CMPX
    body.extend(cmp(false, 146, 1, 2));
    body.extend(restore(false));
    reject(&body, "code skipped by a runtime");
}

#[test]
fn known_sgpr_restoration_and_incoming_exec_snapshot_compile() {
    let mut body = scalar(8, u32::MAX).to_vec();
    body.extend(cmp(false, 146, 1, 2));
    body.push(mov(3, 126));
    // A normal comparison explicitly reads the old runtime EXEC snapshot.
    body.push(0x7c000000 | 130 << 17 | 3 << 9 | 126);
    body.push(0xbefe0308);
    body.push(mov(3, 106));
    let s = shader(&body, false);
    assert!(s.ir.contains("merge.exec"));
    assert!(s.ir.contains("and.b32"));
}

// This runs the actual generated integer/selection/loop expressions on the CPU,
// replacing only Metal's kernel ABI. It is not Metal or GPU validation.
#[test]
#[ignore = "requires a native C++20 compiler; CPU-only generated-expression validation"]
fn generated_expressions_preserve_inactive_lanes_chain_masks_and_restore() {
    use std::{fmt::Write, fs, process::Command};
    let mut cpp = String::from(
        "#include <bit>\n#include <cstdint>\n#include <cstdio>\nusing uint=uint32_t;\ntemplate<class T, class U> T as_type(U v) { return std::bit_cast<T>(v); }\n",
    );
    let mut calls = String::new();
    let mut case = 0;
    for wave64 in [false, true] {
        for mode in 0..10 {
            for count in if wave64 {
                vec![64, 128]
            } else {
                vec![1, 17, 31, 32, 33, 65]
            } {
                let mut body = scalar(106, 0x13579bdf).to_vec();
                body.extend(scalar(107, 0x2468ace0));
                body.extend(cmp(false, 146, 1, 2)); // signed integer equality to zero
                if mode == 0 {
                    body.push(mov(3, 126));
                }
                if mode == 1 {
                    body.push(mov(3, 129)); // overwrite active lanes only
                    body.extend(cmp(false, 130, 3, 2)); // normal compare sees merged VGPRs, not raw one
                }
                if mode == 2 {
                    body.push(mov(3, 129));
                    body.extend(cmp(false, 146, 3, 2)); // no lane passes; preserve previously written ones
                    body.push(mov(3, 130));
                }
                if mode == 3 {
                    body.push(mov(3, 127));
                }
                if mode == 4 {
                    body.extend(cmp(false, 151, 1, 2)); // CMPX true must retain incoming EXEC
                    body.push(mov(3, 126));
                }
                if mode == 5 {
                    if !wave64 {
                        continue;
                    }
                    body.extend(scalar(126, 0));
                    body.push(mov(3, 129));
                }
                if mode == 6 {
                    body.push(mov(1, 129)); // overwrite CMPX source under captured EXEC
                    body.extend(cmp(false, 130, 1, 2));
                }
                // Mode 7 inspects the VCC sentinel after CMPX.
                if mode == 9 {
                    body.extend(cmp(false, 135, 1, 2)); // normal TRUE still obeys runtime EXEC
                }
                if mode == 8 {
                    body.push(0x3a000000 | 3 << 17 | 3 << 9 | 135); // xor v3, 7, v3
                }
                if mode == 3 && !wave64 {
                    continue;
                }
                body.extend(restore(wave64));
                if matches!(mode, 1 | 6 | 7 | 9) {
                    body.push(mov(3, 106));
                }
                let s = shader(&body, wave64);
                let name = format!("test_{case}");
                let kernel = s.msl.split_once("kernel void ").unwrap().1;
                let (_, tail) = kernel.split_once('(').unwrap();
                let mut function = format!("void {name}({tail}").replace("device ", "");
                for attr in [
                    " [[buffer(0)]]",
                    " [[buffer(1)]]",
                    " [[thread_position_in_grid]]",
                    " [[threads_per_grid]]",
                ] {
                    function = function.replace(attr, "");
                }
                cpp.push_str(&function);
                let input: Vec<u32> = (0..count).map(|i| u32::from(i % 3 != 0)).collect();
                let expected: Vec<u32> = (0..count)
                    .map(|i| {
                        if mode == 7 {
                            return 0x13579bdf;
                        }
                        if mode == 6 {
                            return 0;
                        }
                        if mode == 5 {
                            return if i % 64 >= 32 && i % 3 == 0 {
                                1
                            } else {
                                0xdeadbeef
                            };
                        }
                        if mode == 8 {
                            return if i % 3 == 0 {
                                0xdeadbeef ^ 7
                            } else {
                                0xdeadbeef
                            };
                        }
                        if mode == 1 {
                            return 0;
                        }
                        if i % 3 != 0 && mode != 9 {
                            return 0xdeadbeef;
                        }
                        if mode == 2 {
                            return 1;
                        }
                        let start = i / (if wave64 { 64 } else { 32 })
                            * (if wave64 { 64 } else { 32 })
                            + if mode == 3 { 32 } else { 0 };
                        (0..32)
                            .filter(|bit| start + bit < count && (start + bit) % 3 == 0)
                            .fold(0u32, |mask, bit| mask | 1 << bit)
                    })
                    .collect();
                let list = |v: &[u32]| {
                    v.iter()
                        .map(|n| format!("{n}u"))
                        .collect::<Vec<_>>()
                        .join(",")
                };
                writeln!(calls,"{{ uint input[] = {{{}}}, expected[] = {{{}}}, output[{count}] = {{}}; for (uint i=0;i<{count};++i) {name}(input,output,i,{count}); for (uint i=0;i<{count};++i) if(output[i]!=expected[i]) {{ std::fprintf(stderr,\"case {case} lane %u: %x != %x\\n\",i,output[i],expected[i]); return 1; }} }}",list(&input),list(&expected)).unwrap();
                case += 1;
            }
        }
    }
    writeln!(cpp, "int main() {{ {calls} return 0; }}").unwrap();
    let dir = std::env::temp_dir().join(format!("xenora-exec-cpu-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("check.cpp");
    let binary = dir.join("check");
    fs::write(&source, cpp).unwrap();
    let built = Command::new("c++")
        .args(["-std=c++20", "-O0"])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&binary).output().unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    fs::remove_file(source).unwrap();
    fs::remove_file(binary).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn graphics_rejects_every_cmpx_even_when_branch_skipped() {
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    for wide in [false, true] {
        for op in (16..=31).chain(144..=152) {
            for skip in [false, true] {
                let comparison = cmp(wide, op, 1, 2);
                let mut words = if skip {
                    vec![0xbf820000 | comparison.len() as u32]
                } else {
                    vec![]
                };
                words.extend(comparison);
                for vertex in [false, true] {
                    let mut code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
                    code.extend_from_slice(if vertex { vs } else { ps });
                    assert!(
                        if vertex {
                            compile_graphics(Gfx1030, &code, ps)
                        } else {
                            compile_graphics(Gfx1030, vs, &code)
                        }
                        .is_err()
                    );
                }
            }
        }
    }
}

#[test]
fn cmpx_requires_ready_sources_including_constant_predicates() {
    for wide in [false, true] {
        for op in (16..=31).chain(144..=152) {
            for (a, b) in [(4, 2), (1, 4)] {
                let mut body = cmp(wide, op, a, b);
                body.extend(restore(false));
                reject(&body, "source register is uninitialized");
            }
            let mut code = program(&[]);
            // Put CMPX immediately after the initial input load, before its wait.
            let encoded: Vec<u8> = cmp(wide, op, 1, 2)
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            code.splice(8..8, encoded);
            let error = compile(Gfx1030, &code).unwrap_err().to_string();
            assert!(error.contains("pending a load wait"), "{error}");
        }
    }
}
