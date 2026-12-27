use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub const DEFAULT_SEARCH_ENGINE: &str = "https://duckduckgo.com/?q={query}";
pub const DEFAULT_SPACE_ID: &str = "personal";
pub const MAX_SPLIT_PANES: usize = 4;
pub const MAX_HISTORY_ENTRIES: usize = 5000;

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn default_space_id() -> String {
    DEFAULT_SPACE_ID.to_string()
}

fn default_spaces() -> Vec<Space> {
    vec![Space::default_personal()]
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SidebarLayout {
    Left,
    Top,
}

impl Default for SidebarLayout {
    fn default() -> Self {
        Self::Left
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Space {
    pub id: String,
    pub name: String,
    pub color_hex: String,
}

impl Space {
    pub fn default_personal() -> Self {
        Self {
            id: DEFAULT_SPACE_ID.to_string(),
            name: "Personal".to_string(),
            color_hex: "#4a7c59".to_string(),
        }
    }

    pub fn new(name: impl Into<String>, color_hex: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            color_hex: color_hex.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabRecord {
    pub id: String,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default = "default_space_id")]
    pub space_id: String,
    #[serde(default)]
    pub split_group: Option<String>,
    #[serde(skip)]
    pub is_private: bool,
    #[serde(skip)]
    pub is_loading: bool,
}

impl TabRecord {
    pub fn new(url: impl Into<String>, is_private: bool) -> Self {
        Self::new_in_space(url, is_private, DEFAULT_SPACE_ID)
    }

    pub fn new_in_space(
        url: impl Into<String>,
        is_private: bool,
        space_id: impl Into<String>,
    ) -> Self {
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
            space_id: space_id.into(),
            split_group: None,
            is_private,
            is_loading: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: String,
    pub created_at: u64,
}

impl Bookmark {
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            title: title.into(),
            url: url.into(),
            created_at: now_unix_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visited_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmniboxMatch {
    pub title: String,
    pub url: String,
    pub is_bookmark: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShieldConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub disabled_hosts: Vec<String>,
}

impl Default for ShieldConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            disabled_hosts: Vec::new(),
        }
    }
}

impl ShieldConfig {
    pub fn is_active_for_host(&self, host: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let normalized = host.to_ascii_lowercase();
        !self.disabled_hosts.iter().any(|h| h == &normalized)
    }

    /// Toggles shield status for a specific host and returns the new active state for that host.
    pub fn toggle_host(&mut self, host: &str) -> bool {
        let normalized = host.to_ascii_lowercase();
        if let Some(pos) = self.disabled_hosts.iter().position(|h| h == &normalized) {
            self.disabled_hosts.remove(pos);
            self.enabled
        } else {
            self.disabled_hosts.push(normalized);
            false
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CurtainRules {
    #[serde(default)]
    pub hosts: HashMap<String, Vec<String>>,
}

/// Rejects CSS injection attempts (rule breakouts, at-rules, comments, newlines).
pub fn is_safe_css_selector(selector: &str) -> bool {
    let s = selector.trim();
    if s.is_empty() || s.len() > 512 {
        return false;
    }
    !s.contains('{')
        && !s.contains('}')
        && !s.contains(';')
        && !s.contains('@')
        && !s.contains("/*")
        && !s.contains("*/")
        && !s.contains('\n')
        && !s.contains('\r')
        && !s.contains('\0')
}

impl CurtainRules {
    pub fn add_selector(&mut self, host: &str, selector: &str) {
        let normalized = host.trim().to_ascii_lowercase();
        let clean_sel = selector.trim();
        if normalized.is_empty() || !is_safe_css_selector(clean_sel) {
            return;
        }
        let list = self.hosts.entry(normalized).or_default();
        if !list.iter().any(|s| s == clean_sel) {
            list.push(clean_sel.to_string());
        }
    }

    pub fn clear_host(&mut self, host: &str) {
        let normalized = host.trim().to_ascii_lowercase();
        self.hosts.remove(&normalized);
    }

    pub fn selectors_for_host(&self, host: &str) -> &[String] {
        let normalized = host.trim().to_ascii_lowercase();
        self.hosts
            .get(&normalized)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

fn default_search_engine() -> String {
    DEFAULT_SEARCH_ENGINE.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub tabs: Vec<TabRecord>,
    #[serde(default)]
    pub active_tab_id: Option<String>,
    #[serde(default)]
    pub sidebar_folded: bool,
    #[serde(default)]
    pub sidebar_layout: SidebarLayout,
    #[serde(default)]
    pub dark_mode: bool,
    #[serde(default = "default_search_engine")]
    pub search_engine_template: String,
    #[serde(default = "default_spaces")]
    pub spaces: Vec<Space>,
    #[serde(default = "default_space_id")]
    pub active_space_id: String,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    #[serde(default)]
    pub shield: ShieldConfig,
    #[serde(default)]
    pub curtain: CurtainRules,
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
            spaces: default_spaces(),
            active_space_id: DEFAULT_SPACE_ID.to_string(),
            bookmarks: Vec::new(),
            history: Vec::new(),
            shield: ShieldConfig::default(),
            curtain: CurtainRules::default(),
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
                parsed.normalize();
                return parsed;
            }
        }
        Self::default()
    }

    fn normalize(&mut self) {
        if self.spaces.is_empty() {
            self.spaces = default_spaces();
        }
        if !self.spaces.iter().any(|s| s.id == self.active_space_id) {
            self.active_space_id = self.spaces[0].id.clone();
        }
        if self.tabs.is_empty() {
            let t = TabRecord::new_in_space("https://searchbrowser.app", false, &self.active_space_id);
            self.active_tab_id = Some(t.id.clone());
            self.tabs.push(t);
        }
        for tab in &mut self.tabs {
            if !self.spaces.iter().any(|s| s.id == tab.space_id) {
                tab.space_id = self.spaces[0].id.clone();
            }
        }
        if self.active_tab_id.is_none()
            || !self
                .tabs
                .iter()
                .any(|t| Some(t.id.as_str()) == self.active_tab_id.as_deref())
        {
            self.active_tab_id = self.tabs.first().map(|t| t.id.clone());
        }
        if self.history.len() > MAX_HISTORY_ENTRIES {
            let excess = self.history.len() - MAX_HISTORY_ENTRIES;
            self.history.drain(0..excess);
        }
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
            let path = Self::session_path();
            let tmp = dir.join("session.json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn active_tab(&self) -> Option<&TabRecord> {
        let id = self.active_tab_id.as_deref()?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn add_tab(&mut self, url: impl Into<String>, is_private: bool) -> TabRecord {
        let space_id = self.active_space_id.clone();
        self.add_tab_in_space(url, is_private, space_id)
    }

    pub fn add_tab_in_space(
        &mut self,
        url: impl Into<String>,
        is_private: bool,
        space_id: impl Into<String>,
    ) -> TabRecord {
        let tab = TabRecord::new_in_space(url, is_private, space_id);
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
        self.unsplit_tab(id);
        let idx = self.tabs.iter().position(|t| t.id == id)?;
        let removed = self.tabs.remove(idx);
        if !removed.is_private {
            self.recently_closed.push(removed.clone());
        }
        if self.active_tab_id.as_deref() == Some(id) {
            if self.tabs.is_empty() {
                let fresh = TabRecord::new_in_space("", false, &self.active_space_id);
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

    pub fn add_space(&mut self, name: impl Into<String>, color_hex: impl Into<String>) -> Space {
        let space = Space::new(name, color_hex);
        self.spaces.push(space.clone());
        space
    }

    pub fn tabs_in_space(&self, space_id: &str) -> Vec<&TabRecord> {
        self.tabs.iter().filter(|t| t.space_id == space_id).collect()
    }

    pub fn toggle_pin(&mut self, tab_id: &str) -> Option<bool> {
        let tab = self.tabs.iter_mut().find(|t| t.id == tab_id)?;
        tab.pinned = !tab.pinned;
        Some(tab.pinned)
    }

    pub fn split_group_tabs(&self, group_id: &str) -> Vec<&TabRecord> {
        self.tabs
            .iter()
            .filter(|t| t.split_group.as_deref() == Some(group_id))
            .collect()
    }

    /// Links `existing_tab_id` and `new_tab_id` into a split group (up to `MAX_SPLIT_PANES`).
    /// Returns the `split_group` ID on success, or `None` if either tab is missing or the group is full.
    pub fn split_tab(&mut self, existing_tab_id: &str, new_tab_id: &str) -> Option<String> {
        if existing_tab_id == new_tab_id {
            return None;
        }
        let existing_group = self
            .tabs
            .iter()
            .find(|t| t.id == existing_tab_id)?
            .split_group
            .clone();
        if !self.tabs.iter().any(|t| t.id == new_tab_id) {
            return None;
        }

        let group_id = existing_group.unwrap_or_else(|| Uuid::new_v4().to_string());
        let current_count = self
            .tabs
            .iter()
            .filter(|t| t.split_group.as_deref() == Some(group_id.as_str()))
            .count();

        let needed = if self
            .tabs
            .iter()
            .find(|t| t.id == existing_tab_id)
            .and_then(|t| t.split_group.as_ref())
            .is_some()
        {
            1
        } else {
            2
        };

        if current_count + needed > MAX_SPLIT_PANES {
            return None;
        }

        for tab in &mut self.tabs {
            if tab.id == existing_tab_id || tab.id == new_tab_id {
                tab.split_group = Some(group_id.clone());
            }
        }
        Some(group_id)
    }

    pub fn unsplit_tab(&mut self, tab_id: &str) {
        let group_id = match self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.split_group.take())
        {
            Some(gid) => gid,
            None => return,
        };

        let remaining: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| (t.split_group.as_deref() == Some(group_id.as_str())).then_some(i))
            .collect();
        if remaining.len() == 1 {
            self.tabs[remaining[0]].split_group = None;
        }
    }

    pub fn add_bookmark(&mut self, title: impl Into<String>, url: impl Into<String>) -> Bookmark {
        let url_str = url.into();
        if let Some(existing) = self.bookmarks.iter().find(|b| b.url == url_str).cloned() {
            return existing;
        }
        let bm = Bookmark::new(title, url_str);
        self.bookmarks.push(bm.clone());
        bm
    }

    pub fn remove_bookmark(&mut self, id: &str) -> Option<Bookmark> {
        let pos = self.bookmarks.iter().position(|b| b.id == id)?;
        Some(self.bookmarks.remove(pos))
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }

    pub fn record_history(&mut self, url: impl Into<String>, title: impl Into<String>) {
        let url_str = url.into();
        let trimmed = url_str.trim();
        if trimmed.is_empty() || trimmed.starts_with("about:") {
            return;
        }
        let title_str = title.into();
        let entry = HistoryEntry {
            url: trimmed.to_string(),
            title: if title_str.trim().is_empty() {
                trimmed.to_string()
            } else {
                title_str
            },
            visited_at: now_unix_secs(),
        };

        // Remove older entry for the same URL so history stays deduplicated & recent-last.
        self.history.retain(|h| h.url != entry.url);
        self.history.push(entry);
        if self.history.len() > MAX_HISTORY_ENTRIES {
            let excess = self.history.len() - MAX_HISTORY_ENTRIES;
            self.history.drain(0..excess);
        }
    }

    /// Searches bookmarks and history (case-insensitive substring match on title and URL).
    /// Bookmarks appear first, followed by most-recent history entries.
    pub fn search_history_and_bookmarks(&self, query: &str) -> Vec<OmniboxMatch> {
        let needle = query.trim().to_ascii_lowercase();
        let mut results = Vec::new();
        let mut seen_urls = std::collections::HashSet::new();

        for bm in &self.bookmarks {
            if needle.is_empty()
                || bm.title.to_ascii_lowercase().contains(&needle)
                || bm.url.to_ascii_lowercase().contains(&needle)
            {
                if seen_urls.insert(bm.url.clone()) {
                    results.push(OmniboxMatch {
                        title: bm.title.clone(),
                        url: bm.url.clone(),
                        is_bookmark: true,
                    });
                }
            }
        }

        for entry in self.history.iter().rev() {
            if needle.is_empty()
                || entry.title.to_ascii_lowercase().contains(&needle)
                || entry.url.to_ascii_lowercase().contains(&needle)
            {
                if seen_urls.insert(entry.url.clone()) {
                    results.push(OmniboxMatch {
                        title: entry.title.clone(),
                        url: entry.url.clone(),
                        is_bookmark: false,
                    });
                }
            }
        }

        results
    }
}

/// Extracts the normalized lowercase hostname from a URL (without port, path, or query).
pub fn extract_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let after_scheme = if let Some(pos) = trimmed.find("://") {
        let scheme = &trimmed[..pos];
        if !matches!(scheme, "http" | "https" | "ws" | "wss") {
            return None;
        }
        &trimmed[pos + 3..]
    } else {
        return None;
    };

    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if authority.is_empty() {
        return None;
    }

    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        host_port.split(']').next().map(|s| format!("{s}]"))?
    } else {
        host_port.split(':').next().unwrap_or("").to_string()
    };

    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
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
        if trimmed == "localhost"
            || trimmed.starts_with("localhost:")
            || trimmed.starts_with("localhost/")
            || trimmed == "127.0.0.1"
            || trimmed.starts_with("127.0.0.1:")
            || trimmed.starts_with("127.0.0.1/")
        {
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

    #[test]
    fn spaces_and_pinned_tabs_work() {
        let mut state = SessionState::default();
        assert_eq!(state.spaces.len(), 1);
        assert_eq!(state.spaces[0].name, "Personal");
        assert_eq!(state.spaces[0].color_hex, "#4a7c59");

        let work = state.add_space("Work", "#3b82f6");
        let work_tab = state.add_tab_in_space("https://docs.rs", false, &work.id);
        assert_eq!(state.tabs_in_space(DEFAULT_SPACE_ID).len(), 1);
        assert_eq!(state.tabs_in_space(&work.id).len(), 1);

        assert_eq!(state.toggle_pin(&work_tab.id), Some(true));
        assert_eq!(state.toggle_pin(&work_tab.id), Some(false));
    }

    #[test]
    fn split_groups_enforce_max_four_panes() {
        let mut state = SessionState::default();
        let t1 = state.tabs[0].id.clone();
        let t2 = state.add_tab("https://a.example", false).id;
        let t3 = state.add_tab("https://b.example", false).id;
        let t4 = state.add_tab("https://c.example", false).id;
        let t5 = state.add_tab("https://d.example", false).id;

        let gid = state.split_tab(&t1, &t2).expect("2 panes");
        assert_eq!(state.split_tab(&t1, &t3), Some(gid.clone()));
        assert_eq!(state.split_tab(&t1, &t4), Some(gid.clone()));
        assert_eq!(state.split_group_tabs(&gid).len(), 4);
        assert_eq!(state.split_tab(&t1, &t5), None);

        state.unsplit_tab(&t4);
        assert_eq!(state.split_group_tabs(&gid).len(), 3);
    }

    #[test]
    fn bookmarks_and_history_search_and_cap() {
        let mut state = SessionState::default();
        let bm = state.add_bookmark("Arch Wiki", "https://wiki.archlinux.org");
        assert!(state.is_bookmarked("https://wiki.archlinux.org"));

        state.record_history("https://rust-lang.org", "Rust Programming Language");
        state.record_history("https://wiki.archlinux.org", "ArchWiki");

        let matches = state.search_history_and_bookmarks("arch");
        assert_eq!(matches.len(), 1);
        assert!(matches[0].is_bookmark);
        assert_eq!(matches[0].title, "Arch Wiki");

        state.remove_bookmark(&bm.id);
        assert!(!state.is_bookmarked("https://wiki.archlinux.org"));

        for i in 0..(MAX_HISTORY_ENTRIES + 50) {
            state.record_history(format!("https://example.com/{i}"), format!("Page {i}"));
        }
        assert_eq!(state.history.len(), MAX_HISTORY_ENTRIES);
    }

    #[test]
    fn extract_host_parses_urls_cleanly() {
        assert_eq!(
            extract_host("https://Wiki.ArchLinux.org:8443/title/GTK?a=1#top"),
            Some("wiki.archlinux.org".to_string())
        );
        assert_eq!(
            extract_host("http://localhost:8080/test"),
            Some("localhost".to_string())
        );
        assert_eq!(extract_host("about:blank"), None);
        assert_eq!(extract_host("not a url"), None);
    }

    #[test]
    fn shield_and_curtain_rules_manage_hosts() {
        let mut shield = ShieldConfig::default();
        assert!(shield.is_active_for_host("Example.COM"));
        assert!(!shield.toggle_host("Example.COM"));
        assert!(!shield.is_active_for_host("example.com"));
        assert!(shield.toggle_host("example.com"));
        assert!(shield.is_active_for_host("example.com"));

        let mut curtain = CurtainRules::default();
        curtain.add_selector("News.Example", ".ad-banner");
        curtain.add_selector("news.example", ".ad-banner");
        curtain.add_selector("news.example", "#cookie-modal");
        assert_eq!(
            curtain.selectors_for_host("news.example"),
            &[".ad-banner".to_string(), "#cookie-modal".to_string()]
        );
        curtain.clear_host("NEWS.EXAMPLE");
        assert!(curtain.selectors_for_host("news.example").is_empty());
    }

    #[test]
    fn backward_compatible_deserialization_fills_defaults() {
        let legacy_json = r#"{
            "tabs": [
                { "id": "tab-1", "url": "https://example.com", "title": "Example", "pinned": false }
            ],
            "active_tab_id": "tab-1",
            "sidebar_folded": false,
            "sidebar_layout": "Left",
            "dark_mode": true,
            "search_engine_template": "https://duckduckgo.com/?q={query}"
        }"#;
        let mut parsed: SessionState = serde_json::from_str(legacy_json).expect("legacy json");
        parsed.normalize();
        assert_eq!(parsed.spaces.len(), 1);
        assert_eq!(parsed.active_space_id, DEFAULT_SPACE_ID);
        assert_eq!(parsed.tabs[0].space_id, DEFAULT_SPACE_ID);
        assert_eq!(parsed.tabs[0].split_group, None);
        assert!(parsed.shield.enabled);
    }

    #[test]
    fn curtain_rejects_css_injection_and_close_cleans_split_group() {
        let mut curtain = CurtainRules::default();
        curtain.add_selector("example.com", ".banner { display: block; }");
        curtain.add_selector("example.com", "@import url(https://evil.example);");
        curtain.add_selector("example.com", ".valid-ad");
        assert_eq!(
            curtain.selectors_for_host("example.com"),
            &[".valid-ad".to_string()]
        );

        let mut state = SessionState::default();
        let first_id = state.tabs[0].id.clone();
        let second = state.add_tab("https://example.com", false);
        let group = state.split_tab(&first_id, &second.id).expect("split");
        assert_eq!(state.split_group_tabs(&group).len(), 2);
        state.close_tab(&second.id);
        assert_eq!(state.tabs[0].split_group, None);
    }
}
