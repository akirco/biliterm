//! The active provider and the registry of available data sources.

use biliterm_core::model::source::{Capabilities, Source};
use biliterm_core::provider::Provider;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

/// Holds every registered provider and which source is active.
pub(crate) struct Providers {
    current: Cell<Source>,
    by_source: HashMap<Source, Arc<dyn Provider>>,
}

impl Providers {
    /// Build a registry from providers; the current source must be present.
    pub(crate) fn new(providers: Vec<Arc<dyn Provider>>, current: Source) -> Self {
        let mut by_source = HashMap::new();
        for provider in providers {
            by_source.insert(provider.source(), provider);
        }
        debug_assert!(
            by_source.contains_key(&current),
            "current source must have a provider"
        );
        Self {
            current: Cell::new(current),
            by_source,
        }
    }

    pub(crate) fn source(&self) -> Source {
        self.current.get()
    }

    pub(crate) fn provider(&self) -> Arc<dyn Provider> {
        let source = self.source();
        self.by_source
            .get(&source)
            .cloned()
            .expect("current provider is registered")
    }

    pub(crate) fn capabilities(&self) -> Capabilities {
        self.provider().capabilities()
    }
}
