use std::{future::Future, pin::Pin};

use super::{EffortLevel, GenerationLimits, ModelId, ProviderError, ProviderId};

pub type ModelCatalogFuture =
    Pin<Box<dyn Future<Output = Result<Vec<ModelDescriptor>, ProviderError>> + Send + 'static>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelDescriptor {
    pub provider: ProviderId,
    pub id: ModelId,
    pub display_name: String,
    pub description: Option<String>,
    pub priority: i32,
    pub default_effort: EffortLevel,
    pub supported_efforts: Vec<EffortLevel>,
    pub limits: GenerationLimits,
}

impl ModelDescriptor {
    /// Providers that omit the list offer only the advertised default.
    #[must_use]
    pub const fn available_efforts(&self) -> &[EffortLevel] {
        if self.supported_efforts.is_empty() {
            std::slice::from_ref(&self.default_effort)
        } else {
            self.supported_efforts.as_slice()
        }
    }
}

pub trait ModelCatalog: Send + Sync {
    fn models(&self) -> ModelCatalogFuture;
}
