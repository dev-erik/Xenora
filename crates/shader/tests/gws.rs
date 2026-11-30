// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, GwsConfig, compile_gws};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
const END: u32 = 0xbf810000;
const WAIT: u32 = 0xbf8cc07f;
#[test]
fn accepts_three_decoded_streams_and_preserves_runtime_inputs() {
    let a = bytes(&[0x7e080280, 0xd8660000, 4, WAIT, END]);
    let end = bytes(&[END]);
    let shader = compile_gws(Gfx1030, [&a, &end, &end], GwsConfig { step_budget: 100 }).unwrap();
    let input = std::array::from_fn(|w| std::array::from_fn(|l| (w * 32 + l) as u32));
    let packed = shader.pack_input(&input);
    assert_eq!(packed.len(), 160);
    assert_eq!(&packed[..96], &(0..96).collect::<Vec<_>>());
    assert!(shader.msl().contains("kernel void xenora_gws"));
}
#[test]
fn rejects_wrong_waits_pending_end_and_invalid_programs() {
    let end = bytes(&[END]);
    for wait in [0xbf8c3f70, 0xbbfd0000, 0xbc7d0000, 0xbcfd0000] {
        let bad = bytes(&[0xd8720000, 0, wait, END]);
        assert!(compile_gws(Gfx1030, [&bad, &end, &end], GwsConfig { step_budget: 100 }).is_err());
        let good = bytes(&[0xd8720000, 0, wait, WAIT, END]);
        compile_gws(Gfx1030, [&good, &end, &end], GwsConfig { step_budget: 100 }).unwrap();
    }
    for words in [
        vec![0xd86a0001, 0, WAIT, END],
        vec![0xd8660000, 4, WAIT, END],
        vec![END, END],
        vec![0xbf820000, END],
        vec![0xd8720000, 0, 0x7e060280, WAIT, END],
    ] {
        assert!(
            compile_gws(
                Gfx1030,
                [&bytes(&words), &end, &end],
                GwsConfig { step_budget: 100 }
            )
            .is_err()
        );
    }
    for budget in [0, 4097] {
        assert!(
            compile_gws(
                Gfx1030,
                [&end, &end, &end],
                GwsConfig {
                    step_budget: budget
                }
            )
            .is_err()
        );
    }
}

#[test]
fn rejects_malformed_streams_and_unrelated_shader_paths() {
    use xenora_shader::{compile, compile_graphics};
    let end = bytes(&[END]);
    let valid = bytes(&[0xd8660000, 3, WAIT, END]);
    for n in 0..valid.len() {
        assert!(
            compile_gws(
                Gfx1030,
                [&valid[..n], &end, &end],
                GwsConfig { step_budget: 100 }
            )
            .is_err()
        );
    }
    assert!(compile(Gfx1030, &valid).is_err());
    let vs = include_bytes!("../../../fixtures/rdna2/x9-constant-vs.bin");
    let ps = include_bytes!("../../../fixtures/rdna2/x9-constant-ps.bin");
    for hidden in [false, true] {
        let mut raw = if hidden { bytes(&[0xbf820002]) } else { vec![] };
        raw.extend(bytes(&[0xd86a0000, 0]));
        raw.extend(ps);
        assert!(compile_graphics(Gfx1030, vs, &raw).is_err());
    }
    for src in [0, 1, 4, 255] {
        assert!(
            compile_gws(
                Gfx1030,
                [&bytes(&[0xd8660000, src, WAIT, END]), &end, &end],
                GwsConfig { step_budget: 100 }
            )
            .is_err()
        );
    }
    let mut long = vec![0x7e080280; 257];
    long.extend([0xd8660000, 4, WAIT, END]);
    assert!(
        compile_gws(
            Gfx1030,
            [&bytes(&long), &end, &end],
            GwsConfig { step_budget: 100 }
        )
        .is_err()
    );
}
#[test]
fn readback_keeps_failure_diagnostics_and_rejects_invalid_success() {
    use xenora_shader::GwsStatus;
    let a = bytes(&[0xd8720000, 0, WAIT, END]);
    let end = bytes(&[END]);
    let shader = compile_gws(Gfx1030, [&a, &end, &end], GwsConfig { step_budget: 100 }).unwrap();
    let mut output = vec![0; 160];
    output[96] = 1;
    output[97] = 3;
    output[98 + 2] = 1;
    output[98 + 3] = 1;
    output[98 + 4] = 1;
    output[112] = 1;
    output[113] = 1;
    for base in [116, 120] {
        output[base] = 1;
        output[base + 3] = 1;
    }
    let report = shader.read_report(&output).unwrap();
    assert_eq!(report.status, GwsStatus::Deadlock);
    assert!(report.waves[0].pending && !report.waves[0].completed);
    assert_eq!(report.resources[0].queue_mask, 1);
    for (index, value) in [
        (96, 9),
        (97, 101),
        (97, 0),
        (97, 2),
        (97, 4),
        (99, 2),
        (101, 8),
        (112, 4),
        (113, 2),
        (124, 1),
    ] {
        let mut bad = output.clone();
        bad[index] = value;
        assert!(shader.read_report(&bad).is_err());
    }
    output[96] = 0;
    assert!(shader.read_report(&output).is_err());
    for len in [0, 96, 159, 161] {
        assert!(shader.read_report(&vec![0; len]).is_err());
    }
}

