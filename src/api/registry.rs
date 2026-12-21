//! The active provider and the registry of available data sources.

use crate::api::Provider;
use crate::model::provider::{Capabilities, Source};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

/// Holds every registered provider and which source is active.
pub(crate) struct Providers {
    current: Cell<Source>,
    by_source: HashMap<Source, Arc<dyn Provider>>,
}

impl Providers {
    /// Build a registry from providers. A requested source that is not
    /// registered falls back to the first available provider.
    pub(crate) fn new(providers: Vec<Arc<dyn Provider>>, current: Source) -> Self {
        let mut by_source = HashMap::new();
        for provider in providers {
            by_source.insert(provider.source(), provider);
        }
        let current = if by_source.contains_key(&current) {
            current
        } else {
            by_source.keys().next().copied().unwrap_or(current)
        };
        Self {
            current: Cell::new(current),
            by_source,
        }
    }

    #[cfg(test)]
    pub(crate) fn single(provider: Arc<dyn Provider>) -> Self {
        let source = provider.source();
        Self::new(vec![provider], source)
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

    /// Switch the active source. Returns false when no provider is registered
    /// for it.
    pub(crate) fn set_source(&self, source: Source) -> bool {
        if self.by_source.contains_key(&source) {
            self.current.set(source);
            true
        } else {
            false
        }
    }

    /// Every registered source, in a stable display order.
    pub(crate) fn available(&self) -> Vec<Source> {
        Source::ALL
            .into_iter()
            .filter(|source| self.by_source.contains_key(source))
            .collect()
    }
}
