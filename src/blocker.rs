use crate::model::SessionState;
use gtk4::glib;
use gtk4::glib::clone::Downgrade;
use std::cell::RefCell;
use std::rc::Rc;
use webkit6::{
    UserContentFilter, UserContentFilterStore, UserContentInjectedFrames, UserContentManager,
    UserStyleLevel, UserStyleSheet,
};

pub const SHIELD_FILTER_ID: &str = "search-shield-v1";

/// Built-in WebKit Content Blocking JSON ruleset blocking common ad & tracker domains
/// and third-party ad requests.
/// Note: WebKitGTK's content-blocker regex engine does not support `|` disjunctions,
/// so each domain/path pattern is its own rule.
pub const BLOCKER_RULES_JSON: &str = r#"[
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?doubleclick\\.net/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?googlesyndication\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?googleadservices\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?google-analytics\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?googletagmanager\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?googletagservices\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?adnxs\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?criteo\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?criteo\\.net/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?taboola\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?outbrain\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?pubmatic\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?rubiconproject\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?openx\\.net/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?casalemedia\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?scorecardresearch\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?quantserve\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?amazon-adsystem\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?moatads\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?adsrvr\\.org/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?demdex\\.net/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?krxd\\.net/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?bluekai\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://connect\\.facebook\\.net/.*/fbevents\\.js", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?hotjar\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?mixpanel\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?segment\\.io/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?segment\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?amplitude\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?fullstory\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://[^/]+/ads/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://[^/]+/adserver/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://[^/]+/pagead/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://[^/]+/bannerads/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://[^/]+/popunder/", "load-type": ["third-party"] }, "action": { "type": "block" } }
]"#;

/// Manages compilation, caching, and per-WebView application of the built-in WebKit content blocker.
#[derive(Clone)]
pub struct ShieldManager {
    _store: UserContentFilterStore,
    filter: Rc<RefCell<Option<UserContentFilter>>>,
    pending_ucms: Rc<RefCell<Vec<glib::WeakRef<UserContentManager>>>>,
}

impl ShieldManager {
    pub fn new() -> Self {
        let filter_dir = SessionState::cache_dir().join("filters");
        let _ = std::fs::create_dir_all(&filter_dir);
        let store = UserContentFilterStore::new(&filter_dir.to_string_lossy());
        let filter: Rc<RefCell<Option<UserContentFilter>>> = Rc::new(RefCell::new(None));
        let pending_ucms: Rc<RefCell<Vec<glib::WeakRef<UserContentManager>>>> =
            Rc::new(RefCell::new(Vec::new()));

        let filter_clone = filter.clone();
        let pending_clone = pending_ucms.clone();
        let store_clone = store.clone();

        store.load(SHIELD_FILTER_ID, None::<&gtk4::gio::Cancellable>, move |res| {
            match res {
                Ok(loaded) => {
                    Self::install_compiled_filter(&filter_clone, &pending_clone, loaded);
                }
                Err(_) => {
                    let bytes = glib::Bytes::from_static(BLOCKER_RULES_JSON.as_bytes());
                    let filter_inner = filter_clone.clone();
                    let pending_inner = pending_clone.clone();
                    store_clone.save(
                        SHIELD_FILTER_ID,
                        &bytes,
                        None::<&gtk4::gio::Cancellable>,
                        move |save_res| {
                            if let Ok(compiled) = save_res {
                                Self::install_compiled_filter(
                                    &filter_inner,
                                    &pending_inner,
                                    compiled,
                                );
                            }
                        },
                    );
                }
            }
        });

        Self {
            _store: store,
            filter,
            pending_ucms,
        }
    }

    fn install_compiled_filter(
        slot: &Rc<RefCell<Option<UserContentFilter>>>,
        pending: &Rc<RefCell<Vec<glib::WeakRef<UserContentManager>>>>,
        compiled: UserContentFilter,
    ) {
        *slot.borrow_mut() = Some(compiled.clone());
        let queued = std::mem::take(&mut *pending.borrow_mut());
        for weak_ucm in queued {
            if let Some(ucm) = weak_ucm.upgrade() {
                ucm.add_filter(&compiled);
            }
        }
    }

    /// Enables or disables the Shield content filter on a specific `UserContentManager`.
    pub fn apply_to(&self, ucm: &UserContentManager, enabled: bool) {
        if enabled {
            if let Some(compiled) = self.filter.borrow().as_ref() {
                ucm.add_filter(compiled);
            } else {
                let mut pending = self.pending_ucms.borrow_mut();
                if !pending.iter().any(|w| w.upgrade().as_ref() == Some(ucm)) {
                    pending.push(Downgrade::downgrade(ucm));
                }
            }
        } else {
            ucm.remove_filter_by_id(SHIELD_FILTER_ID);
            if let Some(compiled) = self.filter.borrow().as_ref() {
                ucm.remove_filter(compiled);
            }
            self.pending_ucms
                .borrow_mut()
                .retain(|w| w.upgrade().as_ref() != Some(ucm));
        }
    }
}

/// Manages per-host CSS element hiding ("Curtain") stylesheets and the interactive element picker.
pub struct CurtainManager;

