// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(dead_code)]
pub fn instruction(
    second: bool,
    e64: bool,
    dst: u8,
    coordinate: u8,
    attribute: u8,
    component: u8,
) -> Vec<u8> {
    let words = if e64 {
        vec![
            0xd6000000 | (u32::from(second) << 16) | u32::from(dst),
            0x02020000
                | (u32::from(coordinate) << 9)
                | u32::from(attribute)
                | (u32::from(component) << 6),
        ]
    } else {
        vec![
            0xc8000000
                | (u32::from(second) << 16)
                | (u32::from(dst) << 18)
                | u32::from(coordinate)
                | (u32::from(attribute) << 10)
                | (u32::from(component) << 8),
        ]
    };
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}
pub fn pixel(first64: bool, second64: bool) -> Vec<u8> {
    let mut code = vec![];
    for component in 0..4 {
        code.extend(instruction(false, first64, 2 + component, 0, 0, component));
        code.extend(instruction(true, second64, 2 + component, 1, 0, component));
    }
    code.extend(
        [0xf800180fu32, 0x05040302, 0xbf810000]
            .into_iter()
            .flat_map(u32::to_le_bytes),
    );
    code
}
