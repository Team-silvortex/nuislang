use crate::application_failure::ProviderFailure;
use yir_core::native_scalar_session::NativeSessionTerminal;

#[derive(Debug)]
pub(super) struct RunFailure {
    pub detail: String,
    pub terminal: Option<NativeSessionTerminal>,
}

impl RunFailure {
    pub fn input_interrupted(detail: String) -> Self {
        Self {
            detail,
            terminal: Some(NativeSessionTerminal::HostInputInterrupted),
        }
    }
}

impl From<ProviderFailure> for RunFailure {
    fn from(error: ProviderFailure) -> Self {
        Self {
            detail: error.detail,
            terminal: error.terminal.map(NativeSessionTerminal::Provider),
        }
    }
}

impl From<String> for RunFailure {
    fn from(detail: String) -> Self {
        Self {
            detail,
            terminal: None,
        }
    }
}

impl From<&str> for RunFailure {
    fn from(detail: &str) -> Self {
        detail.to_owned().into()
    }
}
