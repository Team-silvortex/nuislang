//! Opt-in execution profile. No provider is installed in the default YIR registry.
use nuis_runtime::device_image::DeviceRegistration;
use yir_core::{
    ExecutionState, FunctionParameterContract, InstructionSemantics, Node, RegisteredMod, Resource,
    Value, YirModule, YirValueOwnership,
};

pub mod bias;
pub mod delta;
pub mod scalar;
#[cfg(feature = "source")]
pub mod source;

pub const REGISTRATIONS: &[DeviceRegistration] = &[
    scalar::REGISTRATION,
    delta::REGISTRATION,
    bias::REGISTRATION,
];

// Broadcast the instruction result to the lab device's own output lanes.
fn fill_window(words: &mut [i64], value: i64) -> Result<(), String> {
    words.fill(value);
    Ok(())
}

// Lab devices reduce the local window to their existing scalar operand.
// This choice belongs to these providers, not to Data or the host scheduler.
fn sum_window(words: &[i64]) -> Result<i64, String> {
    words.iter().try_fold(0i64, |sum, word| {
        sum.checked_add(*word)
            .ok_or_else(|| "device window sum overflow".into())
    })
}
