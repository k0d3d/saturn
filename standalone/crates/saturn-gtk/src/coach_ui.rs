//! The Coach window: sources, player, transcript, moments and conversation.

use crate::rpc::RpcClient;
use crate::state;
use gtk::prelude::*;
use gtk::{gio, glib};
use saturn_core::coach::MomentClip;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Player {
    Idle,
    Resolving,
    Preparing,
    Seeking,
    Downloading,
    Ready,
    Failed,
}

#[derive(Clone, Copy)]
struct Moment {
    start: f64,
    end: f64,
}

pub struct CoachUi {
    pane: gtk::Box,
    parent: gtk::Window,
    on_close: Rc<dyn Fn()>,
    client: RpcClient,
    shelf: gtk::ListBox,
    kept: gtk::ListBox,
    shelf_stack: gtk::Stack,
    sources_tab: gtk::ToggleButton,
    kept_tab: gtk::ToggleButton,
    title: gtk::Label,
    status: gtk::Label,
    progress: gtk::ProgressBar,
    video: gtk::Video,
    transcript: gtk::TextBuffer,
    moments: gtk::ListBox,
    conversation: gtk::TextBuffer,
    ask: gtk::Entry,
    analyse: gtk::Button,
    pause: gtk::Button,
    open_youtube: gtk::Button,
    selected: RefCell<Option<String>>,
    detail: RefCell<Value>,
    pending: RefCell<bool>,
    revision: RefCell<String>,
    media: RefCell<Option<gtk::MediaFile>>,
    player: Cell<Player>,
    since: Cell<Instant>,
    target: Cell<Option<Moment>>,
    clip: RefCell<Option<MomentClip>>,
    player_message: gtk::Label,
    spinner: gtk::Spinner,
    video_spinner: gtk::Spinner,
    moment_rows: RefCell<Vec<(String, gtk::ListBoxRow)>>,
    active_moment: RefCell<Option<String>>,
    status_hold: Cell<Option<Instant>>,
    busy: Cell<bool>,
}

