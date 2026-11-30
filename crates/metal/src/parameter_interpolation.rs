// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{MetalError, NativeCompute};
use xenora_shader::{CompiledParameterInterpolation, InterpolationLane, ParameterLds};
impl NativeCompute {
    /// Execute actual parameter-load/interpolation instructions using immutable synthetic inputs.
    ///
    /// # Errors
    /// Rejects out-of-domain inputs before dispatch, native failures, and malformed readback.
    pub fn run_parameter_interpolation(
        &self,
        program: &CompiledParameterInterpolation,
        parameters: &ParameterLds,
        lanes: &[InterpolationLane],
    ) -> Result<Vec<[u32; 4]>, MetalError> {
        let input = program
            .pack_input(parameters, lanes)
            .map_err(|e| MetalError::new("parameter interpolation input", e.to_string()))?;
        let output = self.run_words(program.msl(), "xenora_parameter_interpolation", &input)?;
        program
            .read_output(parameters, &output)
            .map_err(|e| MetalError::new("parameter interpolation output", e.to_string()))
    }
}
