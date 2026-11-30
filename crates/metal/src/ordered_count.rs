// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{MetalError, NativeCompute};
use std::fmt;
use xenora_shader::{
    CompiledOrderedCount, OrderedCountError, OrderedCountReport, OrderedCountStatus,
};
#[derive(Debug)]
pub enum OrderedCountRunError {
    Native(MetalError),
    Runtime(Box<OrderedCountReport>),
    Readback(OrderedCountError),
    Input(OrderedCountError),
}
impl fmt::Display for OrderedCountRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Native(e) => write!(f, "ordered native: {e}"),
            Self::Runtime(r) => write!(f, "ordered runtime {:?} after {} steps", r.status, r.steps),
            Self::Readback(e) => write!(f, "ordered readback: {e}"),
            Self::Input(e) => write!(f, "ordered input: {e}"),
        }
    }
}
impl std::error::Error for OrderedCountRunError {}
impl NativeCompute {
    /// Execute the isolated EXEC1 ordered domain on GPU; host supplies only initial counter.
    pub fn run_ordered_count(
        &self,
        program: &CompiledOrderedCount,
        initial_counter: u32,
    ) -> Result<OrderedCountReport, OrderedCountRunError> {
        let input = program
            .pack_input(initial_counter)
            .map_err(OrderedCountRunError::Input)?;
        let output = self
            .run_words(program.msl(), "xenora_ordered_count", &input)
            .map_err(OrderedCountRunError::Native)?;
        let report = program
            .read_report(&output)
            .map_err(OrderedCountRunError::Readback)?;
        if report.status != OrderedCountStatus::Complete {
            return Err(OrderedCountRunError::Runtime(Box::new(report)));
        }
        Ok(report)
    }
}
