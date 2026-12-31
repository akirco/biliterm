//! Test-only app constructors.

use super::{App, AppInner, images_service, playback_service};
use crate::infra::api::Provider;
use std::rc::Rc;
use std::sync::Arc;

impl App {
    /// A copy of this app that shares its state and view handles but talks to
    /// a different provider. Only the page tests need it, to swap in a fake.
    pub(crate) fn with_provider(&self, provider: Arc<dyn Provider>) -> Self {
        Self(Rc::new(AppInner {
            tui: self.tui.clone(),
            client: self.client.clone(),
            providers: crate::test_support::providers(provider.clone()),
            cache: self.cache.clone(),
            page: self.page.clone(),
            detail: self.detail.clone(),
            login: self.login.clone(),
            downloads: self.downloads.clone(),
            settings: self.settings.clone(),
            ui: self.ui.clone(),
            images: images_service(&self.tui, provider.clone()),
            playback: playback_service(&self.tui, &self.client, provider),
        }))
    }
}
