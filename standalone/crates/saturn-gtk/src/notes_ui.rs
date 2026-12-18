//! Obsidian-style 2-pane Notes Studio:
//! searchable note browser with snippets and image thumbnails,
//! Reading / Split / Edit Markdown modes, formatting toolbar,
//! interactive checklists, and Ctrl+V pasted image attachments.

use crate::markdown;
use crate::rpc::RpcClient;
use crate::shortcuts;
use crate::state;
use chrono::{Local, NaiveDate, TimeZone};
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
enum ActiveItem {
    Library(String),
    Daily(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Reading,
    Split,
    Edit,
}

impl ViewMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Reading => "reading",
            Self::Split => "split",
            Self::Edit => "edit",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw {
            "edit" => Self::Edit,
            "split" => Self::Split,
            _ => Self::Reading,
        }
    }
}

pub struct NotesUi {
    root: gtk::Box,
    parent: gtk::Window,
    client: RpcClient,
    on_notify: Rc<dyn Fn(&str)>,
    on_notes_changed: Rc<dyn Fn()>,

    // Data
    library: RefCell<Vec<Value>>,
    daily: RefCell<BTreeMap<String, String>>,
    filter: RefCell<String>,
    tag_filter: RefCell<Option<String>>,
    active: RefCell<Option<ActiveItem>>,
    mode: Cell<ViewMode>,
    loading: Cell<bool>,
    save_source: RefCell<Option<glib::SourceId>>,

    // Sidebar widgets
    count_label: gtk::Label,
    search_entry: gtk::Entry,
    filter_buttons: Vec<(String, gtk::ToggleButton)>,
    tag_bar: gtk::FlowBox,
    tag_bar_scroll: gtk::ScrolledWindow,
    list: gtk::ListBox,

    // Canvas widgets
    canvas_stack: gtk::Stack,
    title_entry: gtk::Entry,
    daily_heading: gtk::Label,
    tags_entry: gtk::Entry,
    tags_row: gtk::Box,
    pin_button: gtk::ToggleButton,
    archive_button: gtk::Button,
    mode_reading: gtk::ToggleButton,
    mode_split: gtk::ToggleButton,
    mode_edit: gtk::ToggleButton,
    toolbar: gtk::Box,
    body_stack: gtk::Stack,
    reading_box: gtk::Box,
    split_reading_box: gtk::Box,
    editor_view: gtk::TextView,
    editor_buffer: gtk::TextBuffer,
    split_editor_view: gtk::TextView,
    attachments_strip: gtk::Box,
    attachments_scroll: gtk::ScrolledWindow,
    words_label: gtk::Label,
    save_label: gtk::Label,
}

