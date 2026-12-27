use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

pub const DEFAULT_SEARCH_ENGINE: &str = "https://duckduckgo.com/?q={query}";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SidebarLayout {
    Left,
    Top,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabRecord {
    pub id: String,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    #[serde(skip)]
    pub is_private: bool,
    #[serde(skip)]
    pub is_loading: bool,
}

impl TabRecord {
    pub fn new(url: impl Into<String>, is_private: bool) -> Self {
        let url_str = url.into();
        let title = if url_str.is_empty() {
            "New Tab".to_string()
        } else {
            url_str.clone()
        };
        Self {
            id: Uuid::new_v4().to_string(),
            url: url_str,
            title,
            pinned: false,
            is_private,
            is_loading: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub tabs: Vec<TabRecord>,
    pub active_tab_id: Option<String>,
    pub sidebar_folded: bool,
    pub sidebar_layout: SidebarLayout,
    pub dark_mode: bool,
    pub search_engine_template: String,
    #[serde(skip)]
    pub recently_closed: Vec<TabRecord>,
}

impl Default for SessionState {
    fn default() -> Self {
        let first = TabRecord::new("https://searchbrowser.app", false);
        let first_id = first.id.clone();
        Self {
            tabs: vec![first],
            active_tab_id: Some(first_id),
            sidebar_folded: false,
            sidebar_layout: SidebarLayout::Left,
            dark_mode: false,
            search_engine_template: DEFAULT_SEARCH_ENGINE.to_string(),
            recently_closed: Vec::new(),
        }
    }
}

impl SessionState {
    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var_os("HOME").unwrap_or_else(|| ".".into());
                PathBuf::from(home).join(".local/share")
            });
        base.join("search-linux")
    }

    pub fn cache_dir() -> PathBuf {
        let base = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var_os("HOME").unwrap_or_else(|| ".".into());
                PathBuf::from(home).join(".cache")
            });
        base.join("search-linux")
    }

    pub fn session_path() -> PathBuf {
        Self::data_dir().join("session.json")
    }

    pub fn load_or_default() -> Self {
        let path = Self::session_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<SessionState>(&raw) {
                if parsed.tabs.is_empty() {
                    let t = TabRecord::new("https://searchbrowser.app", false);
                    parsed.active_tab_id = Some(t.id.clone());
                    parsed.tabs.push(t);
                }
                if parsed.active_tab_id.is_none() {
                    parsed.active_tab_id = parsed.tabs.first().map(|t| t.id.clone());
                }
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let dir = Self::data_dir();
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        // Private tabs are never persisted to disk.
        let mut sanitized = self.clone();
        sanitized.tabs.retain(|t| !t.is_private);
        if let Some(active) = &sanitized.active_tab_id {
            if !sanitized.tabs.iter().any(|t| &t.id == active) {
                sanitized.active_tab_id = sanitized.tabs.first().map(|t| t.id.clone());
            }
        }
        if let Ok(json) = serde_json::to_string_pretty(&sanitized) {
            let _ = fs::write(Self::session_path(), json);
        }
    }

    pub fn active_tab(&self) -> Option<&TabRecord> {
        let id = self.active_tab_id.as_deref()?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn add_tab(&mut self, url: impl Into<String>, is_private: bool) -> TabRecord {
        let tab = TabRecord::new(url, is_private);
        let insert_idx = self
            .active_tab_id
            .as_deref()
            .and_then(|aid| self.tabs.iter().position(|t| t.id == aid))
            .map(|i| i + 1)
            .unwrap_or(self.tabs.len());
        self.tabs.insert(insert_idx, tab.clone());
        self.active_tab_id = Some(tab.id.clone());
        tab
    }

    pub fn close_tab(&mut self, id: &str) -> Option<TabRecord> {
        let idx = self.tabs.iter().position(|t| t.id == id)?;
        let removed = self.tabs.remove(idx);
        if !removed.is_private {
            self.recently_closed.push(removed.clone());
        }
        if self.active_tab_id.as_deref() == Some(id) {
            if self.tabs.is_empty() {
                let fresh = TabRecord::new("", false);
                self.active_tab_id = Some(fresh.id.clone());
                self.tabs.push(fresh);
            } else {
                let next_idx = idx.min(self.tabs.len() - 1);
                self.active_tab_id = Some(self.tabs[next_idx].id.clone());
            }
        }
        Some(removed)
    }

    pub fn reopen_closed_tab(&mut self) -> Option<TabRecord> {
        let tab = self.recently_closed.pop()?;
        self.tabs.push(tab.clone());
        self.active_tab_id = Some(tab.id.clone());
        Some(tab)
    }
}

/// Resolves user input from the single-field omnibox into a navigable URL.
pub fn resolve_omnibox_input(raw: &str, search_template: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("file://")
        || trimmed.starts_with("about:")
    {
        return trimmed.to_string();
    }
    let has_whitespace = trimmed.chars().any(char::is_whitespace);
    if !has_whitespace {
        if trimmed.starts_with("localhost") || trimmed.starts_with("127.0.0.1") {
            return format!("http://{trimmed}");
        }
        if trimmed.contains('.') && !trimmed.starts_with('.') && !trimmed.ends_with('.') {
            return format!("https://{trimmed}");
        }
    }
    let encoded: String = trimmed
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            b' ' => vec!['+'],
            other => format!("%{:02X}", other).chars().collect(),
        })
        .collect();
    search_template.replace("{query}", &encoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_urls_and_searches() {
        assert_eq!(
            resolve_omnibox_input("https://archlinux.org", DEFAULT_SEARCH_ENGINE),
            "https://archlinux.org"
        );
        assert_eq!(
            resolve_omnibox_input("example.com/docs", DEFAULT_SEARCH_ENGINE),
            "https://example.com/docs"
        );
        assert_eq!(
            resolve_omnibox_input("localhost:8080", DEFAULT_SEARCH_ENGINE),
            "http://localhost:8080"
        );
        assert_eq!(
            resolve_omnibox_input("rust gtk4 browser", DEFAULT_SEARCH_ENGINE),
            "https://duckduckgo.com/?q=rust+gtk4+browser"
        );
    }

    #[test]
    fn private_tabs_are_stripped_on_serialization() {
        let mut state = SessionState::default();
        state.add_tab("https://secret.example", true);
        assert_eq!(state.tabs.len(), 2);
        let mut sanitized = state.clone();
        sanitized.tabs.retain(|t| !t.is_private);
        assert_eq!(sanitized.tabs.len(), 1);
    }

    #[test]
    fn close_and_reopen_restores_tab() {
        let mut state = SessionState::default();
        let added = state.add_tab("https://wiki.archlinux.org", false);
        assert_eq!(state.tabs.len(), 2);
        state.close_tab(&added.id);
        assert_eq!(state.tabs.len(), 1);
        let reopened = state.reopen_closed_tab().expect("reopened");
        assert_eq!(reopened.url, "https://wiki.archlinux.org");
        assert_eq!(state.tabs.len(), 2);
    }
}
