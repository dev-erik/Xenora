// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{MetalError, NativeCompute};
use std::fmt;
use xenora_shader::{CompiledGwsProgram, GwsCompileError, GwsReport, GwsStatus};
#[derive(Debug)]
pub enum GwsRunError {
    Native(MetalError),
    Runtime(Box<GwsReport>),
    Readback(GwsCompileError),
}
impl fmt::Display for GwsRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Native(e) => write!(f, "GWS native execution: {e}"),
            Self::Runtime(r) => write!(f, "GWS runtime {:?} after {} steps", r.status, r.steps),
            Self::Readback(e) => write!(f, "GWS readback: {e}"),
        }
    }
}
impl std::error::Error for GwsRunError {}
impl NativeCompute {
    /// Execute three virtual Wave32 streams entirely on GPU and retain runtime diagnostics.
    ///
    /// # Errors
    /// Reports native failures, invalid readback, and guest deadlock/budget/contract failures.
    pub fn run_compiled_gws(
        &self,
        program: &CompiledGwsProgram,
        input: &[[u32; 32]; 3],
    ) -> Result<GwsReport, GwsRunError> {
        let packed = program.pack_input(input);
        let words = self
            .run_words(program.msl(), "xenora_gws", &packed)
            .map_err(GwsRunError::Native)?;
        let report = program.read_report(&words).map_err(GwsRunError::Readback)?;
        if report.status != GwsStatus::Complete {
            return Err(GwsRunError::Runtime(Box::new(report)));
        }
        Ok(report)
    }
}
