use crate::provider_runtime_ipc::RejectionCode;

/// Identifies which side of the native session terminated. Host input loss
/// is not provider evidence, even when dropping the connection also stops nsdb.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSessionTerminal {
    Provider(NativeProviderTerminal),
    HostInputInterrupted,
}

impl NativeSessionTerminal {
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Provider(t) => t.exit_code(),
            Self::HostInputInterrupted => 89,
        }
    }

    pub fn from_exit_code(code: i32) -> Option<Self> {
        if code == i32::from(Self::HostInputInterrupted.exit_code()) {
            Some(Self::HostInputInterrupted)
        } else {
            NativeProviderTerminal::from_exit_code(code).map(Self::Provider)
        }
    }
}

/// Machine-readable failures of a strict native provider session. A signal,
/// ordinary host failure, or success is not a provider receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeProviderTerminal {
    Rejected(RejectionCode),
    TransportInterrupted,
    /// A complete dispatch reply arrived, but its physical fence was not admitted.
    InvalidCompletion,
}

impl NativeProviderTerminal {
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Rejected(code) => 80 + code as u8,
            Self::TransportInterrupted => 87,
            Self::InvalidCompletion => 88,
        }
    }

    pub fn from_exit_code(code: i32) -> Option<Self> {
        use RejectionCode::*;
        match code {
            81 => Some(Self::Rejected(Request)),
            82 => Some(Self::Rejected(Budget)),
            83 => Some(Self::Rejected(Execution)),
            84 => Some(Self::Rejected(Result)),
            85 => Some(Self::Rejected(Finalization)),
            86 => Some(Self::Rejected(Exchange)),
            87 => Some(Self::TransportInterrupted),
            88 => Some(Self::InvalidCompletion),
            _ => None,
        }
    }
}