pub fn build(parent: &gtk::Window, client: RpcClient, on_close: Rc<dyn Fn()>) -> Rc<CoachUi> {
    let pane = gtk::Box::new(gtk::Orientation::Vertical, 0);
    pane.add_css_class("dialog");
    pane.add_css_class("coach-pane");
    pane.set_vexpand(true);

    let close = gtk::Button::with_label("×");
    close.add_css_class("window-close");
    let status = gtk::Label::new(Some("Ready"));
    status.add_css_class("card-count");
    let spinner = gtk::Spinner::new();
    spinner.set_size_request(16, 16);
    spinner.add_css_class("coach-spinner");
    spinner.set_visible(false);
    let add = gtk::Button::with_label("+ Add source");
    add.add_css_class("tab");
    let analyse = gtk::Button::with_label("Resume review");
    analyse.add_css_class("tab");
    let pause = gtk::Button::with_label("Pause");
    pause.add_css_class("tab");
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    header.set_margin_top(14);
    header.set_margin_bottom(8);
    header.set_margin_start(22);
    header.set_margin_end(16);
    header.append(&status);
    header.append(&spinner);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);
    header.append(&add);
    header.append(&analyse);
    header.append(&pause);
    header.append(&close);
    pane.append(&header);

    // Source shelf.
    let sources_tab = gtk::ToggleButton::with_label("Sources");
    sources_tab.add_css_class("filter-tab");
    sources_tab.set_active(true);
    let kept_tab = gtk::ToggleButton::with_label("Kept");
    kept_tab.add_css_class("filter-tab");
    let shelf_tabs = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    shelf_tabs.append(&sources_tab);
    shelf_tabs.append(&kept_tab);
    let shelf = gtk::ListBox::new();
    shelf.set_selection_mode(gtk::SelectionMode::Single);
    let kept = gtk::ListBox::new();
    kept.set_selection_mode(gtk::SelectionMode::Single);
    let shelf_stack = gtk::Stack::new();
    shelf_stack.set_vexpand(true);
    shelf_stack.add_named(&scroll(&shelf), Some("sources"));
    shelf_stack.add_named(&scroll(&kept), Some("kept"));
    let shelf_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    shelf_box.set_margin_top(14);
    shelf_box.set_margin_bottom(14);
    shelf_box.set_margin_start(16);
    shelf_box.set_margin_end(10);
    shelf_box.append(&shelf_tabs);
    shelf_box.append(&shelf_stack);
    shelf_box.set_width_request(250);

    // Centre: player and transcript.
    let title = gtk::Label::new(Some("Choose a source"));
    title.add_css_class("card-title");
    title.set_xalign(0.0);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_width_chars(1);
    title.set_hexpand(true);
    let open_youtube = gtk::Button::with_label("Open on YouTube ↗");
    open_youtube.add_css_class("preset");
    let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    title_row.append(&title);
    title_row.append(&open_youtube);
    let video = gtk::Video::new();
    let video_overlay = gtk::Overlay::new();
    video_overlay.set_child(Some(&video));
    let video_spinner = gtk::Spinner::new();
    video_spinner.set_size_request(32, 32);
    video_spinner.add_css_class("coach-spinner");
    video_spinner.set_halign(gtk::Align::Center);
    video_spinner.set_valign(gtk::Align::Center);
    video_spinner.set_visible(false);
    video_overlay.add_overlay(&video_spinner);
    video.set_vexpand(false);
    video.set_size_request(-1, 340);
    video.set_autoplay(false);
    let player_message = label("", "library-meta");
    player_message.set_wrap(true);
    player_message.set_visible(false);
    let transcript = gtk::TextBuffer::new(None);
    let transcript_view = gtk::TextView::builder()
        .buffer(&transcript)
        .editable(false)
        .wrap_mode(gtk::WrapMode::Word)
        .build();
    transcript_view.add_css_class("editor");
    let centre = gtk::Box::new(gtk::Orientation::Vertical, 10);
    centre.set_hexpand(true);
    centre.set_margin_top(14);
    centre.set_margin_bottom(14);
    centre.set_margin_start(8);
    centre.set_margin_end(8);
    centre.append(&title_row);
    centre.append(&video_overlay);
    centre.append(&player_message);
    centre.append(&scroll(&transcript_view));

    // Right: moments and conversation.
    let moments_tab = gtk::ToggleButton::with_label("Moments");
    moments_tab.add_css_class("filter-tab");
    moments_tab.set_active(true);
    let conversation_tab = gtk::ToggleButton::with_label("Conversation");
    conversation_tab.add_css_class("filter-tab");
    let right_tabs = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    right_tabs.append(&moments_tab);
    right_tabs.append(&conversation_tab);
    let moments = gtk::ListBox::new();
    moments.set_selection_mode(gtk::SelectionMode::None);
    let conversation = gtk::TextBuffer::new(None);
    let conversation_view = gtk::TextView::builder()
        .buffer(&conversation)
        .editable(false)
        .wrap_mode(gtk::WrapMode::Word)
        .build();
    conversation_view.add_css_class("editor");
    let ask = gtk::Entry::builder()
        .placeholder_text("Ask about this source…")
        .build();
    ask.add_css_class("add-entry");
    let conversation_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    conversation_page.append(&scroll(&conversation_view));
    conversation_page.append(&ask);
    let right_stack = gtk::Stack::new();
    right_stack.set_vexpand(true);
    right_stack.add_named(&scroll(&moments), Some("moments"));
    right_stack.add_named(&conversation_page, Some("conversation"));
    let right_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    right_box.set_width_request(350);
    right_box.set_margin_top(14);
    right_box.set_margin_bottom(14);
    right_box.set_margin_start(8);
    right_box.set_margin_end(14);
    right_box.append(&right_tabs);
    right_box.append(&right_stack);

    let progress = gtk::ProgressBar::new();
    progress.set_show_text(false);
    let split = gtk::Paned::new(gtk::Orientation::Horizontal);
    split.set_start_child(Some(&centre));
    split.set_end_child(Some(&right_box));
    split.set_position(820);
    split.set_resize_start_child(true);
    split.set_shrink_start_child(false);
    let outer = gtk::Paned::new(gtk::Orientation::Horizontal);
    outer.set_start_child(Some(&shelf_box));
    outer.set_end_child(Some(&split));
    outer.set_position(250);
    outer.set_resize_start_child(false);
    outer.set_shrink_start_child(false);
    outer.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("saturn-root");
    root.append(&outer);
    root.append(&progress);
    pane.append(&root);

    let ui = Rc::new(CoachUi {
        pane: pane.clone(),
        parent: parent.clone(),
        on_close,
        client,
        shelf,
        kept,
        shelf_stack,
        sources_tab: sources_tab.clone(),
        kept_tab: kept_tab.clone(),
        title,
        status,
        progress,
        video,
        transcript,
        moments,
        conversation,
        ask,
        analyse,
        pause,
        open_youtube,
        selected: RefCell::new(None),
        detail: RefCell::new(Value::Null),
        pending: RefCell::new(false),
        revision: RefCell::new(String::new()),
        media: RefCell::new(None),
        player: Cell::new(Player::Idle),
        since: Cell::new(Instant::now()),
        target: Cell::new(None),
        clip: RefCell::new(None),
        player_message,
        spinner,
        video_spinner,
        moment_rows: RefCell::new(Vec::new()),
        active_moment: RefCell::new(None),
        status_hold: Cell::new(None),
        busy: Cell::new(false),
    });

    {
        let ui = Rc::clone(&ui);
        sources_tab.connect_toggled(move |button| {
            if button.is_active() {
                ui.shelf_stack.set_visible_child_name("sources");
                ui.kept_tab.set_active(false);
                state::set_str("coach_shelf", "sources");
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        kept_tab.connect_toggled(move |button| {
            if button.is_active() {
                ui.shelf_stack.set_visible_child_name("kept");
                ui.sources_tab.set_active(false);
                state::set_str("coach_shelf", "kept");
                ui.refresh_kept();
            }
        });
    }
    {
        let right_stack = right_stack.clone();
        let conversation_tab = conversation_tab.clone();
        moments_tab.connect_toggled(move |button| {
            if button.is_active() {
                right_stack.set_visible_child_name("moments");
                conversation_tab.set_active(false);
                state::set_str("coach_right", "moments");
            }
        });
    }
    {
        let right_stack = right_stack.clone();
        let moments_tab = moments_tab.clone();
        conversation_tab.connect_toggled(move |button| {
            if button.is_active() {
                right_stack.set_visible_child_name("conversation");
                moments_tab.set_active(false);
                state::set_str("coach_right", "conversation");
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        ui.shelf.clone().connect_row_activated(move |_, row| {
            let id = row.widget_name().to_string();
            if !id.is_empty() {
                ui.select(&id);
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        ui.kept.clone().connect_row_activated(move |_, row| {
            let id = row.widget_name().to_string();
            if !id.is_empty() {
                ui.select(&id);
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        add.connect_clicked(move |_| ui.add_dialog());
    }
    {
        let ui = Rc::clone(&ui);
        ui.analyse.clone().connect_clicked(move |_| ui.resume());
    }
    {
        let ui = Rc::clone(&ui);
        ui.pause.clone().connect_clicked(move |_| ui.pause());
    }
    {
        let ui = Rc::clone(&ui);
        ui.open_youtube.clone().connect_clicked(move |_| {
            let detail = ui.detail.borrow();
            if let Some(origin) = detail.get("origin").and_then(Value::as_str) {
                let _ = Command::new("xdg-open").arg(origin).spawn();
            }
        });
    }
    {
        let ui = Rc::clone(&ui);
        ui.ask.clone().connect_activate(move |entry| ui.ask(entry));
    }
    {
        let on_close = Rc::clone(&ui.on_close);
        close.connect_clicked(move |_| on_close());
    }

    {
        let ui = Rc::clone(&ui);
        glib::timeout_add_seconds_local(2, move || {
            if ui.pane.is_mapped() {
                ui.refresh_shelf();
                ui.refresh_status();
            }
            glib::ControlFlow::Continue
        });
    }

    {
        let ui = Rc::clone(&ui);
        glib::timeout_add_local(Duration::from_millis(150), move || {
            if ui.pane.is_mapped() {
                ui.tick_player();
            }
            glib::ControlFlow::Continue
        });
    }
    {
        let ui = Rc::clone(&ui);
        ui.pane.clone().connect_unmap(move |_| {
            if let Some(media) = ui.media.borrow().as_ref() {
                media.pause();
            }
        });
    }
    if state::get_string("coach_shelf").as_deref() == Some("kept") {
        kept_tab.set_active(true);
        ui.shelf_stack.set_visible_child_name("kept");
        sources_tab.set_active(false);
    }
    if state::get_string("coach_right").as_deref() == Some("conversation") {
        conversation_tab.set_active(true);
        right_stack.set_visible_child_name("conversation");
        moments_tab.set_active(false);
    }
    ui
}

impl CoachUi {
    pub fn pane(&self) -> &gtk::Box {
        &self.pane
    }

    pub fn refresh(self: &Rc<Self>) {
        self.refresh_shelf();
        self.refresh_kept();
        self.refresh_status();
        if let Some(id) = state::get_string("coach_source") {
            self.select(&id);
        }
    }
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

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class(class);
    label.set_xalign(0.0);
    label
}

impl CoachUi {
    fn refresh_shelf(self: &Rc<Self>) {
        let Ok(value) = self.client.call("coach.list", json!({})) else {
            return;
        };
        while let Some(child) = self.shelf.first_child() {
            self.shelf.remove(&child);
        }
        let sources = value["sources"].as_array().cloned().unwrap_or_default();
        let pending = self.pending.replace(false);
        for source in &sources {
            let id = source["id"].as_str().unwrap_or_default().to_string();
            let row = gtk::ListBoxRow::new();
            row.set_activatable(true);
            row.set_widget_name(&id);
            let line = gtk::Box::new(gtk::Orientation::Vertical, 2);
            line.set_margin_top(8);
            line.set_margin_bottom(8);
            line.set_margin_start(8);
            line.set_margin_end(8);
            let title = label(
                source["title"].as_str().unwrap_or("Untitled"),
                "library-title",
            );
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title.set_width_chars(1);
            title.set_hexpand(true);
            line.append(&title);
            let status = source["status"].as_str().unwrap_or("");
            let kept = source["kept"].as_i64().unwrap_or(0);
            let meta = if kept > 0 {
                format!("{status} · {kept} kept")
            } else {
                status.to_string()
            };
            line.append(&label(&meta, "library-meta"));
            row.set_child(Some(&line));
            self.shelf.append(&row);
        }
        if sources.is_empty() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_child(Some(&label(
                "No sources yet. Add a video or a book.",
                "library-meta",
            )));
            self.shelf.append(&row);
        }
        self.status
            .set_label(value["status"]["message"].as_str().unwrap_or("Ready"));
        if pending {
            if let Some(source) = sources.first() {
                if let Some(id) = source["id"].as_str() {
                    self.select(id);
                }
            }
        }
    }

    fn refresh_kept(self: &Rc<Self>) {
        let Ok(value) = self.client.call("coach.kept", json!({})) else {
            return;
        };
        while let Some(child) = self.kept.first_child() {
            self.kept.remove(&child);
        }
        let groups = value["groups"].as_array().cloned().unwrap_or_default();
        for group in groups {
            let id = group["id"].as_str().unwrap_or_default().to_string();
            let header = gtk::ListBoxRow::new();
            header.set_activatable(false);
            header.set_child(Some(&label(
                group["title"].as_str().unwrap_or("Source"),
                "group-header",
            )));
            self.kept.append(&header);
            for item in group["guidance"].as_array().cloned().unwrap_or_default() {
                let row = gtk::ListBoxRow::new();
                row.set_activatable(true);
                row.set_widget_name(&id);
                let text = item["title"].as_str().unwrap_or("Moment");
                let label = label(text, "library-title");
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_width_chars(1);
                label.set_margin_top(4);
                label.set_margin_bottom(4);
                label.set_margin_start(8);
                label.set_margin_end(8);
                row.set_child(Some(&label));
                self.kept.append(&row);
            }
        }
        if self.kept.first_child().is_none() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_child(Some(&label(
                "Keep a moment and it lands here.",
                "library-meta",
            )));
            self.kept.append(&row);
        }
    }

    fn select(self: &Rc<Self>, id: &str) {
        let Ok(detail) = self.client.call("coach.detail", json!({"id": id})) else {
            return;
        };
        let changed = self.selected.borrow().as_deref() != Some(id);
        if changed {
            self.clear_media();
            self.target.set(None);
            self.set_player(Player::Idle, "");
        }
        *self.selected.borrow_mut() = Some(id.to_string());
        state::set_str("coach_source", id);
        for index in 0..self.shelf.observe_children().n_items() {
            if let Some(row) = self.shelf.row_at_index(index as i32) {
                if row.widget_name().as_str() == id {
                    self.shelf.select_row(Some(&row));
                    break;
                }
            }
        }
        *self.detail.borrow_mut() = detail;
        *self.revision.borrow_mut() = String::new();
        let saved_active = state::get_string("coach_active_moment");
        let valid = saved_active.clone().is_some_and(|id| {
            self.detail.borrow()["guidance"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item["id"].as_str() == Some(&id)))
        });
        self.set_active_moment(if valid { saved_active.as_deref() } else { None });
        self.render_detail();
        if changed && self.detail.borrow()["kind"].as_str() == Some("youtube") {
            self.set_player(Player::Resolving, "Loading video…");
            if self.client.call("coach.play", json!({"id": id})).is_err() {
                self.player_failed();
            }
        }
    }

    fn render_detail(self: &Rc<Self>) {
        let detail = self.detail.borrow().clone();
        if detail.is_null() {
            return;
        }
        let detail = &detail;
        let id = detail["id"].as_str().unwrap_or_default();
        let revision = format!(
            "{}|{}|{}|{}",
            detail["status"].as_str().unwrap_or(""),
            detail["completed"].as_i64().unwrap_or(0),
            detail["guidance"].as_array().map(Vec::len).unwrap_or(0),
            detail["conversation"].as_array().map(Vec::len).unwrap_or(0)
        );
        *self.revision.borrow_mut() = revision.clone();
        self.title
            .set_label(detail["title"].as_str().unwrap_or("Coach"));
        let mut text = String::new();
        for passage in detail["passages"].as_array().cloned().unwrap_or_default() {
            let body = passage["text"].as_str().unwrap_or("");
            if let Some(start) = passage["start"].as_f64() {
                if detail["kind"].as_str() == Some("youtube") {
                    text.push_str(&format!("{}  {}\n\n", clock(start), body));
                    continue;
                }
            }
            if let Some(label) = passage["label"].as_str().filter(|label| !label.is_empty()) {
                text.push_str(&format!("{label} · {body}\n\n"));
            } else {
                text.push_str(&format!("{body}\n\n"));
            }
        }
        self.transcript.set_text(&text);
        while let Some(child) = self.moments.first_child() {
            self.moments.remove(&child);
        }
        self.moment_rows.borrow_mut().clear();
        let youtube = detail["kind"].as_str() == Some("youtube");
        for item in detail["guidance"].as_array().cloned().unwrap_or_default() {
            if item["dismissed"].as_bool().unwrap_or(false) {
                continue;
            }
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
            card.set_margin_top(8);
            card.set_margin_bottom(8);
            card.set_margin_start(8);
            card.set_margin_end(8);
            card.append(&label(
                item["title"].as_str().unwrap_or("Moment"),
                "library-title",
            ));
            let body = label(item["body"].as_str().unwrap_or(""), "task-meta");
            body.set_wrap(true);
            body.set_width_chars(36);
            body.set_max_width_chars(36);
            card.append(&body);
            card.append(&label("WHY THIS FITS YOU", "why-heading"));
            let why = label(item["why"].as_str().unwrap_or(""), "why-text");
            why.set_wrap(true);
            why.set_width_chars(36);
            why.set_max_width_chars(36);
            card.append(&why);
            let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let keep = gtk::Button::with_label(if item["kept"].as_bool().unwrap_or(false) {
                "Kept"
            } else {
                "Keep"
            });
            keep.add_css_class("preset");
            let skip = gtk::Button::with_label("Not relevant");
            skip.add_css_class("preset");
            let watch = gtk::Button::with_label("Watch moment");
            watch.add_css_class("preset");
            actions.append(&keep);
            actions.append(&skip);
            if youtube {
                actions.append(&watch);
            }
            card.append(&actions);
            row.set_child(Some(&card));
            self.moments.append(&row);
            if let Some(guidance) = item["id"].as_str() {
                self.moment_rows
                    .borrow_mut()
                    .push((guidance.to_string(), row.clone()));
            }
            let ui = Rc::clone(self);
            let guidance = item["id"].as_str().unwrap_or_default().to_string();
            keep.connect_clicked(move |_| ui.feedback(&guidance, "keep"));
            let ui = Rc::clone(self);
            let guidance = item["id"].as_str().unwrap_or_default().to_string();
            skip.connect_clicked(move |_| ui.feedback(&guidance, "dismiss"));
            if youtube {
                let ui = Rc::clone(self);
                let start = item["first"]
                    .as_i64()
                    .and_then(|index| {
                        detail["passages"]
                            .as_array()
                            .and_then(|passages| passages.get(index as usize))
                            .and_then(|passage| passage["start"].as_f64())
                    })
                    .unwrap_or(0.0);
                let guidance = item["id"].as_str().unwrap_or_default().to_string();
                let end = item["last"]
                    .as_u64()
                    .and_then(|i| detail["passages"].get(i as usize))
                    .and_then(|p| p["end"].as_f64())
                    .filter(|end| *end > start)
                    .unwrap_or(start + 30.0);
                watch.connect_clicked(move |_| ui.watch(&guidance, Moment { start, end }));
            }
        }
        if self.moments.first_child().is_none() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_child(Some(&label(
                "No moments yet. Resume the review to look for advice.",
                "library-meta",
            )));
            self.moments.append(&row);
        }
        let active = self.active_moment.borrow().clone();
        self.set_active_moment(active.as_deref());
        let mut chat = String::new();
        for item in detail["conversation"]
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            let role = item["role"].as_str().unwrap_or("assistant");
            chat.push_str(&format!(
                "{}: {}\n\n",
                if role == "user" { "You" } else { "Coach" },
                item["text"].as_str().unwrap_or("")
            ));
        }
        self.conversation.set_text(&chat);
        let completed = detail["completed"].as_i64().unwrap_or(0) as f64;
        let total = detail["total"].as_i64().unwrap_or(0).max(1) as f64;
        self.progress
            .set_fraction((completed / total).clamp(0.0, 1.0));
        let status = detail["status"].as_str().unwrap_or("ready");
        self.analyse.set_sensitive(status != "running");
        self.pause.set_sensitive(status == "running");
        let youtube = detail["kind"].as_str() == Some("youtube");
        self.video.set_visible(youtube);
        self.open_youtube.set_visible(youtube);
        let _ = id;
    }

    fn refresh_status(self: &Rc<Self>) {
        let Ok(value) = self.client.call("coach.status", json!({})) else {
            return;
        };
        let busy = value["busy"].as_bool().unwrap_or(false);
        self.busy.set(busy);
        self.update_spinner();
        let message = value["message"].as_str().unwrap_or("");
        let held = self
            .status_hold
            .get()
            .is_some_and(|when| when.elapsed() < Duration::from_secs(3));
        if !held && !message.is_empty() {
            self.status.set_label(message);
        }
        self.progress.set_pulse_step(0.1);
        if busy {
            self.progress.pulse();
        }
        let play = &value["play"];
        self.follow_playback();
        if self.player.get() == Player::Resolving
            && play["source"].as_str() == self.selected.borrow().as_deref()
        {
            if let Some(url) = play["url"].as_str() {
                self.set_media(gio::File::for_uri(url));
            } else if play["error"].is_string() {
                self.player_failed();
            }
        }
        if let Some(id) = self.selected.borrow().clone() {
            if let Ok(detail) = self.client.call("coach.detail", json!({"id": id})) {
                let revision = format!(
                    "{}|{}|{}|{}",
                    detail["status"].as_str().unwrap_or(""),
                    detail["completed"].as_i64().unwrap_or(0),
                    detail["guidance"].as_array().map(Vec::len).unwrap_or(0),
                    detail["conversation"].as_array().map(Vec::len).unwrap_or(0)
                );
                if revision != *self.revision.borrow() {
                    *self.detail.borrow_mut() = detail;
                    self.render_detail();
                }
            }
        }
    }

    pub fn clear_media(&self) {
        if let Some(media) = self.media.take() {
            media.pause();
            self.video.set_media_stream(None::<&gtk::MediaStream>);
            media.clear();
        }
        self.clip.take();
    }

    fn set_media(self: &Rc<Self>, file: gio::File) {
        let media = gtk::MediaFile::for_file(&file);
        self.video.set_media_stream(Some(&media));
        *self.media.borrow_mut() = Some(media);
        self.set_player(Player::Preparing, "Preparing video…");
    }

    fn set_player(self: &Rc<Self>, state: Player, message: &str) {
        self.player.set(state);
        self.since.set(Instant::now());
        self.player_message.set_label(message);
        self.player_message.set_visible(!message.is_empty());
        self.update_spinner();
    }

    fn player_failed(self: &Rc<Self>) {
        let local = self.clip.borrow().is_some();
        self.clear_media();
        if !local && self.target.get().is_some() {
            self.download_clip();
        } else {
            self.set_player(
                Player::Failed,
                "Video unavailable. Press Watch moment to retry inside Saturn.",
            );
        }
    }

    fn download_clip(self: &Rc<Self>) {
        let Some(moment) = self.target.get() else {
            return;
        };
        self.clear_media();
        self.set_player(Player::Downloading, "Downloading moment…");
        let origin = self.detail.borrow()["origin"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let request = self.since.get();
        let ui = Rc::clone(self);
        glib::spawn_future_local(async move {
            let result =
                gio::spawn_blocking(move || MomentClip::fetch(&origin, moment.start, moment.end))
                    .await;
            if ui.player.get() != Player::Downloading || ui.since.get() != request {
                return;
            }
            if let Ok(Ok(clip)) = result {
                let file = gio::File::for_path(clip.path());
                *ui.clip.borrow_mut() = Some(clip);
                ui.set_media(file);
            } else {
                ui.set_player(Player::Failed, "Couldn’t load this moment. Check your connection, yt-dlp and FFmpeg, then press Watch moment to retry.");
            }
        });
    }

    fn tick_player(self: &Rc<Self>) {
        let elapsed = self.since.get().elapsed();
        let Some(media) = self.media.borrow().clone() else {
            if self.player.get() == Player::Resolving && elapsed > Duration::from_secs(30) {
                self.player_failed();
            }
            return;
        };
        if media.error().is_some() {
            self.player_failed();
            return;
        }
        let local = self.clip.borrow().is_some();
        let position = media.timestamp() as f64 / 1_000_000.0;
        match self.player.get() {
            Player::Preparing if media.is_prepared() => {
                if let Some(moment) = self.target.get() {
                    if local || (moment.start == 0.0 && position == 0.0) {
                        media.play();
                    } else if media.is_seekable() {
                        media.seek((moment.start * 1_000_000.0) as i64);
                        media.play();
                        self.set_player(Player::Seeking, "Seeking to moment…");
                        return;
                    } else {
                        self.download_clip();
                        return;
                    }
                }
                self.set_player(Player::Ready, "");
            }
            Player::Seeking
                if !media.is_seeking()
                    && self
                        .target
                        .get()
                        .is_some_and(|m| (position - m.start).abs() < 1.0) =>
            {
                self.set_player(Player::Ready, "");
            }
            Player::Preparing | Player::Seeking if elapsed > Duration::from_secs(15) => {
                self.player_failed()
            }
            Player::Ready if !local && media.is_playing() => {
                if let Some(moment) = self.target.get() {
                    if position >= moment.end {
                        media.pause();
                        self.target.set(None);
                    }
                }
            }
            _ => {}
        }
    }

    fn update_spinner(self: &Rc<Self>) {
        let loading = matches!(
            self.player.get(),
            Player::Resolving | Player::Preparing | Player::Seeking | Player::Downloading
        );
        let active = self.busy.get() || loading;
        self.spinner.set_visible(active);
        self.spinner.set_spinning(active);
        self.video_spinner.set_visible(loading);
        self.video_spinner.set_spinning(loading);
    }

    fn set_active_moment(self: &Rc<Self>, id: Option<&str>) {
        *self.active_moment.borrow_mut() = id.map(str::to_string);
        for (moment_id, row) in self.moment_rows.borrow().iter() {
            if id == Some(moment_id.as_str()) {
                row.add_css_class("moment-active");
            } else {
                row.remove_css_class("moment-active");
            }
        }
    }

    fn follow_playback(self: &Rc<Self>) {
        if self.target.get().is_some() || self.player.get() != Player::Ready {
            return;
        }
        let Some(media) = self.media.borrow().as_ref().cloned() else {
            return;
        };
        if !media.is_playing() {
            return;
        }
        let position = media.timestamp() as f64 / 1_000_000.0;
        let detail = self.detail.borrow();
        let passages = detail["passages"].as_array().cloned().unwrap_or_default();
        let mut moments: Vec<(String, f64)> = Vec::new();
        for item in detail["guidance"].as_array().cloned().unwrap_or_default() {
            let Some(id) = item["id"].as_str().map(str::to_string) else {
                continue;
            };
            let start = item["first"]
                .as_i64()
                .and_then(|index| passages.get(index as usize))
                .and_then(|passage| passage["start"].as_f64())
                .unwrap_or(0.0);
            moments.push((id, start));
        }
        drop(detail);
        moments.sort_by(|left, right| {
            left.1
                .partial_cmp(&right.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let active = moments
            .iter()
            .rev()
            .find(|(_, start)| *start <= position)
            .map(|(id, _)| id.clone());
        if active.as_deref() != self.active_moment.borrow().as_deref() {
            self.set_active_moment(active.as_deref());
        }
    }

    fn watch(self: &Rc<Self>, id: &str, moment: Moment) {
        state::set_str("coach_active_moment", id);
        self.set_active_moment(Some(id));
        self.status_hold.set(Some(Instant::now()));
        self.status
            .set_label(&format!("Moment {}", clock(moment.start)));
        let previous = self.target.replace(Some(moment));
        if self.clip.borrow().is_some() || self.player.get() == Player::Downloading {
            if previous.is_some_and(|m| m.start == moment.start && m.end == moment.end) {
                if self.player.get() == Player::Ready {
                    if let Some(media) = self.media.borrow().as_ref() {
                        media.seek(0);
                        media.play();
                    }
                }
                return;
            }
            self.download_clip();
        } else if self.player.get() == Player::Failed {
            self.download_clip();
        } else if self.media.borrow().is_some() {
            self.set_player(Player::Preparing, "Preparing moment…");
            self.tick_player();
        }
    }

    fn feedback(self: &Rc<Self>, guidance: &str, action: &str) {
        let _ = self
            .client
            .call("coach.feedback", json!({"id": guidance, "action": action}));
        self.follow_playback();
        if let Some(id) = self.selected.borrow().clone() {
            if let Ok(detail) = self.client.call("coach.detail", json!({"id": id})) {
                *self.detail.borrow_mut() = detail;
                self.render_detail();
            }
        }
        self.refresh_shelf();
        self.refresh_kept();
    }

    fn resume(self: &Rc<Self>) {
        if let Some(id) = self.selected.borrow().clone() {
            if let Err(error) = self.client.call("coach.resume", json!({"id": id})) {
                self.status.set_label(&error);
            }
        }
    }

    fn pause(self: &Rc<Self>) {
        let id = self.selected.borrow().clone();
        let _ = self.client.call("coach.pause", json!({"id": id}));
    }

    fn ask(self: &Rc<Self>, entry: &gtk::Entry) {
        let Some(id) = self.selected.borrow().clone() else {
            return;
        };
        let question = entry.text().trim().to_string();
        if question.is_empty() {
            return;
        }
        let guidance = self
            .detail
            .borrow()
            .get("guidance")
            .and_then(Value::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .find(|item| item["kept"].as_bool().unwrap_or(false))
                    .and_then(|item| item["id"].as_str())
                    .map(str::to_string)
            })
            .unwrap_or_default();
        if let Err(error) = self.client.call(
            "coach.ask",
            json!({"id": id, "question": question, "guidance": guidance}),
        ) {
            self.status.set_label(&error);
            return;
        }
        entry.set_text("");
    }

    fn add_dialog(self: &Rc<Self>) {
        let dialog = gtk::Window::builder()
            .title("Add a source")
            .default_width(620)
            .default_height(300)
            .transient_for(&self.parent)
            .modal(true)
            .build();
        dialog.add_css_class("dialog");
        let url = gtk::Entry::builder()
            .placeholder_text("https://www.youtube.com/watch?v=…")
            .build();
        url.add_css_class("add-entry");
        let focus = gtk::Entry::builder()
            .placeholder_text("Focus (optional): what are you trying to solve?")
            .build();
        focus.add_css_class("add-entry");
        let book = gtk::Entry::builder()
            .placeholder_text("Book path (.pdf, .txt or .md)")
            .build();
        book.add_css_class("add-entry");
        let video_button = gtk::Button::with_label("Add video");
        video_button.add_css_class("tab");
        let book_button = gtk::Button::with_label("Add book");
        book_button.add_css_class("tab");
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_halign(gtk::Align::End);
        actions.append(&book_button);
        actions.append(&video_button);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        body.set_margin_top(18);
        body.set_margin_bottom(18);
        body.set_margin_start(18);
        body.set_margin_end(18);
        body.append(&label("Video", "card-title"));
        body.append(&url);
        body.append(&focus);
        body.append(&label("Book", "card-title"));
        body.append(&book);
        body.append(&actions);
        dialog.set_child(Some(&body));
        {
            let ui = Rc::clone(self);
            let dialog = dialog.clone();
            let url = url.clone();
            let focus = focus.clone();
            video_button.connect_clicked(move |_| {
                let value = url.text().trim().to_string();
                if value.is_empty() {
                    return;
                }
                ui.start_add("youtube", &value, focus.text().as_str());
                dialog.close();
            });
        }
        {
            let ui = Rc::clone(self);
            let dialog = dialog.clone();
            let book = book.clone();
            let focus = focus.clone();
            book_button.connect_clicked(move |_| {
                let value = book.text().trim().to_string();
                if value.is_empty() {
                    return;
                }
                ui.start_add("book", &value, focus.text().as_str());
                dialog.close();
            });
        }
        {
            let dialog_for_escape = dialog.clone();
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    dialog_for_escape.close();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            dialog.add_controller(keys);
        }
        dialog.present();
    }

    fn start_add(self: &Rc<Self>, kind: &str, value: &str, focus: &str) {
        match self.client.call(
            "coach.add",
            json!({"kind": kind, "value": value, "focus": focus}),
        ) {
            Ok(_) => {
                *self.pending.borrow_mut() = true;
                self.status.set_label("Importing…");
            }
            Err(error) => self.status.set_label(&error),
        }
    }
}

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}
