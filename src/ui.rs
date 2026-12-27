use crate::model::{resolve_omnibox_input, SessionState, SidebarLayout};
use crate::webview::WebEngine;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Entry, Label, ListView,
    Orientation, ProgressBar, ScrolledWindow, SignalListItemFactory, SingleSelection, Stack,
    StringObject,
};
use std::cell::RefCell;
use std::rc::Rc;
use webkit6::prelude::*;
use webkit6::{NavigationAction, WebView};

#[derive(Clone)]
pub struct AppController {
    pub state: Rc<RefCell<SessionState>>,
    pub engine: Rc<RefCell<WebEngine>>,
    pub window: ApplicationWindow,
    pub root_box: GtkBox,
    pub sidebar_box: GtkBox,
    pub omnibox: Entry,
    pub progress_bar: ProgressBar,
    pub tab_store: gio::ListStore,
    pub tab_selection: SingleSelection,
    pub web_stack: Stack,
    pub find_bar: GtkBox,
    pub find_entry: Entry,
    pub back_btn: Button,
    pub forward_btn: Button,
    pub reload_btn: Button,
}

impl AppController {
    pub fn build(app: &Application) -> Self {
        let provider = CssProvider::new();
        provider.load_from_string(include_str!("style.css"));
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let state = Rc::new(RefCell::new(SessionState::load_or_default()));
        let engine = Rc::new(RefCell::new(WebEngine::new()));

        let window = ApplicationWindow::builder()
            .application(app)
            .title("Search")
            .default_width(1240)
            .default_height(820)
            .build();
        window.add_css_class("search-window");

        let root_box = GtkBox::new(Orientation::Horizontal, 0);
        let sidebar_box = GtkBox::new(Orientation::Vertical, 6);
        sidebar_box.add_css_class("sidebar");
        sidebar_box.set_size_request(248, -1);

        // Top navigation controls
        let nav_row = GtkBox::new(Orientation::Horizontal, 2);
        let back_btn = Button::with_label("←");
        back_btn.add_css_class("nav-btn");
        back_btn.set_tooltip_text(Some("Back (Ctrl+[)"));

        let forward_btn = Button::with_label("→");
        forward_btn.add_css_class("nav-btn");
        forward_btn.set_tooltip_text(Some("Forward (Ctrl+])"));

        let reload_btn = Button::with_label("↻");
        reload_btn.add_css_class("nav-btn");
        reload_btn.set_tooltip_text(Some("Reload (Ctrl+R)"));

        let new_tab_btn = Button::with_label("+");
        new_tab_btn.add_css_class("nav-btn");
        new_tab_btn.set_tooltip_text(Some("New Tab (Ctrl+T)"));

        let private_btn = Button::with_label("🕶");
        private_btn.add_css_class("nav-btn");
        private_btn.set_tooltip_text(Some("New Private Tab (Ctrl+Shift+N)"));

        let theme_btn = Button::with_label("◐");
        theme_btn.add_css_class("nav-btn");
        theme_btn.set_tooltip_text(Some("Toggle Dark Mode (Ctrl+Shift+D)"));

        let fold_btn = Button::with_label("◧");
        fold_btn.add_css_class("nav-btn");
        fold_btn.set_tooltip_text(Some("Toggle Sidebar (Ctrl+S)"));

        nav_row.append(&back_btn);
        nav_row.append(&forward_btn);
        nav_row.append(&reload_btn);
        nav_row.append(&new_tab_btn);
        nav_row.append(&private_btn);
        nav_row.append(&theme_btn);
        nav_row.append(&fold_btn);

        let omnibox = Entry::new();
        omnibox.set_placeholder_text(Some("Search or enter address…"));
        omnibox.add_css_class("omnibox");

        let progress_bar = ProgressBar::new();
        progress_bar.add_css_class("load-bar");
        progress_bar.set_visible(false);

        // Virtualized tab list (GtkListView) for O(1) rendering at 400+ tabs
        let tab_store = gio::ListStore::new::<StringObject>();
        let tab_selection = SingleSelection::new(Some(tab_store.clone()));
        tab_selection.set_autoselect(false);

        let factory = SignalListItemFactory::new();
        let tab_list = ListView::new(Some(tab_selection.clone()), Some(factory.clone()));
        tab_list.set_vexpand(true);

        let tab_scroller = ScrolledWindow::new();
        tab_scroller.set_vexpand(true);
        tab_scroller.set_child(Some(&tab_list));

        sidebar_box.append(&nav_row);
        sidebar_box.append(&omnibox);
        sidebar_box.append(&progress_bar);
        sidebar_box.append(&tab_scroller);

        // Content stage
        let stage_box = GtkBox::new(Orientation::Vertical, 0);
        stage_box.set_hexpand(true);
        stage_box.set_vexpand(true);
        stage_box.add_css_class("web-stage");

        let web_stack = Stack::new();
        web_stack.set_hexpand(true);
        web_stack.set_vexpand(true);

        let empty_page = GtkBox::new(Orientation::Vertical, 8);
        empty_page.set_valign(gtk4::Align::Center);
        empty_page.set_halign(gtk4::Align::Center);
        let empty_label = Label::new(Some("Search"));
        empty_label.set_opacity(0.35);
        empty_page.append(&empty_label);
        web_stack.add_named(&empty_page, Some("empty"));

        // Find bar (Ctrl+F)
        let find_bar = GtkBox::new(Orientation::Horizontal, 6);
        find_bar.add_css_class("find-bar");
        find_bar.set_visible(false);
        let find_entry = Entry::new();
        find_entry.set_placeholder_text(Some("Find in page…"));
        find_entry.set_hexpand(true);
        let find_prev = Button::with_label("↑");
        find_prev.add_css_class("nav-btn");
        let find_next = Button::with_label("↓");
        find_next.add_css_class("nav-btn");
        let find_close = Button::with_label("×");
        find_close.add_css_class("nav-btn");
        find_bar.append(&find_entry);
        find_bar.append(&find_prev);
        find_bar.append(&find_next);
        find_bar.append(&find_close);

        stage_box.append(&web_stack);
        stage_box.append(&find_bar);

        root_box.append(&sidebar_box);
        root_box.append(&stage_box);
        window.set_child(Some(&root_box));

        let ctrl = Self {
            state,
            engine,
            window,
            root_box,
            sidebar_box,
            omnibox,
            progress_bar,
            tab_store,
            tab_selection,
            web_stack,
            find_bar,
            find_entry,
            back_btn,
            forward_btn,
            reload_btn,
        };

        ctrl.setup_list_factory(&factory);
        ctrl.wire_signals(
            &new_tab_btn,
            &private_btn,
            &theme_btn,
            &fold_btn,
            &find_prev,
            &find_next,
            &find_close,
        );
        ctrl.setup_shortcuts(app);
        ctrl.apply_theme_and_layout();
        ctrl.sync_tab_list();
        ctrl.activate_current_tab();
        ctrl
    }