#[test]
fn barrier_participant_limit_allows_deadlock_but_rejects_three_streams() {
    let barrier = bytes(&[0xd8760001, 3, WAIT, END]);
    let end = bytes(&[END]);
    for streams in [
        [&barrier[..], &end[..], &end[..]],
        [&barrier[..], &barrier[..], &end[..]],
    ] {
        compile_gws(Gfx1030, streams, GwsConfig { step_budget: 100 }).unwrap();
    }
    let error = compile_gws(
        Gfx1030,
        [&barrier, &barrier, &barrier],
        GwsConfig { step_budget: 100 },
    )
    .unwrap_err();
    assert!(error.to_string().contains("at most two"));
}

#[test]
fn readback_rejects_impossible_retirement_and_terminal_status() {
    let stream = bytes(&[0xd8660000, 3, WAIT, END]);
    let end = bytes(&[END]);
    let shader = compile_gws(
        Gfx1030,
        [&stream, &end, &end],
        GwsConfig { step_budget: 100 },
    )
    .unwrap();
    let mut complete = [0; 160];
    complete[97] = 5;
    complete[100] = 1; // Resource initialized by the retired INIT.
    for (base, pc) in [(112, 3), (116, 1), (120, 1)] {
        complete[base] = pc;
        complete[base + 3] = 1;
    }
    shader.read_report(&complete).unwrap();
    for steps in [0, 4, 6] {
        let mut bad = complete;
        bad[97] = steps;
        assert!(shader.read_report(&bad).is_err(), "success steps={steps}");
    }
    for status in 1..=4 {
        let mut bad = complete;
        bad[96] = status;
        bad[97] = if status >= 3 { 6 } else { 5 };
        assert!(
            shader.read_report(&bad).is_err(),
            "all ended status={status}"
        );
    }
    // Faulting INIT consumes a step without retiring its PC; the other waves ended.
    for status in [3, 4] {
        let mut fault = [0; 160];
        fault[96] = status;
        fault[97] = 3;
        for base in [116, 120] {
            fault[base] = 1;
            fault[base + 3] = 1;
        }
        shader.read_report(&fault).unwrap();
        for steps in [0, 2, 4] {
            fault[97] = steps;
            assert!(
                shader.read_report(&fault).is_err(),
                "fault={status} steps={steps}"
            );
        }
    }
    // Budget one stops after INIT; its acknowledgment has not executed.
    let shader = compile_gws(Gfx1030, [&stream, &end, &end], GwsConfig { step_budget: 1 }).unwrap();
    let mut budget = [0; 160];
    budget[96] = 2;
    budget[97] = 1;
    budget[100] = 1;
    budget[112] = 1;
    budget[113] = 1;
    budget[114] = 1;
    shader.read_report(&budget).unwrap();
    budget[97] = 0;
    assert!(shader.read_report(&budget).is_err());
}
