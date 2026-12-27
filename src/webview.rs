use crate::model::SessionState;
use std::collections::HashMap;
use webkit6::prelude::*;
use webkit6::{NetworkSession, Settings, UserContentManager, WebView};

/// Holds shared and ephemeral WebKit network sessions plus lazily-instantiated WebViews.
/// Restored tabs do not allocate a WebView or WebKitWebProcess until first visited.
pub struct WebEngine {
    regular_session: NetworkSession,
    ephemeral_session: NetworkSession,
    views: HashMap<String, WebView>,
}

impl WebEngine {
    pub fn new() -> Self {
        let data_dir = SessionState::data_dir().join("webkit-data");
        let cache_dir = SessionState::cache_dir().join("webkit-cache");
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&cache_dir);

        let regular_session = NetworkSession::new(
            Some(&data_dir.to_string_lossy()),
            Some(&cache_dir.to_string_lossy()),
        );
        regular_session.set_itp_enabled(true);

        let ephemeral_session = NetworkSession::new_ephemeral();

        Self {
            regular_session,
            ephemeral_session,
            views: HashMap::new(),
        }
    }

    pub fn get_view(&self, tab_id: &str) -> Option<&WebView> {
        self.views.get(tab_id)
    }

    pub fn remove_view(&mut self, tab_id: &str) {
        self.views.remove(tab_id);
    }

    /// Lazily creates a WebView for `tab_id` if one does not exist yet.
    /// Returns `(view, was_created)`.
    pub fn ensure_view(&mut self, tab_id: &str, is_private: bool) -> (WebView, bool) {
        if let Some(existing) = self.views.get(tab_id) {
            return (existing.clone(), false);
        }

        let session = if is_private {
            &self.ephemeral_session
        } else {
            &self.regular_session
        };

        let ucm = UserContentManager::new();
        let settings = Settings::new();
        settings.set_enable_developer_extras(true);
        settings.set_enable_smooth_scrolling(true);
        settings.set_enable_back_forward_navigation_gestures(true);
        settings.set_javascript_can_access_clipboard(false);

        let view = WebView::builder()
            .network_session(session)
            .user_content_manager(&ucm)
            .settings(&settings)
            .build();
        view.set_hexpand(true);
        view.set_vexpand(true);

        self.views.insert(tab_id.to_string(), view.clone());
        (view, true)
    }
}
