// SPDX-License-Identifier: GPL-3.0-or-later
use xenora_shader::{Architecture::Gfx1030, OrderedCountConfig, compile_ordered_count};
#[test]
fn fixture_and_hand_derived_report_agree_with_independent_reference() {
    let fixture = include_bytes!("../../../fixtures/rdna2/ordered-count.bin");
    let p = compile_ordered_count(
        Gfx1030,
        [fixture; 3],
        OrderedCountConfig { step_budget: 100 },
    )
    .unwrap();
    let actual = xenora_ref::ordered_count::execute([fixture; 3], 7, 100).unwrap();
    let expected = [
        7, 8, 9, 10, 0, 12, 3, 7, 7, 0, 57, 3, 4, 4, 4, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0,
    ];
    assert_eq!(actual, expected);
    assert_eq!(p.read_report(&actual).unwrap().words(), actual);
}