    fn setup_list_factory(&self, factory: &SignalListItemFactory) {
        let state = self.state.clone();
        let ctrl_clone = self.clone();
        factory.connect_setup(move |_, item| {
            let list_item = item.downcast_ref::<gtk4::ListItem>().unwrap();
            let row = GtkBox::new(Orientation::Horizontal, 6);
            row.add_css_class("tab-row");

            let label = Label::new(None);
            label.set_hexpand(true);
            label.set_xalign(0.0);
            label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            label.add_css_class("tab-title");

            let close_btn = Button::with_label("×");
            close_btn.add_css_class("tab-close");

            row.append(&label);
            row.append(&close_btn);
            list_item.set_child(Some(&row));
        });

        let ctrl_bind = ctrl_clone;
        factory.connect_bind(move |_, item| {
            let list_item = item.downcast_ref::<gtk4::ListItem>().unwrap();
            let Some(obj) = list_item.item().and_downcast::<StringObject>() else {
                return;
            };
            let tab_id = obj.string().to_string();
            let Some(row) = list_item.child().and_downcast::<GtkBox>() else {
                return;
            };
            let Some(label) = row.first_child().and_downcast::<Label>() else {
                return;
            };
            let Some(close_btn) = label.next_sibling().and_downcast::<Button>() else {
                return;
            };

            let st = state.borrow();
            let is_active = st.active_tab_id.as_deref() == Some(tab_id.as_str());
            if let Some(tab) = st.tabs.iter().find(|t| t.id == tab_id) {
                let prefix = if tab.is_private { "🕶 " } else { "" };
                let title = if tab.title.is_empty() {
                    "New Tab"
                } else {
                    tab.title.as_str()
                };
                label.set_text(&format!("{prefix}{title}"));
                if tab.is_private {
                    row.add_css_class("private");
                } else {
                    row.remove_css_class("private");
                }
            }
            if is_active {
                row.add_css_class("active");
            } else {
                row.remove_css_class("active");
            }
            drop(st);

            let c = ctrl_bind.clone();
            let id_for_close = tab_id.clone();
            close_btn.connect_clicked(move |_| {
                c.close_tab_by_id(&id_for_close);
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn wire_signals(
        &self,
        new_tab_btn: &Button,
        private_btn: &Button,
        theme_btn: &Button,
        fold_btn: &Button,
        find_prev: &Button,
        find_next: &Button,
        find_close: &Button,
    ) {
        let c = self.clone();
        self.tab_selection.connect_selected_notify(move |sel| {
            let idx = sel.selected();
            if idx == gtk4::INVALID_LIST_POSITION {
                return;
            }
            if let Some(obj) = sel.model().and_then(|m| m.item(idx)).and_downcast::<StringObject>() {
                let id = obj.string().to_string();
                if c.state.borrow().active_tab_id.as_deref() != Some(id.as_str()) {
                    c.state.borrow_mut().active_tab_id = Some(id);
                    c.activate_current_tab();
                    c.sync_tab_list();
                }
            }
        });

        let c = self.clone();
        self.omnibox.connect_activate(move |entry| {
            let raw = entry.text().to_string();
            c.navigate_current_tab(&raw);
        });

        let c = self.clone();
        self.back_btn.connect_clicked(move |_| c.go_back());

        let c = self.clone();
        self.forward_btn.connect_clicked(move |_| c.go_forward());

        let c = self.clone();
        self.reload_btn.connect_clicked(move |_| c.reload_or_stop());

        let c = self.clone();
        new_tab_btn.connect_clicked(move |_| c.open_new_tab("", false));

        let c = self.clone();
        private_btn.connect_clicked(move |_| c.open_new_tab("", true));

        let c = self.clone();
        theme_btn.connect_clicked(move |_| c.toggle_dark_mode());

        let c = self.clone();
        fold_btn.connect_clicked(move |_| c.toggle_sidebar_fold());

        let c = self.clone();
        self.find_entry.connect_changed(move |e| {
            c.run_find(&e.text(), true);
        });

        let c = self.clone();
        self.find_entry.connect_activate(move |e| {
            c.run_find(&e.text(), true);
        });

        let c = self.clone();
        find_next.connect_clicked(move |_| {
            let text = c.find_entry.text().to_string();
            c.run_find(&text, true);
        });

        let c = self.clone();
        find_prev.connect_clicked(move |_| {
            let text = c.find_entry.text().to_string();
            c.run_find(&text, false);
        });

        let c = self.clone();
        find_close.connect_clicked(move |_| c.close_find_bar());

        let c = self.clone();
        self.window.connect_close_request(move |_| {
            c.state.borrow().save();
            glib::Propagation::Proceed
        });
    }

    fn setup_shortcuts(&self, app: &Application) {
        let add = |name: &str, accel: &str, cb: Box<dyn Fn()>| {
            let action = gio::SimpleAction::new(name, None);
            action.connect_activate(move |_, _| cb());
            app.add_action(&action);
            app.set_accels_for_action(&format!("app.{name}"), &[accel]);
        };

        let c = self.clone();
        add("focus-omnibox", "<Primary>l", Box::new(move || {
            if c.state.borrow().sidebar_folded {
                c.toggle_sidebar_fold();
            }
            c.omnibox.grab_focus();
            c.omnibox.select_region(0, -1);
        }));

        let c = self.clone();
        add("new-tab", "<Primary>t", Box::new(move || {
            c.open_new_tab("", false);
            c.omnibox.grab_focus();
        }));

        let c = self.clone();
        add("new-private-tab", "<Primary><Shift>n", Box::new(move || {
            c.open_new_tab("", true);
            c.omnibox.grab_focus();
        }));

        let c = self.clone();
        add("close-tab", "<Primary>w", Box::new(move || {
            let active = c.state.borrow().active_tab_id.clone();
            if let Some(id) = active {
                c.close_tab_by_id(&id);
            }
        }));

        let c = self.clone();
        add("reopen-tab", "<Primary><Shift>t", Box::new(move || {
            if let Some(restored) = c.state.borrow_mut().reopen_closed_tab() {
                let _ = restored;
                c.sync_tab_list();
                c.activate_current_tab();
            }
        }));

        let c = self.clone();
        add("reload", "<Primary>r", Box::new(move || c.reload_or_stop()));

        let c = self.clone();
        add("back", "<Primary>bracketleft", Box::new(move || c.go_back()));

        let c = self.clone();
        add("forward", "<Primary>bracketright", Box::new(move || c.go_forward()));

        let c = self.clone();
        add("toggle-sidebar", "<Primary>s", Box::new(move || c.toggle_sidebar_fold()));

        let c = self.clone();
        add("toggle-layout", "<Primary><Shift>s", Box::new(move || c.toggle_sidebar_layout()));

        let c = self.clone();
        add("toggle-dark", "<Primary><Shift>d", Box::new(move || c.toggle_dark_mode()));

        let c = self.clone();
        add("find", "<Primary>f", Box::new(move || {
            c.find_bar.set_visible(true);
            c.find_entry.grab_focus();
        }));

        for i in 1..=9 {
            let c = self.clone();
            let idx = i - 1;
            add(&format!("jump-tab-{i}"), &format!("<Primary>{i}"), Box::new(move || {
                let target = c.state.borrow().tabs.get(idx).map(|t| t.id.clone());
                if let Some(id) = target {
                    c.state.borrow_mut().active_tab_id = Some(id);
                    c.activate_current_tab();
                    c.sync_tab_list();
                }
            }));
        }
    }

    pub fn sync_tab_list(&self) {
        let st = self.state.borrow();
        let active_id = st.active_tab_id.clone();
        let ids: Vec<StringObject> = st.tabs.iter().map(|t| StringObject::new(&t.id)).collect();
        let active_pos = active_id
            .as_deref()
            .and_then(|aid| st.tabs.iter().position(|t| t.id == aid))
            .map(|p| p as u32);
        drop(st);

        self.tab_store.splice(0, self.tab_store.n_items(), &ids);
        if let Some(pos) = active_pos {
            self.tab_selection.set_selected(pos);
        }
    }

    pub fn activate_current_tab(&self) {
        let active = self.state.borrow().active_tab().cloned();
        let Some(tab) = active else {
            self.web_stack.set_visible_child_name("empty");
            return;
        };

        self.omnibox.set_text(&tab.url);

        if tab.url.is_empty() && self.engine.borrow().get_view(&tab.id).is_none() {
            self.web_stack.set_visible_child_name("empty");
            self.update_nav_buttons(None);
            return;
        }

        let (view, created) = self.engine.borrow_mut().ensure_view(&tab.id, tab.is_private);
        if created {
            self.web_stack.add_named(&view, Some(&tab.id));
            self.wire_webview_signals(&tab.id, &view);
            if !tab.url.is_empty() {
                view.load_uri(&tab.url);
            }
        }
        self.web_stack.set_visible_child_name(&tab.id);
        self.update_nav_buttons(Some(&view));
    }

    fn wire_webview_signals(&self, tab_id: &str, view: &WebView) {
        let c = self.clone();
        let id = tab_id.to_string();
        view.connect_title_notify(move |v| {
            let title = v.title().map(|s| s.to_string()).unwrap_or_default();
            if let Some(t) = c.state.borrow_mut().tabs.iter_mut().find(|t| t.id == id) {
                t.title = title;
            }
            c.sync_tab_list();
        });

        let c = self.clone();
        let id = tab_id.to_string();
        view.connect_uri_notify(move |v| {
            let uri = v.uri().map(|s| s.to_string()).unwrap_or_default();
            let is_active = c.state.borrow().active_tab_id.as_deref() == Some(id.as_str());
            if let Some(t) = c.state.borrow_mut().tabs.iter_mut().find(|t| t.id == id) {
                t.url = uri.clone();
            }
            if is_active && !c.omnibox.has_focus() {
                c.omnibox.set_text(&uri);
            }
            c.update_nav_buttons(Some(v));
        });

        let c = self.clone();
        let id = tab_id.to_string();
        view.connect_is_loading_notify(move |v| {
            let loading = v.is_loading();
            let is_active = c.state.borrow().active_tab_id.as_deref() == Some(id.as_str());
            if let Some(t) = c.state.borrow_mut().tabs.iter_mut().find(|t| t.id == id) {
                t.is_loading = loading;
            }
            if is_active {
                c.progress_bar.set_visible(loading);
                c.update_nav_buttons(Some(v));
            }
        });

        let c = self.clone();
        let id = tab_id.to_string();
        view.connect_estimated_load_progress_notify(move |v| {
            let prog = v.estimated_load_progress();
            let is_active = c.state.borrow().active_tab_id.as_deref() == Some(id.as_str());
            if is_active {
                c.progress_bar.set_fraction(prog);
            }
        });

        let c = self.clone();
        let is_priv = self
            .state
            .borrow()
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.is_private)
            .unwrap_or(false);
        view.connect_create(move |_, action: &NavigationAction| {
            let action_mut = action.clone();
            if let Some(req) = action_mut.request() {
                if let Some(uri) = req.uri() {
                    c.open_new_tab(uri.as_str(), is_priv);
                }
            }
            None::<gtk4::Widget>
        });
    }

    fn update_nav_buttons(&self, view: Option<&WebView>) {
        if let Some(v) = view {
            self.back_btn.set_sensitive(v.can_go_back());
            self.forward_btn.set_sensitive(v.can_go_forward());
            self.reload_btn.set_label(if v.is_loading() { "✕" } else { "↻" });
        } else {
            self.back_btn.set_sensitive(false);
            self.forward_btn.set_sensitive(false);
            self.reload_btn.set_label("↻");
        }
    }

    pub fn navigate_current_tab(&self, raw: &str) {
        let template = self.state.borrow().search_engine_template.clone();
        let target = resolve_omnibox_input(raw, &template);
        if target.is_empty() {
            return;
        }
        let active = self.state.borrow().active_tab().cloned();
        if let Some(tab) = active {
            if let Some(t) = self.state.borrow_mut().tabs.iter_mut().find(|t| t.id == tab.id) {
                t.url = target.clone();
            }
            let (view, created) = self.engine.borrow_mut().ensure_view(&tab.id, tab.is_private);
            if created {
                self.web_stack.add_named(&view, Some(&tab.id));
                self.wire_webview_signals(&tab.id, &view);
            }
            view.load_uri(&target);
            self.web_stack.set_visible_child_name(&tab.id);
            view.grab_focus();
            self.state.borrow().save();
        }
    }

    pub fn open_new_tab(&self, url: &str, is_private: bool) {
        self.state.borrow_mut().add_tab(url, is_private);
        self.sync_tab_list();
        self.activate_current_tab();
        self.state.borrow().save();
    }

    pub fn close_tab_by_id(&self, id: &str) {
        if let Some(v) = self.engine.borrow().get_view(id).cloned() {
            self.web_stack.remove(&v);
        }
        self.engine.borrow_mut().remove_view(id);
        self.state.borrow_mut().close_tab(id);
        self.sync_tab_list();
        self.activate_current_tab();
        self.state.borrow().save();
    }

    fn current_webview(&self) -> Option<WebView> {
        let id = self.state.borrow().active_tab_id.clone()?;
        self.engine.borrow().get_view(&id).cloned()
    }

    fn go_back(&self) {
        if let Some(v) = self.current_webview() {
            if v.can_go_back() {
                v.go_back();
            }
        }
    }

    fn go_forward(&self) {
        if let Some(v) = self.current_webview() {
            if v.can_go_forward() {
                v.go_forward();
            }
        }
    }

    fn reload_or_stop(&self) {
        if let Some(v) = self.current_webview() {
            if v.is_loading() {
                v.stop_loading();
            } else {
                v.reload();
            }
        }
    }

    fn run_find(&self, query: &str, forward: bool) {
        let Some(v) = self.current_webview() else {
            return;
        };
        let Some(fc) = v.find_controller() else {
            return;
        };
        if query.is_empty() {
            fc.search_finish();
            return;
        }
        let mut opts = webkit6::FindOptions::CASE_INSENSITIVE | webkit6::FindOptions::WRAP_AROUND;
        if !forward {
            opts |= webkit6::FindOptions::BACKWARDS;
        }
        fc.search(query, opts.bits(), 512);
    }

    fn close_find_bar(&self) {
        self.find_bar.set_visible(false);
        if let Some(v) = self.current_webview() {
            if let Some(fc) = v.find_controller() {
                fc.search_finish();
            }
            v.grab_focus();
        }
    }

    fn toggle_sidebar_fold(&self) {
        let folded = {
            let mut st = self.state.borrow_mut();
            st.sidebar_folded = !st.sidebar_folded;
            st.sidebar_folded
        };
        self.sidebar_box.set_visible(!folded);
        self.state.borrow().save();
    }

    fn toggle_sidebar_layout(&self) {
        {
            let mut st = self.state.borrow_mut();
            st.sidebar_layout = match st.sidebar_layout {
                SidebarLayout::Left => SidebarLayout::Top,
                SidebarLayout::Top => SidebarLayout::Left,
            };
        }
        self.apply_theme_and_layout();
        self.state.borrow().save();
    }

    fn toggle_dark_mode(&self) {
        {
            let mut st = self.state.borrow_mut();
            st.dark_mode = !st.dark_mode;
        }
        self.apply_theme_and_layout();
        self.state.borrow().save();
    }

    fn apply_theme_and_layout(&self) {
        let st = self.state.borrow();
        if st.dark_mode {
            self.window.add_css_class("dark");
        } else {
            self.window.remove_css_class("dark");
        }
        self.sidebar_box.set_visible(!st.sidebar_folded);
        match st.sidebar_layout {
            SidebarLayout::Left => {
                self.root_box.set_orientation(Orientation::Horizontal);
                self.sidebar_box.set_size_request(248, -1);
                self.sidebar_box.remove_css_class("top-strip");
                self.sidebar_box.add_css_class("sidebar");
            }
            SidebarLayout::Top => {
                self.root_box.set_orientation(Orientation::Vertical);
                self.sidebar_box.set_size_request(-1, 140);
                self.sidebar_box.remove_css_class("sidebar");
                self.sidebar_box.add_css_class("top-strip");
            }
        }
    }
}
