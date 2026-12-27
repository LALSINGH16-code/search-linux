use crate::blocker::{CURTAIN_PICKER_JS, CurtainManager, ShieldManager};
use crate::model::{CurtainRules, SessionState, ShieldConfig, extract_host};
use crate::reader::READER_EXTRACT_JS;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use webkit6::prelude::*;
use webkit6::{NetworkSession, Settings, UserContentManager, WebView};

/// Holds shared and ephemeral WebKit network sessions plus lazily-instantiated WebViews.
/// Restored tabs do not allocate a WebView or WebKitWebProcess until first visited.
pub struct WebEngine {
    regular_session: NetworkSession,
    ephemeral_session: NetworkSession,
    shield: ShieldManager,
    views: HashMap<String, WebView>,
    ucms: HashMap<String, UserContentManager>,
    picker_active: Rc<RefCell<HashSet<String>>>,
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
            shield: ShieldManager::new(),
            views: HashMap::new(),
            ucms: HashMap::new(),
            picker_active: Rc::new(RefCell::new(HashSet::new())),
        }
    }

    pub fn get_view(&self, tab_id: &str) -> Option<&WebView> {
        self.views.get(tab_id)
    }

    pub fn remove_view(&mut self, tab_id: &str) {
        self.views.remove(tab_id);
        self.ucms.remove(tab_id);
        self.picker_active.borrow_mut().remove(tab_id);
    }

    /// Lazily creates a WebView for `tab_id` if one does not exist yet.
    /// Registers the `"curtain"` script message handler on its `UserContentManager`.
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
        ucm.register_script_message_handler("curtain", None);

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
        self.ucms.insert(tab_id.to_string(), ucm);
        (view, true)
    }

    /// Connects a callback for `"curtain"` element-picker messages on `tab_id`.
    pub fn connect_curtain_handler<F: Fn(String, String) + 'static>(
        &self,
        tab_id: &str,
        on_selector: F,
    ) {
        let Some(ucm) = self.ucms.get(tab_id) else {
            return;
        };
        let tid = tab_id.to_string();
        let active_set = self.picker_active.clone();
        ucm.connect_script_message_received(Some("curtain"), move |_ucm, value| {
            // Ignore unsolicited messages from pages when the Curtain picker isn't active.
            if !active_set.borrow_mut().remove(&tid) {
                return;
            }
            let selector = value.to_str().to_string();
            if crate::model::is_safe_css_selector(&selector) {
                on_selector(tid.clone(), selector);
            }
        });
    }

    /// Applies Shield (content blocker) and Curtain (hidden CSS selectors) rules for `url`
    /// onto `tab_id`'s `UserContentManager`.
    pub fn apply_site_rules(
        &self,
        tab_id: &str,
        url: &str,
        shield_cfg: &ShieldConfig,
        curtain_rules: &CurtainRules,
    ) {
        let Some(ucm) = self.ucms.get(tab_id) else {
            return;
        };
        let host = extract_host(url);
        let shield_enabled = host
            .as_deref()
            .map(|h| shield_cfg.is_active_for_host(h))
            .unwrap_or(shield_cfg.enabled);
        self.shield.apply_to(ucm, shield_enabled);

        let selectors = host
            .as_deref()
            .map(|h| curtain_rules.selectors_for_host(h))
            .unwrap_or(&[]);
        CurtainManager::apply_to(ucm, selectors);
    }

    /// Injects the interactive Curtain element picker into `tab_id`.
    pub fn start_curtain_picker(&self, tab_id: &str) {
        if let Some(view) = self.views.get(tab_id) {
            self.picker_active.borrow_mut().insert(tab_id.to_string());
            view.evaluate_javascript(
                CURTAIN_PICKER_JS,
                None,
                None,
                None::<&gtk4::gio::Cancellable>,
                |_| {},
            );
        }
    }

    /// Toggles Reader Mode on `tab_id`, respecting `is_dark`.
    pub fn toggle_reader_mode(&self, tab_id: &str, is_dark: bool) {
        if let Some(view) = self.views.get(tab_id) {
            let script = format!("{READER_EXTRACT_JS}\nwindow.__searchToggleReader({is_dark});");
            view.evaluate_javascript(
                &script,
                None,
                None,
                None::<&gtk4::gio::Cancellable>,
                |_| {},
            );
        }
    }
}
