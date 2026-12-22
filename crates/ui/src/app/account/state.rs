use magenta_core::{ProviderAccount, ProviderErrorKind};

use crate::{ErrorPresentation, ErrorSeverity};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountAction {
    ReloadModels,
    Connect,
    Disconnect,
    RetryKeyring,
    RetryDisconnect,
}

impl AccountAction {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Connect => "Connect ChatGPT…",
            Self::ReloadModels => "Reload models",
            Self::Disconnect => "Disconnect",
            Self::RetryKeyring => "Retry keyring",
            Self::RetryDisconnect => "Retry disconnect",
        }
    }
}

#[derive(Clone, Debug)]
pub enum AccountState {
    Restoring,
    SignedOut,
    WaitingForBrowser,
    Connected(ProviderAccount),
    Disconnecting,
    Failed {
        error: ErrorPresentation,
        action: AccountAction,
    },
}

impl AccountState {
    pub(super) const fn failure(kind: ProviderErrorKind) -> Self {
        Self::Failed {
            error: crate::provider_error_presentation(kind),
            action: match kind {
                ProviderErrorKind::CredentialStore => AccountAction::RetryKeyring,
                _ => AccountAction::Connect,
            },
        }
    }

    pub(super) const fn disconnect_failed() -> Self {
        Self::Failed {
            error: ErrorPresentation {
                code: "MAG-ACCOUNT-DISCONNECT",
                severity: ErrorSeverity::Error,
                title: "Saved sign-in may remain",
                message: "Unlock your keyring and retry disconnecting. Magenta may sign in again on restart.",
            },
            action: AccountAction::RetryDisconnect,
        }
    }

    pub(crate) fn action(&self) -> Option<AccountAction> {
        match self {
            Self::Restoring | Self::WaitingForBrowser | Self::Disconnecting => None,
            Self::SignedOut => Some(AccountAction::Connect),
            Self::Connected(account) if account.provider.0 != "openai" => {
                Some(AccountAction::ReloadModels)
            }
            Self::Connected(_) => Some(AccountAction::Disconnect),
            Self::Failed { action, .. } => Some(*action),
        }
    }

    pub(crate) const fn connected(&self) -> Option<&ProviderAccount> {
        match self {
            Self::Connected(account) => Some(account),
            _ => None,
        }
    }
}