pub fn build(
    parent: &gtk::Window,
    client: RpcClient,
    on_notify: Rc<dyn Fn(&str)>,
    on_notes_changed: Rc<dyn Fn()>,
) -> Rc<NotesUi> {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.add_css_class("notes-studio");
    root.set_hexpand(true);
    root.set_vexpand(true);

    // ---------- Left Sidebar ----------
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 10);
    sidebar.add_css_class("notes-sidebar");
    sidebar.set_size_request(320, -1);
    sidebar.set_vexpand(true);

    let side_header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let side_title = label("NOTES", "card-title");
    let count_label = label("0", "card-count");
    count_label.set_hexpand(true);
    count_label.set_halign(gtk::Align::Start);
    let new_btn = gtk::Button::with_label("+ New");
    new_btn.add_css_class("accent-btn");
    side_header.append(&side_title);
    side_header.append(&count_label);
    side_header.append(&new_btn);
    sidebar.append(&side_header);

    let search_entry = gtk::Entry::builder()
        .placeholder_text("Search notes, content, #tags…")
        .build();
    search_entry.add_css_class("add-entry");
    sidebar.append(&search_entry);

    let filter_row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let mut filter_buttons = Vec::new();
    for (key, text) in [
        ("all", "All"),
        ("pinned", "Pinned"),
        ("daily", "Daily"),
        ("archived", "Archive"),
    ] {
        let btn = gtk::ToggleButton::with_label(text);
        btn.add_css_class("filter-tab");
        btn.set_active(key == "all");
        filter_row.append(&btn);
        filter_buttons.push((key.to_string(), btn));
    }
    sidebar.append(&filter_row);

    let tag_bar = gtk::FlowBox::new();
    tag_bar.set_selection_mode(gtk::SelectionMode::None);
    tag_bar.set_column_spacing(4);
    tag_bar.set_row_spacing(4);
    tag_bar.set_max_children_per_line(6);
    let tag_bar_scroll = scroll(&tag_bar);
    tag_bar_scroll.set_vexpand(false);
    tag_bar_scroll.set_max_content_height(68);
    tag_bar_scroll.set_propagate_natural_height(true);
    tag_bar_scroll.set_visible(false);
    sidebar.append(&tag_bar_scroll);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.add_css_class("notes-list");
    sidebar.append(&scroll(&list));

    // ---------- Right Canvas ----------
    let canvas_stack = gtk::Stack::new();
    canvas_stack.set_hexpand(true);
    canvas_stack.set_vexpand(true);
    canvas_stack.add_css_class("notes-canvas");

    // Empty state
    let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    empty_box.set_halign(gtk::Align::Center);
    empty_box.set_valign(gtk::Align::Center);
    let empty_title = label("Select a note or start writing", "notes-empty-title");
    empty_title.set_halign(gtk::Align::Center);
    let empty_hint = label(
        "Supports Markdown formatting, interactive checklists, and Ctrl+V pasted images.",
        "library-meta",
    );
    empty_hint.set_halign(gtk::Align::Center);
    let empty_new = gtk::Button::with_label("+ Create a note");
    empty_new.add_css_class("accent-btn");
    empty_new.set_halign(gtk::Align::Center);
    empty_box.append(&empty_title);
    empty_box.append(&empty_hint);
    empty_box.append(&empty_new);
    canvas_stack.add_named(&empty_box, Some("empty"));

    // Active note editor/viewer
    let active_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    active_box.set_hexpand(true);
    active_box.set_vexpand(true);

    // Top bar: title + mode switch + pin/archive
    let top_bar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    top_bar.add_css_class("notes-topbar");

    let title_entry = gtk::Entry::builder()
        .placeholder_text("Untitled note")
        .build();
    title_entry.add_css_class("notes-title-entry");
    title_entry.set_hexpand(true);

    let daily_heading = label("", "notes-daily-heading");
    daily_heading.set_hexpand(true);
    daily_heading.set_visible(false);

    let mode_box = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    mode_box.add_css_class("segmented");
    mode_box.set_valign(gtk::Align::Center);
    let mode_reading = gtk::ToggleButton::with_label("Reading");
    mode_reading.add_css_class("seg-btn");
    let mode_split = gtk::ToggleButton::with_label("Split");
    mode_split.add_css_class("seg-btn");
    let mode_edit = gtk::ToggleButton::with_label("Edit");
    mode_edit.add_css_class("seg-btn");
    mode_reading.set_active(true);
    mode_box.append(&mode_reading);
    mode_box.append(&mode_split);
    mode_box.append(&mode_edit);

    let pin_button = gtk::ToggleButton::with_label("Pin");
    pin_button.add_css_class("tab");
    pin_button.set_valign(gtk::Align::Center);

    let archive_button = gtk::Button::with_label("Archive");
    archive_button.add_css_class("tab");
    archive_button.set_valign(gtk::Align::Center);

    top_bar.append(&title_entry);
    top_bar.append(&daily_heading);
    top_bar.append(&mode_box);
    top_bar.append(&pin_button);
    top_bar.append(&archive_button);
    active_box.append(&top_bar);

    // Meta / tags row
    let tags_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    tags_row.add_css_class("notes-metabar");
    let tags_icon = label("TAGS", "group-header");
    let tags_entry = gtk::Entry::builder()
        .placeholder_text("Add tags (comma-separated, e.g. content, product, idea)")
        .build();
    tags_entry.add_css_class("tags-inline-entry");
    tags_entry.set_hexpand(true);
    let words_label = label("0 words", "library-meta");
    let save_label = label("Saved", "library-meta");
    tags_row.append(&tags_icon);
    tags_row.append(&tags_entry);
    tags_row.append(&words_label);
    tags_row.append(&save_label);
    active_box.append(&tags_row);

    // Formatting toolbar (shown in Edit & Split modes)
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    toolbar.add_css_class("notes-toolbar");
    let mut format_buttons: Vec<(&'static str, gtk::Button)> = Vec::new();
    for (cmd, text, tip) in [
        ("h1", "H1", "Heading 1"),
        ("h2", "H2", "Heading 2"),
        ("bold", "B", "Bold (Ctrl+B)"),
        ("italic", "I", "Italic (Ctrl+I)"),
        ("code", "</>", "Inline code / code block"),
        ("quote", "❝", "Blockquote"),
        ("list", "• List", "Bullet list"),
        ("check", "☑ Task", "Checklist item"),
        ("link", "Link", "Insert link"),
        ("image", "+ Image", "Insert image file (or Ctrl+V to paste)"),
    ] {
        let btn = gtk::Button::with_label(text);
        btn.add_css_class("fmt-btn");
        btn.set_tooltip_text(Some(tip));
        toolbar.append(&btn);
        format_buttons.push((cmd, btn));
    }
    let paste_hint = label(
        "Ctrl+V pastes screenshots · Ctrl+E toggles view",
        "library-meta",
    );
    paste_hint.set_hexpand(true);
    paste_hint.set_halign(gtk::Align::End);
    toolbar.append(&paste_hint);
    toolbar.set_visible(false);
    active_box.append(&toolbar);

    // Shared editor buffer (used by both Edit view and Split view)
    let editor_buffer = gtk::TextBuffer::new(None);

    // Reading surface
    let reading_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    reading_box.add_css_class("md-canvas");
    let reading_clamp = adw::Clamp::builder()
        .maximum_size(780)
        .tightening_threshold(600)
        .child(&reading_box)
        .build();
    let reading_scroll = scroll(&reading_clamp);

    // Edit surface
    let editor_view = gtk::TextView::builder()
        .buffer(&editor_buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .pixels_above_lines(2)
        .pixels_below_lines(4)
        .left_margin(24)
        .right_margin(24)
        .top_margin(18)
        .bottom_margin(24)
        .build();
    editor_view.add_css_class("notes-editor");

    let editor_clamp = adw::Clamp::builder()
        .maximum_size(820)
        .tightening_threshold(640)
        .child(&editor_view)
        .build();
    let editor_scroll = scroll(&editor_clamp);

    // Inline attachment thumbnail strip for Edit mode
    let attachments_strip = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    attachments_strip.set_margin_start(18);
    attachments_strip.set_margin_end(18);
    attachments_strip.set_margin_top(8);
    attachments_strip.set_margin_bottom(8);
    let attachments_scroll = gtk::ScrolledWindow::builder()
        .vscrollbar_policy(gtk::PolicyType::Never)
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .child(&attachments_strip)
        .build();
    attachments_scroll.add_css_class("attachments-bar");
    attachments_scroll.set_has_frame(false);
    attachments_scroll.set_vexpand(false);
    attachments_scroll.set_visible(false);

    let edit_container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    edit_container.set_vexpand(true);
    edit_container.append(&editor_scroll);
    edit_container.append(&attachments_scroll);

    // Split surface (editor left, live rendered reading right)
    let split_editor_view = gtk::TextView::builder()
        .buffer(&editor_buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .pixels_above_lines(2)
        .pixels_below_lines(4)
        .left_margin(18)
        .right_margin(18)
        .top_margin(16)
        .bottom_margin(20)
        .build();
    split_editor_view.add_css_class("notes-editor");
    let split_reading_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    split_reading_box.add_css_class("md-canvas");
    let split_pane = gtk::Paned::new(gtk::Orientation::Horizontal);
    split_pane.set_hexpand(true);
    split_pane.set_vexpand(true);
    split_pane.set_start_child(Some(&scroll(&split_editor_view)));
    split_pane.set_end_child(Some(&scroll(&split_reading_box)));
    split_pane.set_wide_handle(true);
    split_pane.set_position(520);

    let body_stack = gtk::Stack::new();
    body_stack.set_vexpand(true);
    body_stack.set_hexpand(true);
    body_stack.add_named(&reading_scroll, Some("reading"));
    body_stack.add_named(&edit_container, Some("edit"));
    body_stack.add_named(&split_pane, Some("split"));
    active_box.append(&body_stack);

    canvas_stack.add_named(&active_box, Some("active"));
    canvas_stack.set_visible_child_name("empty");

    root.append(&sidebar);
    root.append(&canvas_stack);

    let saved_mode = state::get_string("notes_mode")
        .as_deref()
        .map(ViewMode::parse)
        .unwrap_or(ViewMode::Reading);

    let ui = Rc::new(NotesUi {
        root,
        parent: parent.clone(),
        client,
        on_notify,
        on_notes_changed,
        library: RefCell::new(Vec::new()),
        daily: RefCell::new(BTreeMap::new()),
        filter: RefCell::new("all".to_string()),
        tag_filter: RefCell::new(None),
        active: RefCell::new(None),
        mode: Cell::new(saved_mode),
        loading: Cell::new(false),
        save_source: RefCell::new(None),
        count_label,
        search_entry,
        filter_buttons,
        tag_bar,
        tag_bar_scroll,
        list,
        canvas_stack,
        title_entry,
        daily_heading,
        tags_entry,
        tags_row,
        pin_button,
        archive_button,
        mode_reading,
        mode_split,
        mode_edit,
        toolbar,
        body_stack,
        reading_box,
        split_reading_box,
        editor_view,
        editor_buffer,
        split_editor_view,
        attachments_strip,
        attachments_scroll,
        words_label,
        save_label,
    });

    ui.wire(new_btn, empty_new, format_buttons);
    ui.apply_mode(saved_mode);
    ui
}

impl NotesUi {
    pub fn pane(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    fn wire(
        self: &Rc<Self>,
        new_btn: gtk::Button,
        empty_new: gtk::Button,
        format_buttons: Vec<(&'static str, gtk::Button)>,
    ) {
        for btn in [new_btn, empty_new] {
            let ui = Rc::clone(self);
            btn.connect_clicked(move |_| ui.create_new_note());
        }

        {
            let ui = Rc::clone(self);
            self.search_entry
                .connect_changed(move |_| ui.render_sidebar());
        }

        for (key, button) in self.filter_buttons.clone() {
            let ui = Rc::clone(self);
            button.connect_toggled(move |btn| {
                if !btn.is_active() {
                    return;
                }
                *ui.filter.borrow_mut() = key.clone();
                for (other_key, other) in &ui.filter_buttons {
                    other.set_active(other_key == &key);
                }
                ui.render_sidebar();
            });
        }

        {
            let ui = Rc::clone(self);
            self.list.connect_row_activated(move |_, row| {
                let name = row.widget_name().to_string();
                if let Some(date) = name.strip_prefix("daily:") {
                    ui.open_daily(date);
                } else if let Some(id) = name.strip_prefix("note:") {
                    ui.open_note(id);
                }
            });
        }

        // Mode toggles
        for (target_mode, btn) in [
            (ViewMode::Reading, self.mode_reading.clone()),
            (ViewMode::Split, self.mode_split.clone()),
            (ViewMode::Edit, self.mode_edit.clone()),
        ] {
            let ui = Rc::clone(self);
            btn.connect_toggled(move |b| {
                if b.is_active() && ui.mode.get() != target_mode {
                    ui.apply_mode(target_mode);
                }
            });
        }

        // Formatting buttons
        for (cmd, btn) in format_buttons {
            let ui = Rc::clone(self);
            btn.connect_clicked(move |_| {
                if cmd == "image" {
                    ui.pick_and_insert_image();
                } else {
                    ui.apply_format(cmd);
                }
            });
        }

        // Autosave triggers
        {
            let ui = Rc::clone(self);
            self.title_entry.connect_changed(move |_| ui.on_edited());
        }
        {
            let ui = Rc::clone(self);
            self.tags_entry.connect_changed(move |_| ui.on_edited());
        }
        {
            let ui = Rc::clone(self);
            self.editor_buffer.connect_changed(move |_| {
                if ui.loading.get() {
                    return;
                }
                markdown::apply_editor_highlighting(&ui.editor_buffer);
                ui.update_word_count();
                if ui.mode.get() == ViewMode::Split {
                    ui.render_preview_into(&ui.split_reading_box);
                }
                ui.render_attachments_strip();
                ui.on_edited();
            });
        }
        {
            let ui = Rc::clone(self);
            self.pin_button.connect_toggled(move |_| {
                if !ui.loading.get() {
                    ui.flush();
                }
            });
        }
        {
            let ui = Rc::clone(self);
            self.archive_button
                .connect_clicked(move |_| ui.toggle_archive());
        }

        // Keyboard shortcuts on both editor views (Ctrl+V pasted images, Ctrl+B/I/E)
        for view in [&self.editor_view, &self.split_editor_view] {
            let key_ctrl = gtk::EventControllerKey::new();
            key_ctrl.set_propagation_phase(gtk::PropagationPhase::Capture);
            let ui = Rc::clone(self);
            key_ctrl.connect_key_pressed(move |_, key, _, mods| {
                let ctrl = mods.contains(gtk::gdk::ModifierType::CONTROL_MASK);
                if !ctrl {
                    return glib::Propagation::Proceed;
                }
                match key {
                    gtk::gdk::Key::v | gtk::gdk::Key::V => {
                        if ui.try_paste_clipboard_image() {
                            return glib::Propagation::Stop;
                        }
                    }
                    gtk::gdk::Key::b | gtk::gdk::Key::B => {
                        ui.apply_format("bold");
                        return glib::Propagation::Stop;
                    }
                    gtk::gdk::Key::i | gtk::gdk::Key::I => {
                        ui.apply_format("italic");
                        return glib::Propagation::Stop;
                    }
                    gtk::gdk::Key::e | gtk::gdk::Key::E => {
                        ui.toggle_reading_edit();
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
                glib::Propagation::Proceed
            });
            view.add_controller(key_ctrl);
        }

        // Ctrl+E on the Notes studio root too (so switching from Reading -> Edit works)
        {
            let key_ctrl = gtk::EventControllerKey::new();
            let ui = Rc::clone(self);
            key_ctrl.connect_key_pressed(move |_, key, _, mods| {
                if mods.contains(gtk::gdk::ModifierType::CONTROL_MASK)
                    && matches!(key, gtk::gdk::Key::e | gtk::gdk::Key::E)
                {
                    ui.toggle_reading_edit();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            self.root.add_controller(key_ctrl);
        }
    }

    pub fn refresh(self: &Rc<Self>) {
        let result = match self.client.call("notes.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                (self.on_notify)(&error);
                return;
            }
        };
        *self.library.borrow_mut() = result["library"].as_array().cloned().unwrap_or_default();
        let mut daily_map = BTreeMap::new();
        if let Some(obj) = result["daily"].as_object() {
            for (date, body) in obj {
                if let Some(text) = body.as_str() {
                    if !text.trim().is_empty() {
                        daily_map.insert(date.clone(), text.to_string());
                    }
                }
            }
        }
        *self.daily.borrow_mut() = daily_map;
        self.render_tag_bar();
        self.render_sidebar();

        // Restore previously selected note if none active yet
        if self.active.borrow().is_none() {
            if let Some(saved) = state::get_string("notes_selected") {
                if let Some(date) = saved.strip_prefix("daily:") {
                    self.open_daily(date);
                } else if let Some(id) = saved.strip_prefix("note:") {
                    if self
                        .library
                        .borrow()
                        .iter()
                        .any(|n| n["id"].as_str() == Some(id))
                    {
                        self.open_note(id);
                    }
                }
            } else if let Some(first_id) = self
                .library
                .borrow()
                .iter()
                .find(|n| !n["archived"].as_bool().unwrap_or(false))
                .and_then(|n| n["id"].as_str())
                .map(str::to_string)
            {
                self.open_note(&first_id);
            }
        }
    }

    fn render_tag_bar(self: &Rc<Self>) {
        while let Some(child) = self.tag_bar.first_child() {
            self.tag_bar.remove(&child);
        }
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for note in self.library.borrow().iter() {
            if note["archived"].as_bool().unwrap_or(false) {
                continue;
            }
            if let Some(tags) = note["tags"].as_array() {
                for t in tags.iter().filter_map(Value::as_str) {
                    *counts.entry(t.to_string()).or_default() += 1;
                }
            }
        }
        if counts.is_empty() {
            self.tag_bar_scroll.set_visible(false);
            return;
        }
        self.tag_bar_scroll.set_visible(true);
        let selected = self.tag_filter.borrow().clone();
        if selected.is_some() {
            let clear = gtk::Button::with_label("× clear");
            clear.add_css_class("tag-pill");
            clear.add_css_class("tag-clear");
            let ui = Rc::clone(self);
            clear.connect_clicked(move |_| {
                *ui.tag_filter.borrow_mut() = None;
                ui.render_tag_bar();
                ui.render_sidebar();
            });
            self.tag_bar.append(&clear);
        }
        let mut entries: Vec<(String, usize)> = counts.into_iter().collect();
        entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (tag, _) in entries.into_iter().take(12) {
            let btn = gtk::ToggleButton::with_label(&format!("#{tag}"));
            btn.add_css_class("tag-pill");
            btn.set_active(selected.as_deref() == Some(tag.as_str()));
            let ui = Rc::clone(self);
            let tag_clone = tag.clone();
            btn.connect_toggled(move |b| {
                let next = if b.is_active() {
                    Some(tag_clone.clone())
                } else {
                    None
                };
                *ui.tag_filter.borrow_mut() = next;
                let ui_next = Rc::clone(&ui);
                glib::timeout_add_local_once(Duration::from_millis(1), move || {
                    ui_next.render_tag_bar();
                    ui_next.render_sidebar();
                });
            });
            self.tag_bar.append(&btn);
        }
    }

    fn render_sidebar(self: &Rc<Self>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let filter = self.filter.borrow().clone();
        let query = self.search_entry.text().trim().to_lowercase();
        let tag_filter = self.tag_filter.borrow().clone();
        let active = self.active.borrow().clone();

        if filter == "daily" {
            let mut days: Vec<(String, String)> = self
                .daily
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let today_key = Local::now().date_naive().to_string();
            if !days.iter().any(|(d, _)| d == &today_key) {
                days.push((today_key.clone(), String::new()));
            }
            days.sort_by(|a, b| b.0.cmp(&a.0));
            let mut shown = 0usize;
            for (date, body) in days {
                if !query.is_empty()
                    && !date.to_lowercase().contains(&query)
                    && !body.to_lowercase().contains(&query)
                {
                    continue;
                }
                shown += 1;
                let pretty = NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                    .map(|d| d.format("%a, %d %b %Y").to_string())
                    .unwrap_or_else(|_| date.clone());
                let title = if date == today_key {
                    format!("Today · {pretty}")
                } else {
                    pretty
                };
                let images = markdown::extract_images(&body);
                let snippet = if body.trim().is_empty() {
                    "Daily scratchpad (empty)".to_string()
                } else {
                    markdown::plain_snippet(&body, 95)
                };
                let row = self.build_sidebar_row(
                    &format!("daily:{date}"),
                    &title,
                    &snippet,
                    "DAILY",
                    &[],
                    images
                        .first()
                        .and_then(|(_, s)| markdown::resolve_asset_path(s)),
                    false,
                    active == Some(ActiveItem::Daily(date.clone())),
                );
                self.list.append(&row);
            }
            self.count_label.set_label(&format!("{shown}"));
            return;
        }

        let mut notes: Vec<Value> = self
            .library
            .borrow()
            .iter()
            .filter(|note| {
                let archived = note["archived"].as_bool().unwrap_or(false);
                let pinned = note["pinned"].as_bool().unwrap_or(false);
                let matches_filter = match filter.as_str() {
                    "pinned" => !archived && pinned,
                    "archived" => archived,
                    _ => !archived,
                };
                if !matches_filter {
                    return false;
                }
                if let Some(ref wanted_tag) = tag_filter {
                    let has_tag = note["tags"]
                        .as_array()
                        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(wanted_tag)));
                    if !has_tag {
                        return false;
                    }
                }
                if !query.is_empty() {
                    let title = note["title"].as_str().unwrap_or("").to_lowercase();
                    let body = note["body"].as_str().unwrap_or("").to_lowercase();
                    let tags: String = note["tags"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(Value::as_str)
                                .map(|t| format!("#{t}"))
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default()
                        .to_lowercase();
                    return title.contains(&query)
                        || body.contains(&query)
                        || tags.contains(&query);
                }
                true
            })
            .cloned()
            .collect();

        notes.sort_by(|a, b| {
            let p = b["pinned"]
                .as_bool()
                .unwrap_or(false)
                .cmp(&a["pinned"].as_bool().unwrap_or(false));
            if p != std::cmp::Ordering::Equal {
                return p;
            }
            b["updatedAt"]
                .as_i64()
                .unwrap_or(0)
                .cmp(&a["updatedAt"].as_i64().unwrap_or(0))
        });

        self.count_label.set_label(&format!("{}", notes.len()));
        if notes.is_empty() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_selectable(false);
            let empty = label("No matching notes", "library-meta");
            empty.set_margin_top(16);
            empty.set_margin_start(10);
            row.set_child(Some(&empty));
            self.list.append(&row);
            return;
        }

        for note in &notes {
            let id = note["id"].as_str().unwrap_or_default();
            let title = note["title"].as_str().unwrap_or("Untitled");
            let body = note["body"].as_str().unwrap_or("");
            let pinned = note["pinned"].as_bool().unwrap_or(false);
            let date_str = note["updatedAt"]
                .as_i64()
                .and_then(|ms| Local.timestamp_millis_opt(ms).single())
                .map(|m| m.format("%d %b").to_string())
                .unwrap_or_default();
            let tags: Vec<String> = note["tags"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .take(3)
                        .map(|t| format!("#{t}"))
                        .collect()
                })
                .unwrap_or_default();
            let images = markdown::extract_images(body);
            let thumb = images
                .first()
                .and_then(|(_, src)| markdown::resolve_asset_path(src));
            let snippet = if body.trim().is_empty() {
                "Empty note".to_string()
            } else {
                markdown::plain_snippet(body, 96)
            };
            let row = self.build_sidebar_row(
                &format!("note:{id}"),
                title,
                &snippet,
                &date_str,
                &tags,
                thumb,
                pinned,
                active == Some(ActiveItem::Library(id.to_string())),
            );
            self.list.append(&row);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_sidebar_row(
        &self,
        widget_name: &str,
        title: &str,
        snippet: &str,
        date_str: &str,
        tags: &[String],
        thumb: Option<PathBuf>,
        pinned: bool,
        selected: bool,
    ) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::new();
        row.add_css_class("note-card-row");
        if selected {
            row.add_css_class("note-card-active");
        }
        row.set_activatable(true);
        row.set_widget_name(widget_name);

        let outer = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        outer.set_margin_top(9);
        outer.set_margin_bottom(9);
        outer.set_margin_start(10);
        outer.set_margin_end(10);

        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        col.set_hexpand(true);

        let title_lbl = label(title, "note-row-title");
        title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title_lbl.set_lines(1);
        title_lbl.set_width_chars(1);
        col.append(&title_lbl);

        let snippet_lbl = label(snippet, "note-row-snippet");
        snippet_lbl.set_wrap(true);
        snippet_lbl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        snippet_lbl.set_lines(2);
        snippet_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        snippet_lbl.set_width_chars(1);
        col.append(&snippet_lbl);

        let mut meta_parts = Vec::new();
        if pinned {
            meta_parts.push("★".to_string());
        }
        if !date_str.is_empty() {
            meta_parts.push(date_str.to_string());
        }
        if !tags.is_empty() {
            meta_parts.push(tags.join(" "));
        }
        let meta_lbl = label(&meta_parts.join(" · "), "note-row-meta");
        meta_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        meta_lbl.set_width_chars(1);
        col.append(&meta_lbl);

        outer.append(&col);

        if let Some(path) = thumb {
            let img = gtk::Image::from_file(&path);
            img.set_pixel_size(48);
            img.set_valign(gtk::Align::Center);
            img.add_css_class("note-row-thumb");
            outer.append(&img);
        }

        row.set_child(Some(&outer));
        row
    }

    pub fn open_note(self: &Rc<Self>, id: &str) {
        self.flush();
        let note = self
            .library
            .borrow()
            .iter()
            .find(|n| n["id"].as_str() == Some(id))
            .cloned();
        let Some(note) = note else {
            return;
        };
        *self.active.borrow_mut() = Some(ActiveItem::Library(id.to_string()));
        state::set_str("notes_selected", &format!("note:{id}"));

        self.loading.set(true);
        self.title_entry.set_visible(true);
        self.daily_heading.set_visible(false);
        self.tags_row.set_visible(true);
        self.pin_button.set_visible(true);
        self.archive_button.set_visible(true);

        self.title_entry
            .set_text(note["title"].as_str().unwrap_or(""));
        let tags: String = note["tags"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        self.tags_entry.set_text(&tags);
        self.pin_button
            .set_active(note["pinned"].as_bool().unwrap_or(false));
        let archived = note["archived"].as_bool().unwrap_or(false);
        self.archive_button
            .set_label(if archived { "Restore" } else { "Archive" });
        let body = note["body"].as_str().unwrap_or("");
        self.editor_buffer.set_text(body);
        self.loading.set(false);

        markdown::apply_editor_highlighting(&self.editor_buffer);
        self.update_word_count();
        self.save_label.set_label("Saved");
        self.canvas_stack.set_visible_child_name("active");

        if body.trim().is_empty() && self.mode.get() == ViewMode::Reading {
            self.apply_mode(ViewMode::Edit);
        } else {
            self.render_current_views();
        }
        self.render_sidebar();
    }

    pub fn open_daily(self: &Rc<Self>, date: &str) {
        self.flush();
        // Ensure filter highlights Daily if triggered externally
        *self.filter.borrow_mut() = "daily".to_string();
        for (k, btn) in &self.filter_buttons {
            btn.set_active(k == "daily");
        }
        *self.active.borrow_mut() = Some(ActiveItem::Daily(date.to_string()));
        state::set_str("notes_selected", &format!("daily:{date}"));

        let body = self.daily.borrow().get(date).cloned().unwrap_or_default();
        let pretty = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map(|d| d.format("Daily Note · %A, %d %B %Y").to_string())
            .unwrap_or_else(|_| format!("Daily Note · {date}"));

        self.loading.set(true);
        self.title_entry.set_visible(false);
        self.daily_heading.set_visible(true);
        self.daily_heading.set_label(&pretty);
        self.tags_row.set_visible(false);
        self.pin_button.set_visible(false);
        self.archive_button.set_visible(false);
        self.editor_buffer.set_text(&body);
        self.loading.set(false);

        markdown::apply_editor_highlighting(&self.editor_buffer);
        self.update_word_count();
        self.save_label.set_label("Saved");
        self.canvas_stack.set_visible_child_name("active");
        if body.trim().is_empty() && self.mode.get() == ViewMode::Reading {
            self.apply_mode(ViewMode::Edit);
        } else {
            self.render_current_views();
        }
        self.render_sidebar();
    }

    pub fn create_new_note(self: &Rc<Self>) {
        self.flush();
        match self
            .client
            .call("notes.save", json!({"title": "Untitled note", "body": ""}))
        {
            Ok(result) => {
                *self.filter.borrow_mut() = "all".to_string();
                for (k, btn) in &self.filter_buttons {
                    btn.set_active(k == "all");
                }
                self.refresh();
                if let Some(id) = result["note"]["id"].as_str() {
                    self.open_note(id);
                    self.apply_mode(ViewMode::Edit);
                    self.title_entry.grab_focus();
                    self.title_entry.select_region(0, -1);
                }
                (self.on_notes_changed)();
            }
            Err(error) => (self.on_notify)(&error),
        }
    }

    fn apply_mode(self: &Rc<Self>, mode: ViewMode) {
        self.mode.set(mode);
        state::set_str("notes_mode", mode.as_str());
        self.mode_reading.set_active(mode == ViewMode::Reading);
        self.mode_split.set_active(mode == ViewMode::Split);
        self.mode_edit.set_active(mode == ViewMode::Edit);
        self.toolbar.set_visible(mode != ViewMode::Reading);
        self.body_stack.set_visible_child_name(mode.as_str());
        self.render_current_views();
        if mode == ViewMode::Edit {
            self.editor_view.grab_focus();
        } else if mode == ViewMode::Split {
            self.split_editor_view.grab_focus();
        }
    }

    fn toggle_reading_edit(self: &Rc<Self>) {
        let next = match self.mode.get() {
            ViewMode::Reading => ViewMode::Edit,
            ViewMode::Edit | ViewMode::Split => ViewMode::Reading,
        };
        self.apply_mode(next);
    }

    fn render_current_views(self: &Rc<Self>) {
        match self.mode.get() {
            ViewMode::Reading => self.render_preview_into(&self.reading_box),
            ViewMode::Split => self.render_preview_into(&self.split_reading_box),
            ViewMode::Edit => self.render_attachments_strip(),
        }
    }

    fn render_preview_into(self: &Rc<Self>, container: &gtk::Box) {
        let body = buffer_text(&self.editor_buffer);
        let ui_check = Rc::clone(self);
        let on_toggle_check = Rc::new(move |line_idx: usize| {
            let current = buffer_text(&ui_check.editor_buffer);
            let updated = markdown::toggle_checklist_line(&current, line_idx);
            ui_check.loading.set(true);
            ui_check.editor_buffer.set_text(&updated);
            ui_check.loading.set(false);
            markdown::apply_editor_highlighting(&ui_check.editor_buffer);
            ui_check.flush();
            ui_check.render_current_views();
        });
        let ui_img = Rc::clone(self);
        let on_open_image = Rc::new(move |path: PathBuf, alt: String| {
            ui_img.open_image_lightbox(&path, &alt);
        });
        markdown::render_to_box(&body, container, on_toggle_check, on_open_image);
    }

    fn render_attachments_strip(self: &Rc<Self>) {
        while let Some(child) = self.attachments_strip.first_child() {
            self.attachments_strip.remove(&child);
        }
        let body = buffer_text(&self.editor_buffer);
        let images = markdown::extract_images(&body);
        if images.is_empty() {
            self.attachments_scroll.set_visible(false);
            return;
        }
        let mut added = 0usize;
        for (alt, src) in images {
            let Some(path) = markdown::resolve_asset_path(&src) else {
                continue;
            };
            added += 1;
            let card = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            card.add_css_class("attachment-chip");
            let img = gtk::Image::from_file(&path);
            img.set_pixel_size(40);
            img.add_css_class("note-row-thumb");
            let lbl = label(if alt.is_empty() { "image" } else { &alt }, "library-meta");
            lbl.set_valign(gtk::Align::Center);
            card.append(&img);
            card.append(&lbl);
            let click = gtk::GestureClick::new();
            let ui = Rc::clone(self);
            let path_clone = path.clone();
            let alt_clone = alt.clone();
            click.connect_released(move |_, _, _, _| {
                ui.open_image_lightbox(&path_clone, &alt_clone);
            });
            card.add_controller(click);
            self.attachments_strip.append(&card);
        }
        self.attachments_scroll.set_visible(added > 0);
    }

    fn open_image_lightbox(&self, path: &PathBuf, alt: &str) {
        let dialog = gtk::Window::builder()
            .title(if alt.is_empty() { "Image" } else { alt })
            .default_width(920)
            .default_height(680)
            .transient_for(&self.parent)
            .modal(true)
            .decorated(false)
            .build();
        dialog.add_css_class("dialog");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_margin_top(14);
        root.set_margin_bottom(14);
        root.set_margin_start(16);
        root.set_margin_end(16);

        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = label(
            if alt.is_empty() {
                path.file_name().and_then(|n| n.to_str()).unwrap_or("Image")
            } else {
                alt
            },
            "card-title",
        );
        title.set_hexpand(true);
        let close = gtk::Button::with_label("×");
        close.add_css_class("window-close");
        top.append(&title);
        top.append(&close);
        root.append(&top);

        let picture = gtk::Picture::for_filename(path);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_hexpand(true);
        picture.set_vexpand(true);
        root.append(&picture);

        dialog.set_child(Some(&root));
        let dlg = dialog.clone();
        close.connect_clicked(move |_| dlg.close());
        let dlg = dialog.clone();
        shortcuts::bind_back(&dialog, Rc::new(move || dlg.close()));
        dialog.present();
    }

    fn try_paste_clipboard_image(self: &Rc<Self>) -> bool {
        let Some(display) = gtk::gdk::Display::default() else {
            return false;
        };
        let clipboard = display.clipboard();
        let formats = clipboard.formats();
        if !formats.contains_type(gtk::gdk::Texture::static_type())
            && !formats.contain_mime_type("image/png")
            && !formats.contain_mime_type("image/jpeg")
            && !formats.contain_mime_type("image/webp")
        {
            return false;
        }
        let ui = Rc::clone(self);
        clipboard.read_texture_async(gtk::gio::Cancellable::NONE, move |res| match res {
            Ok(Some(texture)) => {
                let bytes = texture.save_to_png_bytes();
                ui.save_and_insert_image("png", "pasted image", bytes.as_ref());
            }
            Ok(None) => {}
            Err(error) => (ui.on_notify)(&format!("Could not paste image: {error}")),
        });
        true
    }

    fn pick_and_insert_image(self: &Rc<Self>) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Images (PNG, JPEG, WebP, GIF)"));
        filter.add_mime_type("image/png");
        filter.add_mime_type("image/jpeg");
        filter.add_mime_type("image/webp");
        filter.add_mime_type("image/gif");
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);

        let dialog = gtk::FileDialog::builder()
            .title("Insert Image into Note")
            .filters(&filters)
            .build();
        let ui = Rc::clone(self);
        dialog.open(
            Some(&self.parent),
            gtk::gio::Cancellable::NONE,
            move |res| {
                let Ok(file) = res else { return };
                let Some(path) = file.path() else { return };
                match fs::read(&path) {
                    Ok(bytes) => {
                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png");
                        let alt = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
                        ui.save_and_insert_image(ext, alt, &bytes);
                    }
                    Err(error) => (ui.on_notify)(&format!("Could not read image: {error}")),
                }
            },
        );
    }

    fn save_and_insert_image(self: &Rc<Self>, ext: &str, alt: &str, bytes: &[u8]) {
        match saturn_core::save_asset_to(&saturn_core::data_dir(), ext, bytes) {
            Ok(rel_path) => {
                let snippet = format!("\n![{alt}]({rel_path})\n");
                let mut iter = self
                    .editor_buffer
                    .iter_at_mark(&self.editor_buffer.get_insert());
                self.editor_buffer.insert(&mut iter, &snippet);
                self.flush();
                (self.on_notify)("Image inserted");
            }
            Err(error) => (self.on_notify)(&format!("Could not save image: {error}")),
        }
    }

    fn apply_format(&self, cmd: &str) {
        let buf = &self.editor_buffer;
        if let Some((mut start, mut end)) = buf.selection_bounds() {
            let selected = buf.text(&start, &end, true).to_string();
            let replacement = match cmd {
                "bold" => format!("**{selected}**"),
                "italic" => format!("*{selected}*"),
                "code" => {
                    if selected.contains('\n') {
                        format!("```\n{selected}\n```")
                    } else {
                        format!("`{selected}`")
                    }
                }
                "h1" => format!("# {selected}"),
                "h2" => format!("## {selected}"),
                "quote" => format!("> {selected}"),
                "list" => format!("- {selected}"),
                "check" => format!("- [ ] {selected}"),
                "link" => format!("[{selected}](https://)"),
                _ => selected,
            };
            buf.delete(&mut start, &mut end);
            buf.insert(&mut start, &replacement);
        } else {
            let mut iter = buf.iter_at_mark(&buf.get_insert());
            let snippet = match cmd {
                "h1" => "\n# ",
                "h2" => "\n## ",
                "bold" => "**bold**",
                "italic" => "*italic*",
                "code" => "`code`",
                "quote" => "\n> ",
                "list" => "\n- ",
                "check" => "\n- [ ] ",
                "link" => "[label](https://)",
                _ => "",
            };
            buf.insert(&mut iter, snippet);
        }
        if self.mode.get() == ViewMode::Edit {
            self.editor_view.grab_focus();
        } else if self.mode.get() == ViewMode::Split {
            self.split_editor_view.grab_focus();
        }
    }

    fn update_word_count(&self) {
        let text = buffer_text(&self.editor_buffer);
        let words = text.split_whitespace().count();
        self.words_label.set_label(&format!("{words} words"));
    }

    fn on_edited(self: &Rc<Self>) {
        if self.loading.get() || self.active.borrow().is_none() {
            return;
        }
        self.save_label.set_label("Saving…");
        if let Some(source) = self.save_source.borrow_mut().take() {
            source.remove();
        }
        let ui = Rc::clone(self);
        let source = glib::timeout_add_local_once(Duration::from_millis(650), move || {
            ui.save_active();
            *ui.save_source.borrow_mut() = None;
        });
        *self.save_source.borrow_mut() = Some(source);
    }

    pub fn flush(self: &Rc<Self>) {
        if let Some(source) = self.save_source.borrow_mut().take() {
            source.remove();
            self.save_active();
        } else if self.save_label.label().as_str() == "Saving…" {
            self.save_active();
        }
    }

    fn save_active(self: &Rc<Self>) {
        let Some(active) = self.active.borrow().clone() else {
            return;
        };
        let body = buffer_text(&self.editor_buffer);
        match active {
            ActiveItem::Library(id) => {
                let title = self.title_entry.text().trim().to_string();
                let title = if title.is_empty() {
                    "Untitled note".to_string()
                } else {
                    title
                };
                let tags: Vec<String> = self
                    .tags_entry
                    .text()
                    .split(',')
                    .map(|t| t.trim().trim_start_matches('#').to_lowercase())
                    .filter(|t| !t.is_empty())
                    .collect();
                let pinned = self.pin_button.is_active();
                match self.client.call(
                    "notes.save",
                    json!({
                        "id": id,
                        "title": title,
                        "body": body,
                        "tags": tags,
                        "pinned": pinned
                    }),
                ) {
                    Ok(res) => {
                        if let Some(saved) = res.get("note") {
                            let mut list = self.library.borrow_mut();
                            if let Some(existing) = list.iter_mut().find(|n| n["id"] == id) {
                                *existing = saved.clone();
                            }
                        }
                        self.save_label.set_label("Saved");
                        self.render_tag_bar();
                        self.render_sidebar();
                        (self.on_notes_changed)();
                    }
                    Err(error) => {
                        self.save_label.set_label("Save failed");
                        (self.on_notify)(&error);
                    }
                }
            }
            ActiveItem::Daily(date) => {
                match self
                    .client
                    .call("notes.daily", json!({"date": date, "body": body}))
                {
                    Ok(_) => {
                        if body.trim().is_empty() {
                            self.daily.borrow_mut().remove(&date);
                        } else {
                            self.daily.borrow_mut().insert(date, body);
                        }
                        self.save_label.set_label("Saved");
                        self.render_sidebar();
                        (self.on_notes_changed)();
                    }
                    Err(error) => {
                        self.save_label.set_label("Save failed");
                        (self.on_notify)(&error);
                    }
                }
            }
        }
    }

    fn toggle_archive(self: &Rc<Self>) {
        self.flush();
        let Some(ActiveItem::Library(id)) = self.active.borrow().clone() else {
            return;
        };
        let is_archived = self
            .library
            .borrow()
            .iter()
            .find(|n| n["id"].as_str() == Some(id.as_str()))
            .and_then(|n| n["archived"].as_bool())
            .unwrap_or(false);
        let method = if is_archived {
            "notes.restore"
        } else {
            "notes.archive"
        };
        match self.client.call(method, json!({"id": id})) {
            Ok(_) => {
                *self.active.borrow_mut() = None;
                self.canvas_stack.set_visible_child_name("empty");
                self.refresh();
                (self.on_notes_changed)();
                (self.on_notify)(if is_archived {
                    "Note restored"
                } else {
                    "Note archived"
                });
            }
            Err(error) => (self.on_notify)(&error),
        }
    }
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class(class);
    label.set_xalign(0.0);
    label
}

fn scroll(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(child)
        .build();
    scroll.set_has_frame(false);
    scroll
}

fn buffer_text(buffer: &gtk::TextBuffer) -> String {
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), true)
        .to_string()
}
