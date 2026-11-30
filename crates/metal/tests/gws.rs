// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::{GwsRunError, NativeCompute};
use xenora_shader::{Architecture::Gfx1030, GwsConfig, GwsReport, GwsStatus, compile_gws};
const END: u32 = 0xbf810000;
const WAIT: u32 = 0xbf8cc07f;
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn mov(w: &mut Vec<u32>, dst: u32, value: u32) {
    w.extend([0x7e0002ff | (dst << 17), value]);
}
fn delay(w: &mut Vec<u32>, n: usize) {
    for _ in 0..n {
        mov(w, 255, 0);
    }
}
fn issue(w: &mut Vec<u32>, op: u32, rid: u32, src: u32) {
    w.extend([0xd8020000 | (op << 18) | rid, src, WAIT]);
}
fn input() -> [[u32; 32]; 3] {
    std::array::from_fn(|w| std::array::from_fn(|l| 0x3f800000 + (w * 32 + l) as u32))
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
fn run(gpu: &NativeCompute, w: [Vec<u32>; 3], input: &[[u32; 32]; 3], budget: u32) -> GwsReport {
    let b = w.map(|w| bytes(&w));
    let program = compile_gws(
        Gfx1030,
        [&b[0], &b[1], &b[2]],
        GwsConfig {
            step_budget: budget,
        },
    )
    .unwrap();
    let raw_reference = xenora_ref::gws::execute([&b[0], &b[1], &b[2]], input, budget).unwrap();
    let expected = program.read_report(&raw_reference).unwrap();
    let actual = match gpu.run_compiled_gws(&program, input) {
        Ok(r) => r,
        Err(GwsRunError::Runtime(r)) => *r,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(actual, expected, "complete native/reference GWS report");
    eprintln!(
        "GWS full-report comparison: {:?}, steps={}",
        actual.status, actual.steps
    );
    actual
}
fn semaphore(release: u32, count: u32, consumers: usize, extra_p: bool) -> [Vec<u32>; 3] {
    let mut a = vec![];
    mov(&mut a, 4, 0);
    issue(&mut a, 25, 0, 4);
    delay(&mut a, 5);
    let source = if release == 27 {
        mov(&mut a, 255, count);
        255
    } else {
        0
    };
    issue(&mut a, release, 0, source);
    if extra_p {
        issue(&mut a, 28, 0, 0);
    }
    a.push(END);
    let consumers: Vec<_> = (0..2)
        .map(|c| {
            if c >= consumers {
                return vec![END];
            }
            let mut w = vec![];
            delay(&mut w, 4);
            issue(&mut w, 28, 0, 0);
            mov(&mut w, 3, 101 + c as u32);
            w.push(END);
            w
        })
        .collect();
    [a, consumers[0].clone(), consumers[1].clone()]
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn semaphore_queued_wakeups_bulk_credit_release_all_and_deadlock() {
    let gpu = gpu();
    let input = input();
    for (op, count, consumers, extra, expected) in [
        (26, 0, 1, false, GwsStatus::Complete),
        (27, 2, 2, false, GwsStatus::Complete),
        (27, 3, 2, true, GwsStatus::Complete),
        (24, 0, 2, false, GwsStatus::Complete),
        (27, 0, 2, false, GwsStatus::Deadlock),
        (27, 1, 2, false, GwsStatus::Deadlock),
        (24, 0, 2, true, GwsStatus::Deadlock),
    ] {
        let r = run(&gpu, semaphore(op, count, consumers, extra), &input, 4096);
        assert_eq!(r.status, expected, "op{op} count{count}");
        assert_eq!(r.resources[0].counter, 0);
        assert_eq!(r.lanes[0], input[0]);
        let woke = if op == 27 {
            count.min(consumers as u32)
        } else {
            consumers as u32
        };
        assert_eq!(r.resources[0].woken, woke);
        for c in 0..consumers {
            if c < (woke as usize) {
                assert_eq!(r.lanes[c + 1], [101 + c as u32; 32]);
            } else {
                assert_eq!(r.lanes[c + 1], input[c + 1]);
            }
        }
        if expected == GwsStatus::Complete {
            assert_eq!(r.resources[0].queue_mask, 0);
            assert!(r.waves.iter().all(|w| w.ended && !w.pending));
        } else {
            assert_ne!(r.resources[0].queue_mask, 0);
            assert!(r.waves.iter().any(|w| w.pending && !w.completed));
        }
    }
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn generation_barrier_latches_ready_across_delayed_acknowledgement() {
    let gpu = gpu();
    let mut a = vec![];
    mov(&mut a, 4, 1);
    issue(&mut a, 25, 1, 4);
    a.extend([0xd8760001, 4]);
    a.extend([0xbf8c3f70; 24]);
    a.push(WAIT);
    issue(&mut a, 29, 1, 4);
    mov(&mut a, 3, 201);
    a.push(END);
    let mut b = vec![];
    delay(&mut b, 5);
    mov(&mut b, 255, 1);
    issue(&mut b, 29, 1, 255);
    issue(&mut b, 29, 1, 255);
    mov(&mut b, 3, 202);
    b.push(END);
    let data = input();
    let r = run(&gpu, [a, b, vec![END]], &data, 4096);
    assert_eq!(r.status, GwsStatus::Complete);
    assert_eq!(r.resources[1].generations, 2);
    assert!(!r.resources[1].flag);
    assert_eq!(r.resources[1].counter, 1);
    assert_eq!(r.resources[1].woken, 4);
    assert_eq!(r.resources[1].queue_mask, 0);
    assert_eq!(r.lanes[0], [201; 32]);
    assert_eq!(r.lanes[1], [202; 32]);
    assert_eq!(r.lanes[2], data[2]);
}

#[test]
#[ignore = "requires coordinated native Metal run"]
fn input_lane_zero_selection_aliases_budget_and_runtime_rejections() {
    let gpu = gpu();
    let mut data = input();
    data[0][0] = 1;
    let mut a = vec![];
    issue(&mut a, 25, 0, 3);
    a.push(END);
    let r = run(&gpu, [a.clone(), vec![END], vec![END]], &data, 4096);
    assert_eq!(r.status, GwsStatus::Complete);
    assert_eq!(r.lanes, data);
    assert_eq!(r.resources[0].counter, 1);
    // v255 captures the initial input; v3 becomes the distinct lane index.
    let mut capture = vec![0x7ffe0303, 0x7e060302];
    issue(&mut capture, 25, 0, 255);
    capture.push(END);
    let r = run(&gpu, [capture, vec![END], vec![END]], &data, 4096);
    assert_eq!(r.status, GwsStatus::Complete);
    assert_eq!(r.resources[0].counter, 1);
    assert_eq!(r.lanes[0], std::array::from_fn(|l| l as u32));
    let r = run(&gpu, [a.clone(), vec![END], vec![END]], &data, 1);
    assert_eq!(r.status, GwsStatus::BudgetExceeded);
    assert_eq!(r.steps, 1);
    assert!(r.waves[0].pending && r.waves[0].completed);
    for value in [2, u32::MAX] {
        data[0][0] = value;
        let r = run(&gpu, [a.clone(), vec![END], vec![END]], &data, 4096);
        assert_eq!(r.status, GwsStatus::InvalidValue);
    }
    data[0][0] = 1;
    let mut ambiguous = a.clone();
    ambiguous.pop();
    issue(&mut ambiguous, 24, 0, 0);
    ambiguous.push(END);
    assert_eq!(
        run(&gpu, [ambiguous, vec![END], vec![END]], &data, 4096).status,
        GwsStatus::InvalidResourceState
    );
    let mut uninitialized = vec![];
    issue(&mut uninitialized, 28, 0, 0);
    uninitialized.push(END);
    assert_eq!(
        run(&gpu, [uninitialized, vec![END], vec![END]], &data, 4096).status,
        GwsStatus::InvalidResourceState
    );
    for value in [0, 2] {
        let mut bad = vec![];
        mov(&mut bad, 4, value);
        issue(&mut bad, 25, 1, 4);
        bad.push(END);
        assert_eq!(
            run(&gpu, [bad, vec![END], vec![END]], &data, 4096).status,
            GwsStatus::InvalidValue
        );
    }
    for reload in [0, 2] {
        let mut bad = vec![];
        mov(&mut bad, 4, 1);
        issue(&mut bad, 25, 1, 4);
        mov(&mut bad, 4, reload);
        issue(&mut bad, 29, 1, 4);
        bad.push(END);
        assert_eq!(
            run(&gpu, [bad, vec![END], vec![END]], &data, 4096).status,
            GwsStatus::InvalidValue
        );
    }
    // Idle INIT retains cumulative queue diagnostics after completed acquisitions.
    let mut reset = semaphore(24, 0, 2, false);
    reset[0].pop();
    delay(&mut reset[0], 6);
    mov(&mut reset[0], 4, 0);
    issue(&mut reset[0], 25, 0, 4);
    reset[0].push(END);
    let report = run(&gpu, reset, &data, 4096);
    assert_eq!(report.status, GwsStatus::Complete);
    assert_eq!(report.resources[0].enqueued, 2);
    assert_eq!(report.resources[0].woken, 2);
    assert_eq!(report.resources[0].counter, 0);
    let mut bulk = semaphore(27, 4, 2, false);
    assert_eq!(
        run(&gpu, bulk.clone(), &data, 4096).status,
        GwsStatus::InvalidValue
    );
    // Zero initialization, then RELEASE_ALL with no queue must not create credits.
    bulk[0] = vec![];
    mov(&mut bulk[0], 4, 0);
    issue(&mut bulk[0], 25, 0, 4);
    issue(&mut bulk[0], 24, 0, 0);
    issue(&mut bulk[0], 28, 0, 0);
    bulk[0].push(END);
    assert_eq!(
        run(&gpu, [bulk[0].clone(), vec![END], vec![END]], &data, 4096).status,
        GwsStatus::Deadlock
    );
}

#[test]
#[ignore = "requires coordinated native Metal run"]
fn reinitialization_with_outstanding_events_and_unmatched_barrier_reject() {
    let gpu = gpu();
    for ready_event in [false, true] {
        let mut a = vec![];
        mov(&mut a, 4, if ready_event { 1 } else { 0 });
        issue(&mut a, 25, 0, 4);
        a.extend([0xd8720000, 0]);
        a.extend([0xbf8c3f70; 24]);
        a.extend([WAIT, END]);
        let mut b = vec![];
        delay(&mut b, 8);
        mov(&mut b, 4, 0);
        issue(&mut b, 25, 0, 4);
        b.push(END);
        let r = run(&gpu, [a, b, vec![END]], &input(), 4096);
        assert_eq!(r.status, GwsStatus::InvalidResourceState);
        assert!(r.waves[0].pending);
        assert_eq!(r.waves[0].completed, ready_event);
    }
    let mut a = vec![];
    mov(&mut a, 4, 1);
    issue(&mut a, 25, 1, 4);
    issue(&mut a, 29, 1, 4);
    a.push(END);
    let r = run(&gpu, [a, vec![END], vec![END]], &input(), 4096);
    assert_eq!(r.status, GwsStatus::Deadlock);
    assert_eq!(r.resources[1].counter, 0);
    assert_eq!(r.resources[1].queue_mask, 1);
    assert_eq!(r.resources[1].generations, 0);
    // Resource1 barrier cannot release a semaphore waiter on resource0.
    let mut a = vec![];
    mov(&mut a, 4, 0);
    issue(&mut a, 25, 0, 4);
    issue(&mut a, 28, 0, 0);
    a.push(END);
    let mut b = vec![];
    mov(&mut b, 4, 1);
    issue(&mut b, 25, 1, 4);
    issue(&mut b, 29, 1, 4);
    b.push(END);
    let mut c = vec![];
    delay(&mut c, 5);
    mov(&mut c, 4, 1);
    issue(&mut c, 29, 1, 4);
    c.push(END);
    let r = run(&gpu, [a, b, c], &input(), 4096);
    assert_eq!(r.status, GwsStatus::Deadlock);
    assert_eq!(r.resources[0].queue_mask, 1);
    assert_eq!(r.resources[1].generations, 1);
    assert_eq!(r.resources[1].queue_mask, 0);
}
#[test]
#[ignore = "requires coordinated native Metal run"]
fn arithmetic_bound_fails_before_overflow_and_budget_boundary_is_exact() {
    let gpu = gpu();
    let mut streams: [Vec<u32>; 3] = std::array::from_fn(|_| vec![]);
    mov(&mut streams[0], 4, 0);
    issue(&mut streams[0], 25, 0, 4);
    for w in &mut streams[1..] {
        delay(w, 4);
    }
    for w in &mut streams {
        mov(w, 255, 3);
        for _ in 0..120 {
            issue(w, 27, 0, 255);
        }
        w.push(END);
    }
    let r = run(&gpu, streams, &input(), 4096);
    assert_eq!(r.status, GwsStatus::InvalidValue);
    assert_eq!(r.resources[0].counter, 1023);
    let mut a = vec![];
    mov(&mut a, 4, 0);
    issue(&mut a, 25, 0, 4);
    a.push(END);
    let streams = [a, vec![END], vec![END]];
    let complete = run(&gpu, streams.clone(), &input(), 4096);
    assert_eq!(complete.status, GwsStatus::Complete);
    assert_eq!(
        run(&gpu, streams.clone(), &input(), complete.steps).status,
        GwsStatus::Complete
    );
    assert_eq!(
        run(&gpu, streams, &input(), complete.steps - 1).status,
        GwsStatus::BudgetExceeded
    );
}
