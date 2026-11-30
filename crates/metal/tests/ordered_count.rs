// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::{NativeCompute, OrderedCountRunError};
use xenora_shader::{
    Architecture::Gfx1030, OrderedCountConfig, OrderedCountReport, OrderedCountStatus,
    compile_ordered_count,
};
const LGKM: u32 = 0xbd7d0000;
const EXP: u32 = 0xbcfd0000;
const END: u32 = 0xbf810000;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn streams(delays: [usize; 3], dst: u32, reverse: bool) -> [Vec<u8>; 3] {
    delays.map(|delay| {
        let mut w = vec![0x7e140281; delay];
        w.extend([0xd8fe0300, (dst << 24) | 2]);
        w.extend(if reverse { [EXP, LGKM] } else { [LGKM, EXP] });
        w.push(END);
        bytes(&w)
    })
}
fn gpu() -> NativeCompute {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    NativeCompute::new().unwrap()
}
fn run(gpu: &NativeCompute, b: &[Vec<u8>; 3], c: u32, budget: u32) -> OrderedCountReport {
    let code = [b[0].as_slice(), b[1].as_slice(), b[2].as_slice()];
    let program = compile_ordered_count(
        Gfx1030,
        code,
        OrderedCountConfig {
            step_budget: budget,
        },
    )
    .unwrap();
    let report = match gpu.run_ordered_count(&program, c) {
        Ok(r) => r,
        Err(OrderedCountRunError::Runtime(r)) => *r,
        Err(e) => panic!("{e}"),
    };
    let expected = xenora_ref::ordered_count::execute(code, c, budget).unwrap();
    assert_eq!(report.words(), expected, "counter{c} budget{budget}");
    report
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn launch_order_known_answers_and_all_report_matrix() {
    let gpu = gpu();
    let mut count = 0;
    let delayed = streams([8, 0, 0], 8, false);
    let r = run(&gpu, &delayed, 7, 4096);
    count += 1;
    assert_eq!(r.results, [7, 8, 9]);
    assert_eq!(r.counter, 10);
    assert_eq!(r.arrival_order, 30);
    assert_eq!(r.queued_before_eligible, 2);
    assert_eq!(r.queued_mask, 0);
    assert_eq!(r.steps, 20);
    assert_eq!(r.pcs, [12, 4, 4]);
    for (i, delays) in [
        [0, 0, 0],
        [8, 0, 0],
        [0, 8, 0],
        [8, 4, 0],
        [0, 0, 8],
        [4, 8, 0],
    ]
    .into_iter()
    .enumerate()
    {
        for reverse in [false, true] {
            for c in [0, 7, u32::MAX - 3] {
                let b = streams(delays, [2, 8, 255][i % 3], reverse);
                let r = run(&gpu, &b, c, 4096);
                count += 1;
                assert_eq!(r.status, OrderedCountStatus::Complete);
                assert_eq!(r.results, [c, c + 1, c + 2]);
                assert_eq!(r.counter, c + 3);
            }
        }
    }
    for budget in 1..=20 {
        let r = run(&gpu, &delayed, 7, budget);
        count += 1;
        assert_eq!(
            r.status,
            if budget < 20 {
                OrderedCountStatus::BudgetExceeded
            } else {
                OrderedCountStatus::Complete
            }
        );
        assert_eq!(r.steps, budget);
    }
    // Independent MOVs while queued, source overwrite after EXP, destination use after LGKM.
    let mut b = streams([8, 0, 0], 8, false);
    b[1] = bytes(&[
        0xd8fe0300, 0x08000002, 0x7e1402ff, 77, EXP, 0x7e040280, LGKM, 0x7e160308, END,
    ]);
    let r = run(&gpu, &b, 7, 4096);
    count += 1;
    assert_eq!(r.results, [7, 8, 9]);
    assert_eq!(count, 58);
    eprintln!("58 actual ordered-count dispatches; every 32-word report independently compared");
}
#[test]
#[ignore = "requires native context; no dispatch"]
fn rejects_overflow_before_gpu_work() {
    let gpu = gpu();
    let b = streams([0; 3], 8, false);
    let p = compile_ordered_count(
        Gfx1030,
        [&b[0], &b[1], &b[2]],
        OrderedCountConfig { step_budget: 100 },
    )
    .unwrap();
    for c in [u32::MAX - 2, u32::MAX - 1, u32::MAX] {
        assert!(matches!(
            gpu.run_ordered_count(&p, c),
            Err(OrderedCountRunError::Input(_))
        ));
    }
}

#[test]
#[ignore = "requires coordinated native Metal run"]
fn separate_lgkm_exp_hazards_at_every_retirement_boundary() {
    let gpu = gpu();
    let mut dispatches = 0;
    for alias in [false, true] {
        let mut b = streams([8, 0, 0], 8, false);
        b[1] = if alias {
            // LGKM permits reading the return while EXP still locks its aliased source.
            bytes(&[
                0xd8fe0300, 0x02000002, LGKM, 0x7e140302, EXP, 0x7e040280, END,
            ])
        } else {
            // An independent MOV executes while queued. EXP permits source overwrite;
            // LGKM is still required before consuming the destination.
            bytes(&[
                0xd8fe0300, 0x08000002, 0x7e1402ff, 77, EXP, 0x7e040280, LGKM, 0x7e160308, END,
            ])
        };
        let total = if alias { 22 } else { 23 };
        let mut separated = false;
        for budget in 1..=total {
            let r = run(&gpu, &b, 7, budget);
            dispatches += 1;
            separated |= r.lgkm_pending != r.exp_pending;
            assert_eq!(r.steps, r.pcs.iter().sum::<u32>());
            assert_eq!(
                r.status,
                if budget == total {
                    OrderedCountStatus::Complete
                } else {
                    OrderedCountStatus::BudgetExceeded
                }
            );
        }
        assert!(separated, "must observe distinct LGKM/EXP obligations");
    }
    assert_eq!(dispatches, 45);
    eprintln!(
        "45 native LGKM/EXP hazard boundary dispatches; all report words independently compared"
    );
}
