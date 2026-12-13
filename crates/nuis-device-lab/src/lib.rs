//! Opt-in execution profile. No provider is installed in the default YIR registry.
use nuis_runtime::device_image::DeviceRegistration;
use yir_core::{
    ExecutionState, FunctionParameterContract, InstructionSemantics, Node, RegisteredMod, Resource,
    Value, YirModule, YirValueOwnership,
};

pub mod delta;
pub mod scalar;
#[cfg(feature = "source")]
pub mod source;

pub const REGISTRATIONS: &[DeviceRegistration] = &[scalar::REGISTRATION, delta::REGISTRATION];