impl CurtainManager {
    pub fn build_stylesheet(selectors: &[String]) -> Option<UserStyleSheet> {
        let valid: Vec<&str> = selectors
            .iter()
            .map(|s| s.trim())
            .filter(|s| crate::model::is_safe_css_selector(s))
            .collect();
        if valid.is_empty() {
            return None;
        }
        let css = format!(
            "{} {{ display: none !important; visibility: hidden !important; }}",
            valid.join(", ")
        );
        Some(UserStyleSheet::new(
            &css,
            UserContentInjectedFrames::AllFrames,
            UserStyleLevel::User,
            &[],
            &[],
        ))
    }

    pub fn apply_to(ucm: &UserContentManager, selectors: &[String]) {
        ucm.remove_all_style_sheets();
        if let Some(sheet) = Self::build_stylesheet(selectors) {
            ucm.add_style_sheet(&sheet);
        }
    }
}

/// Injectable JS for Curtain element picker (`Ctrl+Shift+H`).
/// Highlights hovered DOM elements with an `#f97316` outline, intercepts the next click,
/// computes a clean CSS selector, posts it via `window.webkit.messageHandlers.curtain.postMessage(selector)`,
/// and cancels cleanly on Escape.
pub const CURTAIN_PICKER_JS: &str = r#"(function() {
  if (window.__searchCurtainCleanup) {
    window.__searchCurtainCleanup();
    return;
  }

  let hovered = null;
  let prevOutline = '';
  let prevOffset = '';

  function clearHighlight() {
    if (hovered) {
      hovered.style.outline = prevOutline;
      hovered.style.outlineOffset = prevOffset;
      hovered = null;
    }
  }

  function cssEscape(ident) {
    if (window.CSS && typeof window.CSS.escape === 'function') {
      return window.CSS.escape(ident);
    }
    return String(ident).replace(/[^a-zA-Z0-9_-]/g, '\\$&');
  }

  function isUnique(selector) {
    try {
      return document.querySelectorAll(selector).length === 1;
    } catch (_) {
      return false;
    }
  }

  function buildSelector(el) {
    if (!el || el.nodeType !== 1) return '';
    if (el.id) {
      const idSel = '#' + cssEscape(el.id);
      if (isUnique(idSel)) return idSel;
    }

    const parts = [];
    let cur = el;
    while (cur && cur.nodeType === 1 && cur !== document.documentElement) {
      let part = cur.tagName.toLowerCase();
      if (cur.id) {
        const idPart = '#' + cssEscape(cur.id);
        parts.unshift(idPart);
        const joined = parts.join(' > ');
        if (isUnique(joined)) return joined;
        break;
      }

      if (cur.classList && cur.classList.length > 0) {
        const classes = Array.from(cur.classList)
          .filter(c => c && !c.startsWith('__search'))
          .slice(0, 2)
          .map(cssEscape);
        if (classes.length > 0) {
          part += '.' + classes.join('.');
        }
      }

      if (cur.parentElement) {
        const siblings = Array.from(cur.parentElement.children)
          .filter(s => s.tagName === cur.tagName);
        if (siblings.length > 1) {
          const idx = siblings.indexOf(cur) + 1;
          part += ':nth-of-type(' + idx + ')';
        }
      }

      parts.unshift(part);
      const candidate = parts.join(' > ');
      if (isUnique(candidate)) return candidate;
      cur = cur.parentElement;
    }
    return parts.join(' > ');
  }

  function onMouseMove(e) {
    const target = e.target;
    if (!target || target === hovered || target === document.documentElement || target === document.body) {
      return;
    }
    clearHighlight();
    hovered = target;
    prevOutline = target.style.outline || '';
    prevOffset = target.style.outlineOffset || '';
    target.style.outline = '2px solid #f97316';
    target.style.outlineOffset = '1px';
  }

  function onClick(e) {
    e.preventDefault();
    e.stopPropagation();
    e.stopImmediatePropagation();
    const target = e.target;
    cleanup();
    const selector = buildSelector(target);
    if (selector && window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.curtain) {
      window.webkit.messageHandlers.curtain.postMessage(selector);
    }
  }

  function onKeyDown(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      cleanup();
    }
  }

  function cleanup() {
    clearHighlight();
    document.removeEventListener('mousemove', onMouseMove, true);
    document.removeEventListener('click', onClick, true);
    document.removeEventListener('keydown', onKeyDown, true);
    delete window.__searchCurtainCleanup;
  }

  window.__searchCurtainCleanup = cleanup;
  document.addEventListener('mousemove', onMouseMove, true);
  document.addEventListener('click', onClick, true);
  document.addEventListener('keydown', onKeyDown, true);
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocker_rules_json_is_valid_webkit_ruleset() {
        let parsed: serde_json::Value =
            serde_json::from_str(BLOCKER_RULES_JSON).expect("valid JSON ruleset");
        let arr = parsed.as_array().expect("top-level JSON array");
        assert!(!arr.is_empty());
        for rule in arr {
            let filter = rule
                .get("trigger")
                .and_then(|t| t.get("url-filter"))
                .and_then(|v| v.as_str())
                .expect("url-filter string");
            assert!(!filter.contains('|'), "WebKit content blocker rejects | disjunctions: {filter}");
            assert!(rule.get("action").and_then(|a| a.get("type")).is_some());
        }
    }
}
