// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{MetalError, NativeCompute};
use xenora_shader::{BvhLane, CompiledBvh};
impl NativeCompute {
    /// Execute an admitted byte program over original raw node/ray inputs.
    pub fn run_compiled_bvh(
        &self,
        program: &CompiledBvh,
        descriptor: &[u32; 4],
        arena: &[u8],
        lanes: &[BvhLane],
    ) -> Result<Vec<[u32; 4]>, MetalError> {
        let input = program
            .pack_input(descriptor, arena, lanes)
            .map_err(|e| MetalError::new("BVH input", e.to_string()))?;
        let output = self.run_words(program.msl(), "xenora_bvh", &input)?;
        program
            .read_output(descriptor, arena, lanes, &output)
            .map_err(|e| MetalError::new("BVH readback", e.to_string()))
    }
}
