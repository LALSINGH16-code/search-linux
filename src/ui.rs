use crate::model::{extract_host, resolve_omnibox_input, SessionState, SidebarLayout};
use crate::webview::WebEngine;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Entry, FlowBox,
    GestureClick, Label, ListView, Orientation, Overflow, Overlay, Paned, ProgressBar,
    ScrolledWindow, SelectionMode, SignalListItemFactory, SingleSelection, StringObject,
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
    pub stage_container: GtkBox,
    pub web_card: GtkBox,
    pub empty_page: GtkBox,
    pub omnibox: Entry,
    pub shield_btn: Button,
    pub curtain_btn: Button,
    pub bookmark_btn: Button,
    pub progress_bar: ProgressBar,
    pub pin_grid: FlowBox,
    pub tab_store: gio::ListStore,
    pub tab_selection: SingleSelection,
    pub spaces_bar: GtkBox,
    pub find_bar: GtkBox,
    pub find_entry: Entry,
    pub command_backdrop: GtkBox,
    pub command_entry: Entry,
    pub command_store: gio::ListStore,
    pub command_selection: SingleSelection,
    pub command_actions: Rc<RefCell<Vec<CommandItem>>>,
    pub back_btn: Button,
    pub forward_btn: Button,
    pub reload_btn: Button,
}

#[derive(Clone)]
pub enum CommandAction {
    SwitchTab(String),
    Navigate(String),
    ToggleDark,
    ToggleReader,
    StartCurtain,
    ClearCurtain,
    SplitNewPane,
    UnsplitActive,
    TogglePin,
    NewPrivateTab,
    ToggleSidebarLayout,
}

#[derive(Clone)]
pub struct CommandItem {
    pub title: String,
    pub subtitle: String,
    pub shortcut: String,
    pub action: CommandAction,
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
            .default_width(1280)
            .default_height(840)
            .build();
        window.add_css_class("search-window");

        let root_overlay = Overlay::new();
        let root_box = GtkBox::new(Orientation::Horizontal, 0);

        // Sidebar
        let sidebar_box = GtkBox::new(Orientation::Vertical, 4);
        sidebar_box.add_css_class("sidebar");
        sidebar_box.set_size_request(244, -1);

        let sidebar_header = GtkBox::new(Orientation::Vertical, 6);
        sidebar_header.add_css_class("sidebar-header");

        let nav_row = GtkBox::new(Orientation::Horizontal, 2);
        let back_btn = Button::from_icon_name("go-previous-symbolic");
        back_btn.add_css_class("nav-btn");
        back_btn.set_tooltip_text(Some("Back (Ctrl+[)"));

        let forward_btn = Button::from_icon_name("go-next-symbolic");
        forward_btn.add_css_class("nav-btn");
        forward_btn.set_tooltip_text(Some("Forward (Ctrl+])"));

        let reload_btn = Button::from_icon_name("view-refresh-symbolic");
        reload_btn.add_css_class("nav-btn");
        reload_btn.set_tooltip_text(Some("Reload (Ctrl+R)"));

        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);

        let split_btn = Button::from_icon_name("view-dual-symbolic");
        split_btn.add_css_class("nav-btn");
        split_btn.set_tooltip_text(Some("Split View (Alt+Ctrl+N)"));

        let reader_btn = Button::from_icon_name("accessories-text-editor-symbolic");
        reader_btn.add_css_class("nav-btn");
        reader_btn.set_tooltip_text(Some("Reading Mode (Ctrl+Shift+R)"));

        let curtain_pick_btn = Button::from_icon_name("edit-clear-symbolic");
        curtain_pick_btn.add_css_class("nav-btn");
        curtain_pick_btn.set_tooltip_text(Some("Hide Element (Ctrl+Shift+H)"));

        let fold_btn = Button::from_icon_name("sidebar-show-symbolic");
        fold_btn.add_css_class("nav-btn");
        fold_btn.set_tooltip_text(Some("Toggle Sidebar (Ctrl+S)"));

        nav_row.append(&back_btn);
        nav_row.append(&forward_btn);
        nav_row.append(&reload_btn);
        nav_row.append(&spacer);
        nav_row.append(&split_btn);
        nav_row.append(&reader_btn);
        nav_row.append(&curtain_pick_btn);
        nav_row.append(&fold_btn);

        // Omnibox Pill (Shield + Entry + Curtain Badge + Bookmark)
        let omnibox_pill = GtkBox::new(Orientation::Horizontal, 4);
        omnibox_pill.add_css_class("omnibox-pill");

        let shield_btn = Button::from_icon_name("channel-secure-symbolic");
        shield_btn.add_css_class("shield-badge");
        shield_btn.add_css_class("safe");
        shield_btn.set_tooltip_text(Some("Toggle Shield Ad & Tracker Blocker for this site"));

        let omnibox = Entry::new();
        omnibox.set_placeholder_text(Some("Search or enter address…"));
        omnibox.add_css_class("omnibox");
        omnibox.set_hexpand(true);

        let curtain_btn = Button::with_label("0");
        curtain_btn.add_css_class("curtain-active");
        curtain_btn.set_visible(false);
        curtain_btn.set_tooltip_text(Some("Clear hidden elements on this site (Ctrl+Shift+U)"));

        let bookmark_btn = Button::from_icon_name("bookmark-new-symbolic");
        bookmark_btn.add_css_class("nav-btn");
        bookmark_btn.set_tooltip_text(Some("Bookmark Page (Ctrl+Shift+B)"));

        omnibox_pill.append(&shield_btn);
        omnibox_pill.append(&omnibox);
        omnibox_pill.append(&curtain_btn);
        omnibox_pill.append(&bookmark_btn);

        let progress_bar = ProgressBar::new();
        progress_bar.add_css_class("load-bar");
        progress_bar.set_visible(false);

        sidebar_header.append(&nav_row);
        sidebar_header.append(&omnibox_pill);
        sidebar_header.append(&progress_bar);

        // Pinned Grid
        let pin_grid = FlowBox::new();
        pin_grid.add_css_class("pin-grid");
        pin_grid.set_selection_mode(SelectionMode::None);
        pin_grid.set_max_children_per_line(4);
        pin_grid.set_min_children_per_line(2);
        pin_grid.set_row_spacing(4);
        pin_grid.set_column_spacing(4);
        pin_grid.set_homogeneous(true);

        // Virtualized tab list (GtkListView)
        let tab_store = gio::ListStore::new::<StringObject>();
        let tab_selection = SingleSelection::new(Some(tab_store.clone()));
        tab_selection.set_autoselect(false);

        let factory = SignalListItemFactory::new();
        let tab_list = ListView::new(Some(tab_selection.clone()), Some(factory.clone()));
        tab_list.add_css_class("tab-list");
        tab_list.set_vexpand(true);

        let tab_scroller = ScrolledWindow::new();
        tab_scroller.set_vexpand(true);
        tab_scroller.set_child(Some(&tab_list));

        // Sidebar Footer: Spaces Bar + Quick Actions
        let sidebar_footer = GtkBox::new(Orientation::Vertical, 4);
        sidebar_footer.add_css_class("sidebar-footer");

        let spaces_row = GtkBox::new(Orientation::Horizontal, 4);
        let spaces_bar = GtkBox::new(Orientation::Horizontal, 3);
        spaces_bar.add_css_class("spaces-bar");
        spaces_bar.set_hexpand(true);

        let new_space_btn = Button::from_icon_name("list-add-symbolic");
        new_space_btn.add_css_class("space-action-btn");
        new_space_btn.set_tooltip_text(Some("New Space"));

        let new_tab_btn = Button::from_icon_name("tab-new-symbolic");
        new_tab_btn.add_css_class("space-action-btn");
        new_tab_btn.set_tooltip_text(Some("New Tab (Ctrl+T)"));

        let private_btn = Button::from_icon_name("view-conceal-symbolic");
        private_btn.add_css_class("space-action-btn");
        private_btn.set_tooltip_text(Some("New Private Tab (Ctrl+Shift+N)"));

        let theme_btn = Button::from_icon_name("weather-clear-night-symbolic");
        theme_btn.add_css_class("space-action-btn");
        theme_btn.set_tooltip_text(Some("Toggle Dark Mode (Ctrl+Shift+D)"));

        spaces_row.append(&spaces_bar);
        spaces_row.append(&new_space_btn);
        spaces_row.append(&new_tab_btn);
        spaces_row.append(&private_btn);
        spaces_row.append(&theme_btn);
        sidebar_footer.append(&spaces_row);

        sidebar_box.append(&sidebar_header);
        sidebar_box.append(&pin_grid);
        sidebar_box.append(&tab_scroller);
        sidebar_box.append(&sidebar_footer);

        // Content Frame Stage -> Rounded Web Card
        let frame_stage = GtkBox::new(Orientation::Vertical, 0);
        frame_stage.add_css_class("frame-stage");
        frame_stage.set_hexpand(true);
        frame_stage.set_vexpand(true);

        let web_card = GtkBox::new(Orientation::Vertical, 0);
        web_card.add_css_class("web-card");
        web_card.set_overflow(Overflow::Hidden);
        web_card.set_hexpand(true);
        web_card.set_vexpand(true);

        let stage_container = GtkBox::new(Orientation::Horizontal, 0);
        stage_container.add_css_class("web-stage");
        stage_container.set_hexpand(true);
        stage_container.set_vexpand(true);

        let empty_page = GtkBox::new(Orientation::Vertical, 6);
        empty_page.add_css_class("empty-state");
        empty_page.set_hexpand(true);
        empty_page.set_vexpand(true);
        empty_page.set_valign(Align::Center);
        empty_page.set_halign(Align::Center);
        let empty_title = Label::new(Some("Search"));
        empty_title.add_css_class("empty-title");
        let empty_hint = Label::new(Some("Ctrl+L to open a site · Ctrl+K for tabs & commands"));
        empty_page.append(&empty_title);
        empty_page.append(&empty_hint);

        // Find bar (Ctrl+F)
        let find_bar = GtkBox::new(Orientation::Horizontal, 6);
        find_bar.add_css_class("find-bar");
        find_bar.set_visible(false);
        let find_entry = Entry::new();
        find_entry.add_css_class("find-entry");
        find_entry.set_placeholder_text(Some("Find in page…"));
        find_entry.set_hexpand(true);
        let find_prev = Button::from_icon_name("go-up-symbolic");
        find_prev.add_css_class("nav-btn");
        let find_next = Button::from_icon_name("go-down-symbolic");
        find_next.add_css_class("nav-btn");
        let find_close = Button::from_icon_name("window-close-symbolic");
        find_close.add_css_class("nav-btn");
        find_bar.append(&find_entry);
        find_bar.append(&find_prev);
        find_bar.append(&find_next);
        find_bar.append(&find_close);

        web_card.append(&stage_container);
        web_card.append(&find_bar);
        frame_stage.append(&web_card);

        root_box.append(&sidebar_box);
        root_box.append(&frame_stage);

        // Floating Command Bar (Ctrl+K / Ctrl+Y)
        let command_backdrop = GtkBox::new(Orientation::Vertical, 0);
        command_backdrop.add_css_class("command-backdrop");
        command_backdrop.set_visible(false);
        command_backdrop.set_hexpand(true);
        command_backdrop.set_vexpand(true);

        let command_palette = GtkBox::new(Orientation::Vertical, 6);
        command_palette.add_css_class("command-palette");
        command_palette.set_width_request(560);
        command_palette.set_halign(Align::Center);
        command_palette.set_valign(Align::Start);
        command_palette.set_margin_top(72);

        let command_entry = Entry::new();
        command_entry.add_css_class("command-input");
        command_entry.set_placeholder_text(Some("Switch tab, search history, or run command…"));

        let command_store = gio::ListStore::new::<StringObject>();
        let command_selection = SingleSelection::new(Some(command_store.clone()));
        let cmd_factory = SignalListItemFactory::new();
        let command_list = ListView::new(Some(command_selection.clone()), Some(cmd_factory.clone()));
        command_list.add_css_class("command-list");
        command_list.set_single_click_activate(true);

        let cmd_scroller = ScrolledWindow::new();
        cmd_scroller.set_max_content_height(320);
        cmd_scroller.set_propagate_natural_height(true);
        cmd_scroller.set_child(Some(&command_list));

        command_palette.append(&command_entry);
        command_palette.append(&cmd_scroller);
        command_backdrop.append(&command_palette);

        root_overlay.set_child(Some(&root_box));
        root_overlay.add_overlay(&command_backdrop);
        window.set_child(Some(&root_overlay));

        let ctrl = Self {
            state,
            engine,
            window,
            root_box,
            sidebar_box,
            stage_container,
            web_card,
            empty_page,
            omnibox,
            shield_btn,
            curtain_btn,
            bookmark_btn,
            progress_bar,
            pin_grid,
            tab_store,
            tab_selection,
            spaces_bar,
            find_bar,
            find_entry,
            command_backdrop,
            command_entry,
            command_store,
            command_selection,
            command_actions: Rc::new(RefCell::new(Vec::new())),
            back_btn,
            forward_btn,
            reload_btn,
        };

        ctrl.setup_list_factory(&factory);
        ctrl.setup_command_factory(&cmd_factory);
        ctrl.wire_signals(
            &new_tab_btn,
            &new_space_btn,
            &private_btn,
            &theme_btn,
            &fold_btn,
            &split_btn,
            &reader_btn,
            &curtain_pick_btn,
            &find_prev,
            &find_next,
            &find_close,
            &command_list,
            &command_palette,
        );
        ctrl.setup_shortcuts(app);
        ctrl.apply_theme_and_layout();
        ctrl.sync_spaces_bar();
        ctrl.sync_tab_list();
        ctrl.activate_current_tab();
        ctrl
    }

    fn setup_list_factory(&self, factory: &SignalListItemFactory) {
        let state = self.state.clone();
        let ctrl_setup = self.clone();
        factory.connect_setup(move |_, item| {
            let list_item = item.downcast_ref::<gtk4::ListItem>().unwrap();
            let row = GtkBox::new(Orientation::Horizontal, 6);
            row.add_css_class("tab-row");

            let label = Label::new(None);
            label.set_hexpand(true);
            label.set_xalign(0.0);
            label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            label.add_css_class("tab-title");

            let pin_btn = Button::from_icon_name("view-pin-symbolic");
            pin_btn.add_css_class("tab-close");
            pin_btn.set_tooltip_text(Some("Pin / Unpin"));

            let close_btn = Button::from_icon_name("window-close-symbolic");
            close_btn.add_css_class("tab-close");
            close_btn.set_tooltip_text(Some("Close Tab"));

            let item_weak = list_item.downgrade();
            let c_pin = ctrl_setup.clone();
            pin_btn.connect_clicked(move |_| {
                if let Some(li) = item_weak.upgrade() {
                    if let Some(obj) = li.item().and_downcast::<StringObject>() {
                        c_pin.state.borrow_mut().toggle_pin(obj.string().as_str());
                        c_pin.sync_tab_list();
                        c_pin.state.borrow().save();
                    }
                }
            });

            let item_weak = list_item.downgrade();
            let c_close = ctrl_setup.clone();
            close_btn.connect_clicked(move |_| {
                if let Some(li) = item_weak.upgrade() {
                    if let Some(obj) = li.item().and_downcast::<StringObject>() {
                        c_close.close_tab_by_id(obj.string().as_str());
                    }
                }
            });

            row.append(&label);
            row.append(&pin_btn);
            row.append(&close_btn);
            list_item.set_child(Some(&row));
        });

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

            let st = state.borrow();
            let is_active = st.active_tab_id.as_deref() == Some(tab_id.as_str());
            if let Some(tab) = st.tabs.iter().find(|t| t.id == tab_id) {
                let split_tag = if tab.split_group.is_some() { "⊞ " } else { "" };
                let priv_tag = if tab.is_private { "Private · " } else { "" };
                let title = if tab.title.is_empty() {
                    "New Tab"
                } else {
                    tab.title.as_str()
                };
                label.set_text(&format!("{split_tag}{priv_tag}{title}"));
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
        });
    }

    fn setup_command_factory(&self, factory: &SignalListItemFactory) {
        let actions = self.command_actions.clone();
        factory.connect_setup(move |_, item| {
            let list_item = item.downcast_ref::<gtk4::ListItem>().unwrap();
            let row = GtkBox::new(Orientation::Horizontal, 8);
            row.add_css_class("command-row");

            let text_col = GtkBox::new(Orientation::Vertical, 1);
            text_col.set_hexpand(true);
            let title = Label::new(None);
            title.add_css_class("command-title");
            title.set_xalign(0.0);
            title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            let subtitle = Label::new(None);
            subtitle.add_css_class("command-subtitle");
            subtitle.set_xalign(0.0);
            subtitle.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            text_col.append(&title);
            text_col.append(&subtitle);

            let shortcut = Label::new(None);
            shortcut.add_css_class("command-shortcut");

            row.append(&text_col);
            row.append(&shortcut);
            list_item.set_child(Some(&row));
        });

        factory.connect_bind(move |_, item| {
            let list_item = item.downcast_ref::<gtk4::ListItem>().unwrap();
            let idx = list_item.position() as usize;
            let Some(row) = list_item.child().and_downcast::<GtkBox>() else {
                return;
            };
            let Some(text_col) = row.first_child().and_downcast::<GtkBox>() else {
                return;
            };
            let Some(title) = text_col.first_child().and_downcast::<Label>() else {
                return;
            };
            let Some(subtitle) = title.next_sibling().and_downcast::<Label>() else {
                return;
            };
            let Some(shortcut) = text_col.next_sibling().and_downcast::<Label>() else {
                return;
            };

            if let Some(cmd) = actions.borrow().get(idx) {
                title.set_text(&cmd.title);
                subtitle.set_text(&cmd.subtitle);
                subtitle.set_visible(!cmd.subtitle.is_empty());
                shortcut.set_text(&cmd.shortcut);
                shortcut.set_visible(!cmd.shortcut.is_empty());
            }
        });
    }

    fn wire_curtain_for_tab(&self, tab_id: &str) {
        let c = self.clone();
        self.engine
            .borrow()
            .connect_curtain_handler(tab_id, move |tid, selector| {
                let (url, is_priv) = c
                    .state
                    .borrow()
                    .tabs
                    .iter()
                    .find(|t| t.id == tid)
                    .map(|t| (t.url.clone(), t.is_private))
                    .unwrap_or_default();
                if is_priv {
                    return;
                }
                if let Some(host) = extract_host(&url) {
                    c.state.borrow_mut().curtain.add_selector(&host, &selector);
                    c.state.borrow().save();
                    c.apply_rules_to_tab(&tid);
                    c.update_site_badges(&url);
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn wire_signals(
        &self,
        new_tab_btn: &Button,
        new_space_btn: &Button,
        private_btn: &Button,
        theme_btn: &Button,
        fold_btn: &Button,
        split_btn: &Button,
        reader_btn: &Button,
        curtain_pick_btn: &Button,
        find_prev: &Button,
        find_next: &Button,
        find_close: &Button,
        command_list: &ListView,
        command_palette: &GtkBox,
    ) {
        let c = self.clone();
        self.tab_selection.connect_selected_notify(move |sel| {
            let idx = sel.selected();
            if idx == gtk4::INVALID_LIST_POSITION {
                return;
            }
            if let Some(obj) = sel
                .model()
                .and_then(|m| m.item(idx))
                .and_downcast::<StringObject>()
            {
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
        self.shield_btn.connect_clicked(move |_| {
            let (url, is_priv) = c
                .state
                .borrow()
                .active_tab()
                .map(|t| (t.url.clone(), t.is_private))
                .unwrap_or_default();
            if is_priv {
                return;
            }
            if let Some(host) = extract_host(&url) {
                c.state.borrow_mut().shield.toggle_host(&host);
                c.state.borrow().save();
                if let Some(id) = c.state.borrow().active_tab_id.clone() {
                    c.apply_rules_to_tab(&id);
                }
                c.update_site_badges(&url);
            }
        });

        let c = self.clone();
        self.curtain_btn.connect_clicked(move |_| c.clear_curtain_for_active());

        let c = self.clone();
        self.bookmark_btn
            .connect_clicked(move |_| c.toggle_bookmark_active());

        let c = self.clone();
        self.back_btn.connect_clicked(move |_| c.go_back());

        let c = self.clone();
        self.forward_btn.connect_clicked(move |_| c.go_forward());

        let c = self.clone();
        self.reload_btn.connect_clicked(move |_| c.reload_or_stop());

        let c = self.clone();
        new_tab_btn.connect_clicked(move |_| c.open_new_tab("", false));

        let c = self.clone();
        new_space_btn.connect_clicked(move |_| c.create_new_space());

        let c = self.clone();
        private_btn.connect_clicked(move |_| c.open_new_tab("", true));

        let c = self.clone();
        theme_btn.connect_clicked(move |_| c.toggle_dark_mode());

        let c = self.clone();
        fold_btn.connect_clicked(move |_| c.toggle_sidebar_fold());

        let c = self.clone();
        split_btn.connect_clicked(move |_| c.split_active_tab());

        let c = self.clone();
        reader_btn.connect_clicked(move |_| c.toggle_reader_active());

        let c = self.clone();
        curtain_pick_btn.connect_clicked(move |_| c.start_curtain_active());

        let c = self.clone();
        self.find_entry.connect_changed(move |e| c.run_find(&e.text(), true));
        let c = self.clone();
        self.find_entry.connect_activate(move |e| c.run_find(&e.text(), true));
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

        // Command palette signals
        let c = self.clone();
        self.command_entry
            .connect_changed(move |e| c.populate_commands(&e.text()));

        let c = self.clone();
        self.command_entry.connect_activate(move |_| {
            let idx = c.command_selection.selected() as usize;
            c.execute_command_at(idx);
        });

        let c = self.clone();
        command_list.connect_activate(move |_, pos| {
            c.execute_command_at(pos as usize);
        });

        let palette_click = GestureClick::new();
        palette_click.set_propagation_phase(gtk4::PropagationPhase::Bubble);
        palette_click.connect_pressed(|g, _, _, _| {
            g.set_state(gtk4::EventSequenceState::Claimed);
        });
        command_palette.add_controller(palette_click);

        let backdrop_click = GestureClick::new();
        let c = self.clone();
        backdrop_click.connect_released(move |_, _, _, _| {
            c.close_command_palette();
        });
        self.command_backdrop.add_controller(backdrop_click);

        let key_ctrl = gtk4::EventControllerKey::new();
        key_ctrl.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let c = self.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape {
                if c.command_backdrop.is_visible() {
                    c.close_command_palette();
                    return glib::Propagation::Stop;
                }
                if c.find_bar.is_visible() {
                    c.close_find_bar();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        self.window.add_controller(key_ctrl);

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
        add("command-bar", "<Primary>k", Box::new(move || c.open_command_palette("")));

        let c = self.clone();
        add("history-bar", "<Primary>y", Box::new(move || c.open_command_palette("")));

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
        add("split-view", "<Primary><Alt>n", Box::new(move || c.split_active_tab()));

        let c = self.clone();
        add("reading-mode", "<Primary><Shift>r", Box::new(move || c.toggle_reader_active()));

        let c = self.clone();
        add("curtain-pick", "<Primary><Shift>h", Box::new(move || c.start_curtain_active()));

        let c = self.clone();
        add("curtain-clear", "<Primary><Shift>u", Box::new(move || c.clear_curtain_for_active()));

        let c = self.clone();
        add("bookmark-page", "<Primary><Shift>b", Box::new(move || c.toggle_bookmark_active()));

        let c = self.clone();
        add("close-tab", "<Primary>w", Box::new(move || {
            let active = c.state.borrow().active_tab_id.clone();
            if let Some(id) = active {
                c.close_tab_by_id(&id);
            }
        }));

        let c = self.clone();
        add("reopen-tab", "<Primary><Shift>t", Box::new(move || {
            if c.state.borrow_mut().reopen_closed_tab().is_some() {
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
                let st = c.state.borrow();
                let space_id = st.active_space_id.clone();
                let target = st
                    .tabs_in_space(&space_id)
                    .get(idx)
                    .map(|t| t.id.clone());
                drop(st);
                if let Some(id) = target {
                    c.state.borrow_mut().active_tab_id = Some(id);
                    c.activate_current_tab();
                    c.sync_tab_list();
                }
            }));
        }
    }

    pub fn sync_spaces_bar(&self) {
        while let Some(child) = self.spaces_bar.first_child() {
            self.spaces_bar.remove(&child);
        }
        let st = self.state.borrow();
        let spaces = st.spaces.clone();
        let active_space = st.active_space_id.clone();
        drop(st);

        for sp in spaces {
            let btn = Button::with_label(&sp.name);
            btn.add_css_class("space-pill");
            if sp.id == active_space {
                btn.add_css_class("active");
            }
            let c = self.clone();
            let sid = sp.id.clone();
            btn.connect_clicked(move |_| {
                {
                    let mut st = c.state.borrow_mut();
                    st.active_space_id = sid.clone();
                    let first_in_space = st.tabs_in_space(&sid).first().map(|t| t.id.clone());
                    if let Some(fid) = first_in_space {
                        st.active_tab_id = Some(fid);
                    }
                }
                c.sync_spaces_bar();
                c.sync_tab_list();
                c.activate_current_tab();
                c.state.borrow().save();
            });
            self.spaces_bar.append(&btn);
        }
    }

    pub fn sync_tab_list(&self) {
        // Clear pinned grid
        while let Some(child) = self.pin_grid.first_child() {
            self.pin_grid.remove(&child);
        }

        let st = self.state.borrow();
        let active_id = st.active_tab_id.clone();
        let space_id = st.active_space_id.clone();
        let space_tabs: Vec<_> = st
            .tabs_in_space(&space_id)
            .into_iter()
            .cloned()
            .collect();
        drop(st);

        let mut unpinned_ids = Vec::new();
        for tab in &space_tabs {
            if tab.pinned {
                let tile = Button::new();
                tile.add_css_class("pin-tile");
                if active_id.as_deref() == Some(tab.id.as_str()) {
                    tile.add_css_class("active");
                }
                let lbl_text = if tab.title.is_empty() {
                    "Pin".to_string()
                } else {
                    tab.title.chars().take(10).collect()
                };
                let lbl = Label::new(Some(&lbl_text));
                lbl.add_css_class("pin-title");
                lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                tile.set_child(Some(&lbl));
                tile.set_tooltip_text(Some(&tab.url));

                let c = self.clone();
                let tid = tab.id.clone();
                tile.connect_clicked(move |_| {
                    c.state.borrow_mut().active_tab_id = Some(tid.clone());
                    c.activate_current_tab();
                    c.sync_tab_list();
                });
                self.pin_grid.insert(&tile, -1);
            } else {
                unpinned_ids.push(StringObject::new(&tab.id));
            }
        }
        self.pin_grid.set_visible(self.pin_grid.first_child().is_some());

        let active_pos = active_id.as_deref().and_then(|aid| {
            unpinned_ids
                .iter()
                .position(|obj| obj.string().as_str() == aid)
                .map(|p| p as u32)
        });

        self.tab_store.splice(0, self.tab_store.n_items(), &unpinned_ids);
        if let Some(pos) = active_pos {
            self.tab_selection.set_selected(pos);
        }
    }

    pub fn activate_current_tab(&self) {
        while let Some(child) = self.stage_container.first_child() {
            self.stage_container.remove(&child);
        }

        let active = self.state.borrow().active_tab().cloned();
        let Some(tab) = active else {
            self.stage_container.append(&self.empty_page);
            self.update_nav_buttons(None);
            self.update_site_badges("");
            return;
        };

        self.omnibox.set_text(&tab.url);
        self.update_site_badges(&tab.url);

        if let Some(group_id) = &tab.split_group {
            let group_tabs: Vec<_> = self
                .state
                .borrow()
                .split_group_tabs(group_id)
                .into_iter()
                .cloned()
                .collect();
            if group_tabs.len() > 1 {
                let mut pane_widgets = Vec::new();
                for gt in &group_tabs {
                    let pane_box = GtkBox::new(Orientation::Vertical, 0);
                    pane_box.add_css_class("split-pane");
                    if gt.id == tab.id {
                        pane_box.add_css_class("active");
                    }
                    let view = self.ensure_and_wire_view(&gt.id, gt.is_private, &gt.url);
                    view.unparent();
                    pane_box.append(&view);

                    let click = GestureClick::new();
                    let c = self.clone();
                    let gid = gt.id.clone();
                    click.connect_pressed(move |_, _, _, _| {
                        if c.state.borrow().active_tab_id.as_deref() != Some(gid.as_str()) {
                            c.state.borrow_mut().active_tab_id = Some(gid.clone());
                            c.activate_current_tab();
                            c.sync_tab_list();
                        }
                    });
                    pane_box.add_controller(click);
                    pane_widgets.push(pane_box);
                }

                let root_pane = Self::build_paned_tree(pane_widgets);
                self.stage_container.append(&root_pane);
                let active_view = self.engine.borrow().get_view(&tab.id).cloned();
                self.update_nav_buttons(active_view.as_ref());
                return;
            }
        }

        if tab.url.is_empty() && self.engine.borrow().get_view(&tab.id).is_none() {
            self.empty_page.unparent();
            self.stage_container.append(&self.empty_page);
            self.update_nav_buttons(None);
            return;
        }

        let view = self.ensure_and_wire_view(&tab.id, tab.is_private, &tab.url);
        view.unparent();
        self.stage_container.append(&view);
        self.update_nav_buttons(Some(&view));
    }

    fn build_paned_tree(mut panes: Vec<GtkBox>) -> gtk4::Widget {
        if panes.len() == 1 {
            return panes.remove(0).upcast();
        }
        let first = panes.remove(0);
        let rest = Self::build_paned_tree(panes);
        let paned = Paned::new(Orientation::Horizontal);
        paned.set_hexpand(true);
        paned.set_vexpand(true);
        paned.set_start_child(Some(&first));
        paned.set_end_child(Some(&rest));
        paned.set_resize_start_child(true);
        paned.set_resize_end_child(true);
        paned.upcast()
    }

    fn ensure_and_wire_view(&self, tab_id: &str, is_private: bool, url: &str) -> WebView {
        let (view, created) = self.engine.borrow_mut().ensure_view(tab_id, is_private);
        if created {
            self.wire_webview_signals(tab_id, &view);
            self.wire_curtain_for_tab(tab_id);
            self.apply_rules_to_tab(tab_id);
            if !url.is_empty() {
                view.load_uri(url);
            }
        }
        view
    }

    fn apply_rules_to_tab(&self, tab_id: &str) {
        let st = self.state.borrow();
        let url = st
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.url.clone())
            .unwrap_or_default();
        self.engine
            .borrow()
            .apply_site_rules(tab_id, &url, &st.shield, &st.curtain);
    }

    fn update_site_badges(&self, url: &str) {
        let host = extract_host(url).unwrap_or_default();
        let st = self.state.borrow();
        let is_https = url.starts_with("https://") || url.is_empty();
        let shield_on = st.shield.is_active_for_host(&host);
        let hidden_count = st.curtain.selectors_for_host(&host).len();
        let bookmarked = !url.is_empty() && st.is_bookmarked(url);
        drop(st);

        if is_https && shield_on {
            self.shield_btn.remove_css_class("unsafe");
            self.shield_btn.add_css_class("safe");
            self.shield_btn.set_icon_name("channel-secure-symbolic");
        } else {
            self.shield_btn.remove_css_class("safe");
            self.shield_btn.add_css_class("unsafe");
            self.shield_btn.set_icon_name("channel-insecure-symbolic");
        }

        if hidden_count > 0 {
            self.curtain_btn.set_label(&format!("{hidden_count} hidden"));
            self.curtain_btn.set_visible(true);
        } else {
            self.curtain_btn.set_visible(false);
        }

        self.bookmark_btn.set_icon_name(if bookmarked {
            "emblem-favorite-symbolic"
        } else {
            "bookmark-new-symbolic"
        });
    }

    fn wire_webview_signals(&self, tab_id: &str, view: &WebView) {
        let c = self.clone();
        let id = tab_id.to_string();
        view.connect_title_notify(move |v| {
            let title = v.title().map(|s| s.to_string()).unwrap_or_default();
            let mut url = String::new();
            let mut is_priv = false;
            {
                let mut st = c.state.borrow_mut();
                if let Some(t) = st.tabs.iter_mut().find(|t| t.id == id) {
                    t.title = title.clone();
                    url = t.url.clone();
                    is_priv = t.is_private;
                }
                if !is_priv && !url.is_empty() {
                    st.record_history(&url, &title);
                }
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
            c.apply_rules_to_tab(&id);
            if is_active {
                if !c.omnibox.has_focus() {
                    c.omnibox.set_text(&uri);
                }
                c.update_site_badges(&uri);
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
            self.reload_btn.set_icon_name(if v.is_loading() {
                "process-stop-symbolic"
            } else {
                "view-refresh-symbolic"
            });
        } else {
            self.back_btn.set_sensitive(false);
            self.forward_btn.set_sensitive(false);
            self.reload_btn.set_icon_name("view-refresh-symbolic");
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
            let view = self.ensure_and_wire_view(&tab.id, tab.is_private, &target);
            view.load_uri(&target);
            self.activate_current_tab();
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
        self.engine.borrow_mut().remove_view(id);
        self.state.borrow_mut().close_tab(id);
        self.sync_tab_list();
        self.activate_current_tab();
        self.state.borrow().save();
    }

    fn create_new_space(&self) {
        let count = self.state.borrow().spaces.len() + 1;
        let sp = self
            .state
            .borrow_mut()
            .add_space(format!("Space {count}"), "#4a7c59");
        let first = self
            .state
            .borrow_mut()
            .add_tab_in_space("", false, &sp.id);
        self.state.borrow_mut().active_space_id = sp.id;
        self.state.borrow_mut().active_tab_id = Some(first.id);
        self.sync_spaces_bar();
        self.sync_tab_list();
        self.activate_current_tab();
        self.state.borrow().save();
    }

    fn split_active_tab(&self) {
        let active = self.state.borrow().active_tab().cloned();
        let Some(tab) = active else { return };
        let new_tab = self
            .state
            .borrow_mut()
            .add_tab_in_space("", tab.is_private, &tab.space_id);
        self.state
            .borrow_mut()
            .split_tab(&tab.id, &new_tab.id);
        self.sync_tab_list();
        self.activate_current_tab();
        self.omnibox.grab_focus();
        self.state.borrow().save();
    }

    fn toggle_reader_active(&self) {
        let (id, is_dark) = {
            let st = self.state.borrow();
            (st.active_tab_id.clone(), st.dark_mode)
        };
        if let Some(id) = id {
            self.engine.borrow().toggle_reader_mode(&id, is_dark);
        }
    }

    fn start_curtain_active(&self) {
        if let Some(id) = self.state.borrow().active_tab_id.clone() {
            self.engine.borrow().start_curtain_picker(&id);
        }
    }

    fn clear_curtain_for_active(&self) {
        let (id, url) = {
            let st = self.state.borrow();
            (
                st.active_tab_id.clone(),
                st.active_tab().map(|t| t.url.clone()).unwrap_or_default(),
            )
        };
        if let Some(host) = extract_host(&url) {
            self.state.borrow_mut().curtain.clear_host(&host);
            self.state.borrow().save();
            if let Some(id) = id {
                self.apply_rules_to_tab(&id);
            }
            self.update_site_badges(&url);
        }
    }

    fn toggle_bookmark_active(&self) {
        let tab = self.state.borrow().active_tab().cloned();
        let Some(tab) = tab else { return };
        if tab.url.is_empty() {
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            if let Some(existing_id) = st
                .bookmarks
                .iter()
                .find(|b| b.url == tab.url)
                .map(|b| b.id.clone())
            {
                st.remove_bookmark(&existing_id);
            } else {
                let title = if tab.title.is_empty() {
                    tab.url.clone()
                } else {
                    tab.title.clone()
                };
                st.add_bookmark(title, tab.url.clone());
            }
            st.save();
        }
        self.update_site_badges(&tab.url);
    }

    fn open_command_palette(&self, initial: &str) {
        self.command_entry.set_text(initial);
        self.populate_commands(initial);
        self.command_backdrop.set_visible(true);
        self.command_entry.grab_focus();
    }

    fn close_command_palette(&self) {
        self.command_backdrop.set_visible(false);
    }

    fn populate_commands(&self, query: &str) {
        let q = query.trim().to_lowercase();
        let mut items = Vec::new();
        let st = self.state.borrow();

        for tab in &st.tabs {
            let t = if tab.title.is_empty() {
                "New Tab"
            } else {
                tab.title.as_str()
            };
            if q.is_empty()
                || t.to_lowercase().contains(&q)
                || tab.url.to_lowercase().contains(&q)
            {
                items.push(CommandItem {
                    title: t.to_string(),
                    subtitle: tab.url.clone(),
                    shortcut: "Switch Tab".to_string(),
                    action: CommandAction::SwitchTab(tab.id.clone()),
                });
            }
        }

        for m in st.search_history_and_bookmarks(&q).into_iter().take(12) {
            items.push(CommandItem {
                title: if m.title.is_empty() {
                    m.url.clone()
                } else {
                    m.title
                },
                subtitle: m.url.clone(),
                shortcut: if m.is_bookmark { "Bookmark" } else { "History" }.to_string(),
                action: CommandAction::Navigate(m.url),
            });
        }
        drop(st);

        let builtins = [
            ("Toggle Dark Mode", "Appearance", "Ctrl+Shift+D", CommandAction::ToggleDark),
            ("Toggle Reading Mode", "Page", "Ctrl+Shift+R", CommandAction::ToggleReader),
            ("Hide Element on Page (Curtain)", "Page", "Ctrl+Shift+H", CommandAction::StartCurtain),
            ("Clear Hidden Elements on Site", "Page", "Ctrl+Shift+U", CommandAction::ClearCurtain),
            ("Split View (Add Pane)", "Tabs", "Alt+Ctrl+N", CommandAction::SplitNewPane),
            ("Separate Split Pane", "Tabs", "", CommandAction::UnsplitActive),
            ("Pin / Unpin Active Tab", "Tabs", "", CommandAction::TogglePin),
            ("New Private Tab", "Privacy", "Ctrl+Shift+N", CommandAction::NewPrivateTab),
            ("Switch Sidebar Left / Top", "Appearance", "Ctrl+Shift+S", CommandAction::ToggleSidebarLayout),
        ];

        for (title, sub, sc, act) in builtins {
            if q.is_empty() || title.to_lowercase().contains(&q) {
                items.push(CommandItem {
                    title: title.to_string(),
                    subtitle: sub.to_string(),
                    shortcut: sc.to_string(),
                    action: act,
                });
            }
        }

        let store_items: Vec<StringObject> = (0..items.len())
            .map(|i| StringObject::new(&i.to_string()))
            .collect();
        *self.command_actions.borrow_mut() = items;
        self.command_store
            .splice(0, self.command_store.n_items(), &store_items);
        if !store_items.is_empty() {
            self.command_selection.set_selected(0);
        }
    }

    fn execute_command_at(&self, idx: usize) {
        let cmd = self.command_actions.borrow().get(idx).cloned();
        self.close_command_palette();
        let Some(cmd) = cmd else { return };

        match cmd.action {
            CommandAction::SwitchTab(id) => {
                let space_id = self
                    .state
                    .borrow()
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .map(|t| t.space_id.clone());
                if let Some(sid) = space_id {
                    self.state.borrow_mut().active_space_id = sid;
                }
                self.state.borrow_mut().active_tab_id = Some(id);
                self.sync_spaces_bar();
                self.sync_tab_list();
                self.activate_current_tab();
            }
            CommandAction::Navigate(url) => self.navigate_current_tab(&url),
            CommandAction::ToggleDark => self.toggle_dark_mode(),
            CommandAction::ToggleReader => self.toggle_reader_active(),
            CommandAction::StartCurtain => self.start_curtain_active(),
            CommandAction::ClearCurtain => self.clear_curtain_for_active(),
            CommandAction::SplitNewPane => self.split_active_tab(),
            CommandAction::UnsplitActive => {
                if let Some(id) = self.state.borrow().active_tab_id.clone() {
                    self.state.borrow_mut().unsplit_tab(&id);
                    self.sync_tab_list();
                    self.activate_current_tab();
                }
            }
            CommandAction::TogglePin => {
                if let Some(id) = self.state.borrow().active_tab_id.clone() {
                    self.state.borrow_mut().toggle_pin(&id);
                    self.sync_tab_list();
                }
            }
            CommandAction::NewPrivateTab => self.open_new_tab("", true),
            CommandAction::ToggleSidebarLayout => self.toggle_sidebar_layout(),
        }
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
        if folded {
            self.web_card.add_css_class("sidebar-folded");
        } else {
            self.web_card.remove_css_class("sidebar-folded");
        }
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
        if st.sidebar_folded {
            self.web_card.add_css_class("sidebar-folded");
        } else {
            self.web_card.remove_css_class("sidebar-folded");
        }
        match st.sidebar_layout {
            SidebarLayout::Left => {
                self.root_box.set_orientation(Orientation::Horizontal);
                self.sidebar_box.set_size_request(244, -1);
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
