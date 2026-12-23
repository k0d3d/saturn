//! Unified Calendar & Content Ideas Planner:
//! Month grid + Agenda view combining Events, Content Pipeline Ideas
//! (structured for AI agents to inspect via `saturn-core call events.list`),
//! and Due Tasks, with an inline right-hand Day Inspector.

use crate::rpc::RpcClient;
use crate::state;
use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate, NaiveTime, TimeZone};
use gtk::prelude::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

const CHANNELS: &[&str] = &[
    "YouTube",
    "Shorts",
    "TikTok",
    "X",
    "LinkedIn",
    "Instagram",
    "Newsletter",
];

const PIPELINE_STAGES: &[(&str, &str)] = &[
    ("idea", "Idea"),
    ("scripted", "Scripted"),
    ("production", "Production"),
    ("ready", "Ready"),
    ("published", "Published"),
];

const STATUS_FILTERS: &[(&str, &str, Option<&str>)] = &[
    ("all", "All", None),
    ("open", "Open", None),
    ("idea", "Idea", Some("#7fa6c4")),
    ("scripted", "Scripted", Some("#e0a94f")),
    ("production", "Production", Some("#b58fd6")),
    ("ready", "Ready", Some("#5ec9a7")),
    ("done", "Published / Done", Some("#6db577")),
];

pub fn content_status(event: &Value) -> &'static str {
    match event["status"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "scripted" => "scripted",
        "production" => "production",
        "ready" => "ready",
        "published" | "done" => "published",
        _ => "idea",
    }
}

pub fn status_dot_class(status: &str) -> &'static str {
    match status {
        "scripted" => "dot-scripted",
        "production" => "dot-production",
        "ready" => "dot-ready",
        "published" => "dot-published",
        _ => "dot-idea",
    }
}

pub fn status_badge_class(status: &str) -> &'static str {
    match status {
        "scripted" => "status-badge-scripted",
        "production" => "status-badge-production",
        "ready" => "status-badge-ready",
        "published" => "status-badge-published",
        "done" => "status-badge-done",
        "overdue" => "status-badge-overdue",
        "open" => "status-badge-open",
        _ => "status-badge-idea",
    }
}

pub fn status_chip_class(status: &str) -> &'static str {
    match status {
        "scripted" => "cal-chip-scripted",
        "production" => "cal-chip-production",
        "ready" => "cal-chip-ready",
        "published" => "cal-chip-published",
        _ => "cal-chip-idea",
    }
}

pub struct CalendarUi {
    root: gtk::Box,
    client: RpcClient,
    on_notify: Rc<dyn Fn(&str)>,
    on_open_note: Rc<dyn Fn(&str)>,
    on_data_changed: Rc<dyn Fn()>,

    // State
    events: RefCell<Vec<Value>>,
    tasks: RefCell<Vec<Value>>,
    notes: RefCell<Vec<Value>>,
    visible_month: Cell<NaiveDate>,
    selected_date: Cell<NaiveDate>,
    agenda_mode: Cell<bool>,
    show_events: Cell<bool>,
    show_content: Cell<bool>,
    show_tasks: Cell<bool>,
    status_filter: RefCell<String>,
    editing_id: RefCell<Option<String>>,
    editor_is_content: Cell<bool>,
    editor_stage: RefCell<String>,

    // Top bar
    month_label: gtk::Label,
    view_month_btn: gtk::ToggleButton,
    view_agenda_btn: gtk::ToggleButton,
    layer_events: gtk::ToggleButton,
    layer_content: gtk::ToggleButton,
    layer_tasks: gtk::ToggleButton,
    status_filter_buttons: Vec<(String, gtk::ToggleButton, gtk::Label)>,

    // Main canvas
    main_stack: gtk::Stack,
    month_grid: gtk::Grid,
    agenda_list: gtk::ListBox,

    // Right inspector
    day_heading: gtk::Label,
    day_sub: gtk::Label,
    day_list: gtk::ListBox,
    editor_box: gtk::Box,
    editor_heading: gtk::Label,
    kind_content_btn: gtk::ToggleButton,
    kind_event_btn: gtk::ToggleButton,
    title_entry: gtk::Entry,
    date_entry: gtk::Entry,
    time_entry: gtk::Entry,
    content_fields: gtk::Box,
    channel_entry: gtk::Entry,
    stage_buttons: Vec<(String, gtk::ToggleButton)>,
    note_combo: gtk::DropDown,
    note_ids: RefCell<Vec<String>>,
    open_linked_note: gtk::Button,
    notes_buffer: gtk::TextBuffer,
    archive_btn: gtk::Button,
    task_schedule_entry: gtk::Entry,
    existing_task_combo: gtk::DropDown,
    existing_task_ids: RefCell<Vec<String>>,
}

pub fn build(
    client: RpcClient,
    on_notify: Rc<dyn Fn(&str)>,
    on_open_note: Rc<dyn Fn(&str)>,
    on_data_changed: Rc<dyn Fn()>,
) -> Rc<CalendarUi> {
    let today = Local::now().date_naive();
    let month_start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.add_css_class("calendar-studio");
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.set_margin_start(24);
    root.set_margin_end(24);
    root.set_margin_top(6);
    root.set_margin_bottom(8);

    // ---------- Top Toolbar ----------
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    toolbar.add_css_class("cal-toolbar");

    let prev_month = gtk::Button::with_label("‹");
    prev_month.add_css_class("tab");
    let month_label = label(&month_start.format("%B %Y").to_string(), "cal-month-title");
    month_label.set_size_request(170, -1);
    month_label.set_halign(gtk::Align::Center);
    month_label.set_xalign(0.5);
    let next_month = gtk::Button::with_label("›");
    next_month.add_css_class("tab");
    let today_btn = gtk::Button::with_label("Today");
    today_btn.add_css_class("tab");

    let view_seg = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    view_seg.add_css_class("segmented");
    let view_month_btn = gtk::ToggleButton::with_label("Month");
    view_month_btn.add_css_class("seg-btn");
    view_month_btn.set_active(true);
    let view_agenda_btn = gtk::ToggleButton::with_label("Agenda");
    view_agenda_btn.add_css_class("seg-btn");
    view_seg.append(&view_month_btn);
    view_seg.append(&view_agenda_btn);

    let layers = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let layer_content = gtk::ToggleButton::with_label("● Content Ideas");
    layer_content.add_css_class("layer-pill");
    layer_content.add_css_class("layer-content");
    layer_content.set_active(true);
    let layer_events = gtk::ToggleButton::with_label("● Events");
    layer_events.add_css_class("layer-pill");
    layer_events.add_css_class("layer-event");
    layer_events.set_active(true);
    let layer_tasks = gtk::ToggleButton::with_label("● Due Tasks");
    layer_tasks.add_css_class("layer-pill");
    layer_tasks.add_css_class("layer-task");
    layer_tasks.set_active(true);
    layers.append(&layer_content);
    layers.append(&layer_events);
    layers.append(&layer_tasks);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);

    let add_idea_btn = gtk::Button::with_label("+ Content Idea");
    add_idea_btn.add_css_class("accent-btn");
    let add_event_btn = gtk::Button::with_label("+ Event");
    add_event_btn.add_css_class("tab");

    toolbar.append(&prev_month);
    toolbar.append(&month_label);
    toolbar.append(&next_month);
    toolbar.append(&today_btn);
    toolbar.append(&view_seg);
    toolbar.append(&layers);
    toolbar.append(&spacer);
    toolbar.append(&add_event_btn);
    toolbar.append(&add_idea_btn);
    root.append(&toolbar);

    // ---------- Status Filter Bar ----------
    let saved_status = state::get_string("calendar_status_filter")
        .filter(|s| STATUS_FILTERS.iter().any(|(k, _, _)| k == s))
        .unwrap_or_else(|| "all".to_string());
    let status_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    status_bar.add_css_class("status-filter-bar");
    let status_bar_lbl = label("STATUS", "cal-weekday");
    status_bar_lbl.set_valign(gtk::Align::Center);
    status_bar_lbl.set_margin_end(4);
    status_bar.append(&status_bar_lbl);
    let mut status_filter_buttons = Vec::new();
    for &(key, text, dot_color) in STATUS_FILTERS {
        let btn = gtk::ToggleButton::new();
        btn.add_css_class("status-pill");
        btn.add_css_class(&format!("status-pill-{key}"));
        btn.set_active(key == saved_status);
        let lbl = gtk::Label::new(None);
        lbl.set_markup(&status_pill_markup(text, dot_color, None));
        btn.set_child(Some(&lbl));
        status_bar.append(&btn);
        status_filter_buttons.push((key.to_string(), btn, lbl));
    }
    root.append(&status_bar);

    // ---------- Body: Calendar Left + Day Inspector Right ----------
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    body.set_hexpand(true);
    body.set_vexpand(true);

    // Left: Month grid / Agenda stack
    let main_card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    main_card.add_css_class("card");
    main_card.set_hexpand(true);
    main_card.set_vexpand(true);

    let month_wrap = gtk::Box::new(gtk::Orientation::Vertical, 4);
    month_wrap.set_margin_top(12);
    month_wrap.set_margin_bottom(12);
    month_wrap.set_margin_start(12);
    month_wrap.set_margin_end(12);
    month_wrap.set_hexpand(true);
    month_wrap.set_vexpand(true);

    let weekday_row = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(6)
        .build();
    for (idx, day) in ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]
        .iter()
        .enumerate()
    {
        let lbl = label(day, "cal-weekday");
        lbl.set_halign(gtk::Align::Start);
        lbl.set_margin_start(6);
        weekday_row.attach(&lbl, idx as i32, 0, 1, 1);
    }
    month_wrap.append(&weekday_row);

    let month_grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .column_spacing(6)
        .row_spacing(6)
        .hexpand(true)
        .vexpand(true)
        .build();
    month_wrap.append(&month_grid);

    let agenda_list = gtk::ListBox::new();
    agenda_list.set_selection_mode(gtk::SelectionMode::None);
    agenda_list.set_margin_top(10);
    agenda_list.set_margin_bottom(10);
    agenda_list.set_margin_start(14);
    agenda_list.set_margin_end(14);
    let agenda_scroll = scroll(&agenda_list);

    let main_stack = gtk::Stack::new();
    main_stack.set_hexpand(true);
    main_stack.set_vexpand(true);
    main_stack.add_named(&month_wrap, Some("month"));
    main_stack.add_named(&agenda_scroll, Some("agenda"));
    main_card.append(&main_stack);

    // Right: Day Inspector
    let inspector = gtk::Box::new(gtk::Orientation::Vertical, 10);
    inspector.add_css_class("card");
    inspector.add_css_class("cal-inspector");
    inspector.set_size_request(390, -1);
    inspector.set_vexpand(true);

    let insp_scroll_inner = gtk::Box::new(gtk::Orientation::Vertical, 12);
    insp_scroll_inner.set_margin_top(16);
    insp_scroll_inner.set_margin_bottom(16);
    insp_scroll_inner.set_margin_start(16);
    insp_scroll_inner.set_margin_end(16);

    let day_head_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let day_titles = gtk::Box::new(gtk::Orientation::Vertical, 2);
    day_titles.set_hexpand(true);
    let day_heading = label(&today.format("%A, %d %b").to_string(), "cal-day-heading");
    let day_sub = label("", "library-meta");
    day_titles.append(&day_heading);
    day_titles.append(&day_sub);
    let insp_add_idea = gtk::Button::with_label("+ Idea");
    insp_add_idea.add_css_class("tab");
    insp_add_idea.set_valign(gtk::Align::Center);
    let insp_add_event = gtk::Button::with_label("+ Event");
    insp_add_event.add_css_class("tab");
    insp_add_event.set_valign(gtk::Align::Center);
    day_head_row.append(&day_titles);
    day_head_row.append(&insp_add_idea);
    day_head_row.append(&insp_add_event);
    insp_scroll_inner.append(&day_head_row);

    let day_list = gtk::ListBox::new();
    day_list.set_selection_mode(gtk::SelectionMode::None);
    insp_scroll_inner.append(&day_list);

    // Inline Event / Content Idea Editor
    let editor_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    editor_box.add_css_class("cal-editor-card");
    editor_box.set_visible(false);

    let editor_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let editor_heading = label("NEW CONTENT IDEA", "card-title");
    editor_heading.set_hexpand(true);
    let cancel_edit_btn = gtk::Button::with_label("×");
    cancel_edit_btn.add_css_class("window-close");
    editor_head.append(&editor_heading);
    editor_head.append(&cancel_edit_btn);
    editor_box.append(&editor_head);

    let kind_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    kind_row.add_css_class("segmented");
    let kind_content_btn = gtk::ToggleButton::with_label("Content Idea");
    kind_content_btn.add_css_class("seg-btn");
    kind_content_btn.set_hexpand(true);
    kind_content_btn.set_active(true);
    let kind_event_btn = gtk::ToggleButton::with_label("Event");
    kind_event_btn.add_css_class("seg-btn");
    kind_event_btn.set_hexpand(true);
    kind_row.append(&kind_content_btn);
    kind_row.append(&kind_event_btn);
    editor_box.append(&kind_row);

    let title_entry = gtk::Entry::builder()
        .placeholder_text("Title or hook idea…")
        .build();
    title_entry.add_css_class("add-entry");
    editor_box.append(&title_entry);

    let dt_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let date_entry = gtk::Entry::builder().placeholder_text("YYYY-MM-DD").build();
    date_entry.add_css_class("add-entry");
    date_entry.set_hexpand(true);
    let time_entry = gtk::Entry::builder()
        .placeholder_text("HH:MM (blank = all day)")
        .build();
    time_entry.add_css_class("add-entry");
    time_entry.set_hexpand(true);
    dt_row.append(&date_entry);
    dt_row.append(&time_entry);
    editor_box.append(&dt_row);

    // Content-idea specific fields
    let content_fields = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let chan_lbl = label("CHANNEL / FORMAT", "group-header");
    content_fields.append(&chan_lbl);
    let channel_entry = gtk::Entry::builder()
        .placeholder_text("e.g. YouTube, TikTok, X, Newsletter…")
        .build();
    channel_entry.add_css_class("add-entry");
    content_fields.append(&channel_entry);

    let chan_pills = gtk::FlowBox::new();
    chan_pills.set_selection_mode(gtk::SelectionMode::None);
    chan_pills.set_column_spacing(4);
    chan_pills.set_row_spacing(4);
    chan_pills.set_max_children_per_line(6);
    let mut channel_buttons = Vec::new();
    for &ch in CHANNELS {
        let btn = gtk::Button::with_label(ch);
        btn.add_css_class("tag-pill");
        chan_pills.append(&btn);
        channel_buttons.push((ch, btn));
    }
    content_fields.append(&chan_pills);

    let stage_lbl = label("PIPELINE STAGE (FOR AI AGENTS)", "group-header");
    content_fields.append(&stage_lbl);
    let stage_flow = gtk::FlowBox::new();
    stage_flow.set_selection_mode(gtk::SelectionMode::None);
    stage_flow.set_column_spacing(4);
    stage_flow.set_row_spacing(4);
    stage_flow.set_max_children_per_line(5);
    let mut stage_buttons = Vec::new();
    for &(key, text) in PIPELINE_STAGES {
        let btn = gtk::ToggleButton::with_label(text);
        btn.add_css_class("status-pill");
        btn.add_css_class(&format!("status-pill-{key}"));
        btn.set_active(key == "idea");
        stage_flow.append(&btn);
        stage_buttons.push((key.to_string(), btn));
    }
    content_fields.append(&stage_flow);

    let note_lbl = label("LINKED NOTE / SCRIPT", "group-header");
    content_fields.append(&note_lbl);
    let note_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let note_combo = gtk::DropDown::from_strings(&["(No linked note)"]);
    note_combo.set_hexpand(true);
    let open_linked_note = gtk::Button::with_label("Open ↗");
    open_linked_note.add_css_class("tab");
    open_linked_note.set_visible(false);
    note_row.append(&note_combo);
    note_row.append(&open_linked_note);
    content_fields.append(&note_row);

    editor_box.append(&content_fields);

    let notes_lbl = label("BRIEF / AGENT NOTES", "group-header");
    editor_box.append(&notes_lbl);
    let notes_buffer = gtk::TextBuffer::new(None);
    let notes_view = gtk::TextView::builder()
        .buffer(&notes_buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .height_request(86)
        .build();
    notes_view.add_css_class("editor");
    editor_box.append(&notes_view);

    let editor_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let archive_btn = gtk::Button::with_label("Archive");
    archive_btn.add_css_class("tab");
    archive_btn.set_visible(false);
    let actions_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    actions_spacer.set_hexpand(true);
    let save_btn = gtk::Button::with_label("Save");
    save_btn.add_css_class("accent-btn");
    editor_actions.append(&archive_btn);
    editor_actions.append(&actions_spacer);
    editor_actions.append(&save_btn);
    editor_box.append(&editor_actions);

    insp_scroll_inner.append(&editor_box);

    // Quick schedule task onto selected day
    let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    sep.add_css_class("md-rule");
    insp_scroll_inner.append(&sep);

    let sched_lbl = label("SCHEDULE A TASK ON THIS DAY", "group-header");
    insp_scroll_inner.append(&sched_lbl);

    let task_schedule_entry = gtk::Entry::builder()
        .placeholder_text("New task due on this day — Enter to add")
        .build();
    task_schedule_entry.add_css_class("add-entry");
    insp_scroll_inner.append(&task_schedule_entry);

    let assign_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let existing_task_combo = gtk::DropDown::from_strings(&["Pick existing task…"]);
    existing_task_combo.set_hexpand(true);
    let assign_task_btn = gtk::Button::with_label("Assign");
    assign_task_btn.add_css_class("tab");
    assign_row.append(&existing_task_combo);
    assign_row.append(&assign_task_btn);
    insp_scroll_inner.append(&assign_row);

    inspector.append(&scroll(&insp_scroll_inner));

    body.append(&main_card);
    body.append(&inspector);
    root.append(&body);

    let ui = Rc::new(CalendarUi {
        root,
        client,
        on_notify,
        on_open_note,
        on_data_changed,
        events: RefCell::new(Vec::new()),
        tasks: RefCell::new(Vec::new()),
        notes: RefCell::new(Vec::new()),
        visible_month: Cell::new(month_start),
        selected_date: Cell::new(today),
        agenda_mode: Cell::new(false),
        show_events: Cell::new(true),
        show_content: Cell::new(true),
        show_tasks: Cell::new(true),
        status_filter: RefCell::new(saved_status),
        editing_id: RefCell::new(None),
        editor_is_content: Cell::new(true),
        editor_stage: RefCell::new("idea".to_string()),
        month_label,
        view_month_btn,
        view_agenda_btn,
        layer_events,
        layer_content,
        layer_tasks,
        status_filter_buttons,
        main_stack,
        month_grid,
        agenda_list,
        day_heading,
        day_sub,
        day_list,
        editor_box,
        editor_heading,
        kind_content_btn,
        kind_event_btn,
        title_entry,
        date_entry,
        time_entry,
        content_fields,
        channel_entry,
        stage_buttons,
        note_combo,
        note_ids: RefCell::new(Vec::new()),
        open_linked_note,
        notes_buffer,
        archive_btn,
        task_schedule_entry,
        existing_task_combo,
        existing_task_ids: RefCell::new(Vec::new()),
    });

    ui.wire(
        prev_month,
        next_month,
        today_btn,
        add_idea_btn,
        add_event_btn,
        insp_add_idea,
        insp_add_event,
        cancel_edit_btn,
        save_btn,
        channel_buttons,
        assign_task_btn,
    );
    ui
}

impl CalendarUi {
    pub fn pane(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    #[allow(clippy::too_many_arguments)]
    fn wire(
        self: &Rc<Self>,
        prev_month: gtk::Button,
        next_month: gtk::Button,
        today_btn: gtk::Button,
        add_idea_btn: gtk::Button,
        add_event_btn: gtk::Button,
        insp_add_idea: gtk::Button,
        insp_add_event: gtk::Button,
        cancel_edit_btn: gtk::Button,
        save_btn: gtk::Button,
        channel_buttons: Vec<(&'static str, gtk::Button)>,
        assign_task_btn: gtk::Button,
    ) {
        {
            let ui = Rc::clone(self);
            prev_month.connect_clicked(move |_| ui.shift_month(-1));
        }
        {
            let ui = Rc::clone(self);
            next_month.connect_clicked(move |_| ui.shift_month(1));
        }
        {
            let ui = Rc::clone(self);
            today_btn.connect_clicked(move |_| {
                let today = Local::now().date_naive();
                ui.visible_month
                    .set(NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today));
                ui.selected_date.set(today);
                ui.render();
            });
        }

        // View mode toggle
        {
            let ui = Rc::clone(self);
            self.view_month_btn.connect_toggled(move |b| {
                if b.is_active() {
                    ui.agenda_mode.set(false);
                    ui.view_agenda_btn.set_active(false);
                    ui.main_stack.set_visible_child_name("month");
                    ui.render();
                }
            });
        }
        {
            let ui = Rc::clone(self);
            self.view_agenda_btn.connect_toggled(move |b| {
                if b.is_active() {
                    ui.agenda_mode.set(true);
                    ui.view_month_btn.set_active(false);
                    ui.main_stack.set_visible_child_name("agenda");
                    ui.render();
                }
            });
        }

        // Layer toggles
        {
            let ui = Rc::clone(self);
            self.layer_content.connect_toggled(move |b| {
                ui.show_content.set(b.is_active());
                ui.render();
            });
        }
        {
            let ui = Rc::clone(self);
            self.layer_events.connect_toggled(move |b| {
                ui.show_events.set(b.is_active());
                ui.render();
            });
        }
        {
            let ui = Rc::clone(self);
            self.layer_tasks.connect_toggled(move |b| {
                ui.show_tasks.set(b.is_active());
                ui.render();
            });
        }

        // Status filter pills
        for (key, btn, _) in self.status_filter_buttons.clone() {
            let ui = Rc::clone(self);
            btn.connect_toggled(move |b| {
                if !b.is_active() {
                    return;
                }
                *ui.status_filter.borrow_mut() = key.clone();
                state::set_str("calendar_status_filter", &key);
                for (other_key, other_btn, _) in &ui.status_filter_buttons {
                    if other_key != &key && other_btn.is_active() {
                        other_btn.set_active(false);
                    }
                }
                ui.render();
            });
        }

        for btn in [add_idea_btn, insp_add_idea] {
            let ui = Rc::clone(self);
            btn.connect_clicked(move |_| ui.open_new_editor(true));
        }
        for btn in [add_event_btn, insp_add_event] {
            let ui = Rc::clone(self);
            btn.connect_clicked(move |_| ui.open_new_editor(false));
        }
        {
            let ui = Rc::clone(self);
            cancel_edit_btn.connect_clicked(move |_| ui.close_editor());
        }

        // Kind toggles in editor
        {
            let ui = Rc::clone(self);
            self.kind_content_btn.connect_toggled(move |b| {
                if b.is_active() {
                    ui.editor_is_content.set(true);
                    ui.kind_event_btn.set_active(false);
                    ui.content_fields.set_visible(true);
                }
            });
        }
        {
            let ui = Rc::clone(self);
            self.kind_event_btn.connect_toggled(move |b| {
                if b.is_active() {
                    ui.editor_is_content.set(false);
                    ui.kind_content_btn.set_active(false);
                    ui.content_fields.set_visible(false);
                }
            });
        }

        for (ch, btn) in channel_buttons {
            let ui = Rc::clone(self);
            btn.connect_clicked(move |_| ui.channel_entry.set_text(ch));
        }

        for (key, btn) in self.stage_buttons.clone() {
            let ui = Rc::clone(self);
            btn.connect_toggled(move |b| {
                if !b.is_active() {
                    return;
                }
                *ui.editor_stage.borrow_mut() = key.clone();
                for (other_key, other) in &ui.stage_buttons {
                    other.set_active(other_key == &key);
                }
            });
        }

        {
            let ui = Rc::clone(self);
            self.open_linked_note.connect_clicked(move |_| {
                let idx = ui.note_combo.selected() as usize;
                if let Some(id) = ui.note_ids.borrow().get(idx).cloned() {
                    if !id.is_empty() {
                        (ui.on_open_note)(&id);
                    }
                }
            });
        }
        {
            let ui = Rc::clone(self);
            self.note_combo.connect_selected_notify(move |combo| {
                let idx = combo.selected() as usize;
                let has = ui
                    .note_ids
                    .borrow()
                    .get(idx)
                    .is_some_and(|id| !id.is_empty());
                ui.open_linked_note.set_visible(has);
            });
        }

        {
            let ui = Rc::clone(self);
            save_btn.connect_clicked(move |_| ui.save_editor());
        }
        {
            let ui = Rc::clone(self);
            self.title_entry.connect_activate(move |_| ui.save_editor());
        }
        {
            let ui = Rc::clone(self);
            self.archive_btn
                .connect_clicked(move |_| ui.archive_editing());
        }

        // Quick task scheduling
        {
            let ui = Rc::clone(self);
            self.task_schedule_entry
                .connect_activate(move |_| ui.add_task_on_selected_day());
        }
        {
            let ui = Rc::clone(self);
            assign_task_btn.connect_clicked(move |_| ui.assign_existing_task_to_selected_day());
        }
    }

    pub fn refresh(self: &Rc<Self>) {
        if let Ok(res) = self.client.call("events.list", json!({})) {
            *self.events.borrow_mut() = res["events"].as_array().cloned().unwrap_or_default();
        }
        if let Ok(res) = self.client.call("tasks.list", json!({})) {
            *self.tasks.borrow_mut() = res["tasks"].as_array().cloned().unwrap_or_default();
        }
        if let Ok(res) = self.client.call("notes.list", json!({})) {
            *self.notes.borrow_mut() = res["library"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|n| !n["archived"].as_bool().unwrap_or(false))
                .collect();
        }
        self.rebuild_pickers();
        self.render();
    }

    pub fn select_date(self: &Rc<Self>, date: NaiveDate) {
        self.selected_date.set(date);
        self.visible_month
            .set(NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(date));
        self.render();
    }

    fn shift_month(self: &Rc<Self>, delta: i32) {
        let cur = self.visible_month.get();
        let total_months = cur.year() * 12 + (cur.month0() as i32) + delta;
        let year = total_months.div_euclid(12);
        let month = (total_months.rem_euclid(12) + 1) as u32;
        if let Some(next) = NaiveDate::from_ymd_opt(year, month, 1) {
            self.visible_month.set(next);
            self.render();
        }
    }

    fn rebuild_pickers(&self) {
        // Linked note picker
        let mut labels = vec!["(No linked note)".to_string()];
        let mut ids = vec![String::new()];
        for note in self.notes.borrow().iter() {
            if let Some(id) = note["id"].as_str() {
                let title = note["title"].as_str().unwrap_or("Untitled");
                labels.push(title.to_string());
                ids.push(id.to_string());
            }
        }
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        self.note_combo
            .set_model(Some(&gtk::StringList::new(&refs)));
        *self.note_ids.borrow_mut() = ids;

        // Open tasks picker
        let mut t_labels = vec!["Assign existing task…".to_string()];
        let mut t_ids = vec![String::new()];
        for task in self.tasks.borrow().iter() {
            if task["archived"].as_bool().unwrap_or(false)
                || task["done"].as_bool().unwrap_or(false)
            {
                continue;
            }
            if let Some(id) = task["id"].as_str() {
                let title = task["title"].as_str().unwrap_or("Task");
                let due = task["due"].as_str().unwrap_or("");
                let display = if due.is_empty() {
                    title.to_string()
                } else {
                    format!("{title} ({due})")
                };
                t_labels.push(display);
                t_ids.push(id.to_string());
            }
        }
        let t_refs: Vec<&str> = t_labels.iter().map(String::as_str).collect();
        self.existing_task_combo
            .set_model(Some(&gtk::StringList::new(&t_refs)));
        *self.existing_task_ids.borrow_mut() = t_ids;
    }

    fn render(self: &Rc<Self>) {
        let month = self.visible_month.get();
        self.month_label
            .set_label(&month.format("%B %Y").to_string());
        self.update_status_counts();
        if self.agenda_mode.get() {
            self.render_agenda();
        } else {
            self.render_month_grid();
        }
        self.render_day_inspector();
    }

    fn all_layer_entries(&self) -> Vec<(NaiveDate, CalendarEntry)> {
        let mut out = Vec::new();
        for ev in self.events.borrow().iter() {
            if ev["archived"].as_bool().unwrap_or(false) {
                continue;
            }
            let is_content = ev["kind"].as_str() == Some("content");
            if is_content && !self.show_content.get() {
                continue;
            }
            if !is_content && !self.show_events.get() {
                continue;
            }
            let Some(date) = event_date(ev) else { continue };
            out.push((date, CalendarEntry::Event(ev.clone())));
        }
        if self.show_tasks.get() {
            for task in self.tasks.borrow().iter() {
                if task["archived"].as_bool().unwrap_or(false) {
                    continue;
                }
                let Some(due) = task["due"]
                    .as_str()
                    .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                else {
                    continue;
                };
                out.push((due, CalendarEntry::Task(task.clone())));
            }
        }
        out
    }

    fn update_status_counts(&self) {
        let entries = self.all_layer_entries();
        for (key, _, lbl) in &self.status_filter_buttons {
            let count = entries
                .iter()
                .filter(|(_, entry)| matches_status_filter(key, entry))
                .count();
            if let Some(&(_, text, dot_color)) = STATUS_FILTERS.iter().find(|(k, _, _)| k == key) {
                lbl.set_markup(&status_pill_markup(text, dot_color, Some(count)));
            }
        }
    }

    fn items_by_date(&self) -> BTreeMap<NaiveDate, Vec<CalendarEntry>> {
        let status_filter = self.status_filter.borrow().clone();
        let mut map: BTreeMap<NaiveDate, Vec<CalendarEntry>> = BTreeMap::new();
        for (date, entry) in self.all_layer_entries() {
            if matches_status_filter(&status_filter, &entry) {
                map.entry(date).or_default().push(entry);
            }
        }
        map
    }

    fn render_month_grid(self: &Rc<Self>) {
        while let Some(child) = self.month_grid.first_child() {
            self.month_grid.remove(&child);
        }
        let month = self.visible_month.get();
        let today = Local::now().date_naive();
        let selected = self.selected_date.get();
        let by_date = self.items_by_date();

        // Start on Monday of the week containing the 1st of the month
        let lead = month.weekday().num_days_from_monday() as i64;
        let grid_start = month - ChronoDuration::days(lead);

        for idx in 0..42i64 {
            let date = grid_start + ChronoDuration::days(idx);
            let row = (idx / 7) as i32;
            let col = (idx % 7) as i32;

            let cell = gtk::Box::new(gtk::Orientation::Vertical, 3);
            cell.add_css_class("cal-cell");
            if date.month() != month.month() {
                cell.add_css_class("cal-cell-outside");
            }
            if date == today {
                cell.add_css_class("cal-cell-today");
            }
            if date == selected {
                cell.add_css_class("cal-cell-selected");
            }

            let num = label(&format!("{}", date.day()), "cal-day-num");
            if date == today {
                num.add_css_class("cal-day-num-today");
            }
            num.set_halign(gtk::Align::Start);
            cell.append(&num);

            if let Some(entries) = by_date.get(&date) {
                for entry in entries.iter().take(3) {
                    let chip = match entry {
                        CalendarEntry::Event(ev) => {
                            let is_content = ev["kind"].as_str() == Some("content");
                            let title = ev["title"].as_str().unwrap_or("Event");
                            if is_content {
                                let status = content_status(ev);
                                let ch = ev["channel"].as_str().unwrap_or("");
                                let prefix = if status == "published" { "✓ " } else { "" };
                                let text = if ch.is_empty() {
                                    format!("{prefix}{title}")
                                } else {
                                    format!("{prefix}[{ch}] {title}")
                                };
                                let lbl = label(&text, "cal-chip");
                                lbl.add_css_class(status_chip_class(status));
                                lbl
                            } else {
                                let lbl = label(title, "cal-chip");
                                lbl.add_css_class("cal-chip-event");
                                lbl
                            }
                        }
                        CalendarEntry::Task(task) => {
                            let done = task["done"].as_bool().unwrap_or(false);
                            let title = task["title"].as_str().unwrap_or("Task");
                            let prefix = if done { "✓ " } else { "○ " };
                            let lbl = label(&format!("{prefix}{title}"), "cal-chip");
                            if done {
                                lbl.add_css_class("cal-chip-task-done");
                            } else if date < today {
                                lbl.add_css_class("cal-chip-overdue");
                            } else {
                                lbl.add_css_class("cal-chip-task");
                            }
                            lbl
                        }
                    };
                    chip.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    chip.set_width_chars(1);
                    chip.set_hexpand(true);
                    cell.append(&chip);
                }
                if entries.len() > 3 {
                    let more = label(&format!("+{} more", entries.len() - 3), "cal-more");
                    cell.append(&more);
                }
            }

            let click = gtk::GestureClick::new();
            let ui = Rc::clone(self);
            click.connect_released(move |_, _, _, _| {
                ui.selected_date.set(date);
                ui.render();
            });
            cell.add_controller(click);

            self.month_grid.attach(&cell, col, row, 1, 1);
        }
    }

    fn render_agenda(self: &Rc<Self>) {
        while let Some(child) = self.agenda_list.first_child() {
            self.agenda_list.remove(&child);
        }
        let by_date = self.items_by_date();
        let today = Local::now().date_naive();
        let mut dates: Vec<NaiveDate> = by_date.keys().copied().collect();
        dates.sort();

        if dates.is_empty() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            let empty = label(
                "No scheduled events, content ideas, or due tasks yet.",
                "library-meta",
            );
            empty.set_margin_top(20);
            row.set_child(Some(&empty));
            self.agenda_list.append(&row);
            return;
        }

        for date in dates {
            let entries = &by_date[&date];
            let heading = if date == today {
                format!("TODAY · {}", date.format("%a %d %b"))
            } else if date == today + ChronoDuration::days(1) {
                format!("TOMORROW · {}", date.format("%a %d %b"))
            } else {
                date.format("%A · %d %b %Y").to_string().to_uppercase()
            };
            let h_row = gtk::ListBoxRow::new();
            h_row.set_activatable(false);
            h_row.set_selectable(false);
            let h_lbl = label(&heading, "group-header");
            h_row.set_child(Some(&h_lbl));
            self.agenda_list.append(&h_row);

            for entry in entries {
                let row = self.build_entry_row(entry, Some(date));
                self.agenda_list.append(&row);
            }
        }
    }

    fn render_day_inspector(self: &Rc<Self>) {
        let date = self.selected_date.get();
        let today = Local::now().date_naive();
        let prefix = if date == today {
            "Today · "
        } else if date == today + ChronoDuration::days(1) {
            "Tomorrow · "
        } else {
            ""
        };
        self.day_heading
            .set_label(&format!("{prefix}{}", date.format("%A, %d %b %Y")));

        while let Some(child) = self.day_list.first_child() {
            self.day_list.remove(&child);
        }
        let by_date = self.items_by_date();
        let entries = by_date.get(&date).cloned().unwrap_or_default();
        self.day_sub.set_label(&format!(
            "{} item{}",
            entries.len(),
            if entries.len() == 1 { "" } else { "s" }
        ));

        if entries.is_empty() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            let empty = label("Nothing planned for this day yet.", "library-meta");
            empty.set_margin_top(6);
            empty.set_margin_bottom(6);
            row.set_child(Some(&empty));
            self.day_list.append(&row);
        } else {
            for entry in &entries {
                self.day_list.append(&self.build_entry_row(entry, None));
            }
        }
    }

    fn build_entry_row(
        self: &Rc<Self>,
        entry: &CalendarEntry,
        select_on_click: Option<NaiveDate>,
    ) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::new();
        row.add_css_class("task-row");
        row.set_activatable(false);

        match entry {
            CalendarEntry::Event(ev) => {
                let is_content = ev["kind"].as_str() == Some("content");
                let box_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                box_row.set_margin_top(7);
                box_row.set_margin_bottom(7);
                box_row.set_margin_start(8);
                box_row.set_margin_end(8);

                let status = if is_content {
                    Some(content_status(ev))
                } else {
                    None
                };
                let dot = label(
                    "●",
                    match status {
                        Some(st) => status_dot_class(st),
                        None => "dot-event",
                    },
                );
                dot.set_valign(gtk::Align::Center);

                let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
                col.set_hexpand(true);
                let title = label(ev["title"].as_str().unwrap_or("Event"), "task-title");
                title.set_wrap(true);
                title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                col.append(&title);

                let meta_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                if let Some(st) = status {
                    let badge = label(&st.to_uppercase(), "status-badge");
                    badge.add_css_class(status_badge_class(st));
                    badge.set_valign(gtk::Align::Center);
                    meta_row.append(&badge);
                }
                let mut meta = Vec::new();
                if is_content {
                    if let Some(ch) = ev["channel"].as_str().filter(|s| !s.is_empty()) {
                        meta.push(ch.to_string());
                    }
                }
                if ev["all_day"].as_bool().unwrap_or(false) {
                    meta.push("all day".to_string());
                } else if let Some(moment) = ev["start"]
                    .as_i64()
                    .and_then(|ms| Local.timestamp_millis_opt(ms).single())
                {
                    meta.push(moment.format("%H:%M").to_string());
                }
                if ev["noteId"].as_str().is_some_and(|s| !s.is_empty()) {
                    meta.push("linked note".to_string());
                }
                if !meta.is_empty() {
                    let meta_lbl = label(&meta.join(" · "), "task-meta");
                    meta_lbl.set_valign(gtk::Align::Center);
                    meta_row.append(&meta_lbl);
                }
                if status.is_some() || !meta.is_empty() {
                    col.append(&meta_row);
                }

                let edit_btn = gtk::Button::with_label("Edit");
                edit_btn.add_css_class("tab");
                edit_btn.set_valign(gtk::Align::Center);
                let ui = Rc::clone(self);
                let ev_clone = ev.clone();
                edit_btn.connect_clicked(move |_| {
                    if let Some(d) = select_on_click {
                        ui.selected_date.set(d);
                    }
                    ui.open_existing_editor(&ev_clone);
                });

                box_row.append(&dot);
                box_row.append(&col);
                box_row.append(&edit_btn);
                row.set_child(Some(&box_row));
            }
            CalendarEntry::Task(task) => {
                let id = task["id"].as_str().unwrap_or_default().to_string();
                let done = task["done"].as_bool().unwrap_or(false);
                let box_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                box_row.set_margin_top(7);
                box_row.set_margin_bottom(7);
                box_row.set_margin_start(8);
                box_row.set_margin_end(8);

                let check = gtk::ToggleButton::with_label("✓");
                check.add_css_class("check-circle");
                check.set_active(done);
                check.set_valign(gtk::Align::Center);
                check.set_can_focus(false);
                let ui = Rc::clone(self);
                let task_id = id.clone();
                check.connect_toggled(move |btn| {
                    if btn.is_active() == done {
                        return;
                    }
                    if let Err(err) = ui.client.call("tasks.toggle", json!({"id": task_id})) {
                        (ui.on_notify)(&err);
                    } else {
                        ui.refresh();
                        (ui.on_data_changed)();
                    }
                });

                let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
                col.set_hexpand(true);
                let title = label(task["title"].as_str().unwrap_or("Task"), "task-title");
                if done {
                    title.add_css_class("done");
                }
                title.set_wrap(true);
                title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                col.append(&title);
                let today = Local::now().date_naive();
                let overdue = !done
                    && task["due"]
                        .as_str()
                        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                        .is_some_and(|d| d < today);
                let meta_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let (badge_text, badge_key) = if done {
                    ("DONE", "done")
                } else if overdue {
                    ("OVERDUE", "overdue")
                } else {
                    ("OPEN", "open")
                };
                let badge = label(badge_text, "status-badge");
                badge.add_css_class(status_badge_class(badge_key));
                meta_row.append(&badge);
                meta_row.append(&label("TASK", "task-meta"));
                col.append(&meta_row);

                box_row.append(&check);
                box_row.append(&col);
                row.set_child(Some(&box_row));
            }
        }
        row
    }

    fn open_new_editor(&self, is_content: bool) {
        *self.editing_id.borrow_mut() = None;
        self.editor_is_content.set(is_content);
        self.editor_heading.set_label(if is_content {
            "NEW CONTENT IDEA"
        } else {
            "NEW EVENT"
        });
        self.kind_content_btn.set_active(is_content);
        self.kind_event_btn.set_active(!is_content);
        self.content_fields.set_visible(is_content);
        self.title_entry.set_text("");
        self.date_entry
            .set_text(&self.selected_date.get().to_string());
        self.time_entry
            .set_text(if is_content { "" } else { "10:00" });
        self.channel_entry
            .set_text(if is_content { "YouTube" } else { "" });
        *self.editor_stage.borrow_mut() = "idea".to_string();
        for (k, btn) in &self.stage_buttons {
            btn.set_active(k == "idea");
        }
        self.note_combo.set_selected(0);
        self.open_linked_note.set_visible(false);
        self.notes_buffer.set_text("");
        self.archive_btn.set_visible(false);
        self.editor_box.set_visible(true);
        self.title_entry.grab_focus();
    }

    fn open_existing_editor(&self, ev: &Value) {
        let id = ev["id"].as_str().unwrap_or_default().to_string();
        let is_content = ev["kind"].as_str() == Some("content");
        *self.editing_id.borrow_mut() = Some(id);
        self.editor_is_content.set(is_content);
        self.editor_heading.set_label(if is_content {
            "EDIT CONTENT IDEA"
        } else {
            "EDIT EVENT"
        });
        self.kind_content_btn.set_active(is_content);
        self.kind_event_btn.set_active(!is_content);
        self.content_fields.set_visible(is_content);
        self.title_entry
            .set_text(ev["title"].as_str().unwrap_or(""));
        if let Some(date) = event_date(ev) {
            self.date_entry.set_text(&date.to_string());
        } else {
            self.date_entry
                .set_text(&self.selected_date.get().to_string());
        }
        if ev["all_day"].as_bool().unwrap_or(false) {
            self.time_entry.set_text("");
        } else if let Some(m) = ev["start"]
            .as_i64()
            .and_then(|ms| Local.timestamp_millis_opt(ms).single())
        {
            self.time_entry.set_text(&m.format("%H:%M").to_string());
        } else {
            self.time_entry.set_text("");
        }
        self.channel_entry
            .set_text(ev["channel"].as_str().unwrap_or(""));
        let stage = ev["status"].as_str().unwrap_or("idea").to_string();
        *self.editor_stage.borrow_mut() = stage.clone();
        for (k, btn) in &self.stage_buttons {
            btn.set_active(k == &stage);
        }
        let linked = ev["noteId"].as_str().unwrap_or("");
        let pos = self
            .note_ids
            .borrow()
            .iter()
            .position(|id| id == linked)
            .unwrap_or(0);
        self.note_combo.set_selected(pos as u32);
        self.open_linked_note.set_visible(pos > 0);
        self.notes_buffer
            .set_text(ev["notes"].as_str().unwrap_or(""));
        self.archive_btn.set_visible(true);
        self.editor_box.set_visible(true);
        self.title_entry.grab_focus();
    }

    fn close_editor(&self) {
        *self.editing_id.borrow_mut() = None;
        self.editor_box.set_visible(false);
    }

    fn save_editor(self: &Rc<Self>) {
        let title = self.title_entry.text().trim().to_string();
        if title.is_empty() {
            (self.on_notify)("Add a title first");
            self.title_entry.grab_focus();
            return;
        }
        let date_str = self.date_entry.text().trim().to_string();
        let Ok(date) = NaiveDate::parse_from_str(&date_str, "%Y-%m-%d") else {
            (self.on_notify)("Use YYYY-MM-DD for the date");
            self.date_entry.grab_focus();
            return;
        };
        let time_str = self.time_entry.text().trim().to_string();
        let (all_day, start_ms, end_ms) = if time_str.is_empty() {
            let start = Local
                .from_local_datetime(&date.and_hms_opt(9, 0, 0).unwrap())
                .single()
                .map(|m| m.timestamp_millis())
                .unwrap_or(0);
            (true, start, start + 3_600_000)
        } else if let Ok(time) = NaiveTime::parse_from_str(&time_str, "%H:%M") {
            let start = Local
                .from_local_datetime(&date.and_time(time))
                .single()
                .map(|m| m.timestamp_millis())
                .unwrap_or(0);
            (false, start, start + 3_600_000)
        } else {
            (self.on_notify)("Use HH:MM (24h) or leave time blank for all day");
            self.time_entry.grab_focus();
            return;
        };

        let is_content = self.editor_is_content.get();
        let kind = if is_content { "content" } else { "event" };
        let channel = if is_content {
            self.channel_entry.text().trim().to_string()
        } else {
            String::new()
        };
        let status = if is_content {
            self.editor_stage.borrow().clone()
        } else {
            String::new()
        };
        let note_idx = self.note_combo.selected() as usize;
        let note_id = if is_content {
            self.note_ids
                .borrow()
                .get(note_idx)
                .cloned()
                .unwrap_or_default()
        } else {
            String::new()
        };
        let notes = self
            .notes_buffer
            .text(
                &self.notes_buffer.start_iter(),
                &self.notes_buffer.end_iter(),
                true,
            )
            .to_string();

        let editing = self.editing_id.borrow().clone();
        let result = if let Some(id) = editing {
            self.client.call(
                "events.set",
                json!({
                    "id": id,
                    "title": title,
                    "start": start_ms,
                    "end": end_ms,
                    "allDay": all_day,
                    "kind": kind,
                    "channel": channel,
                    "status": status,
                    "noteId": note_id,
                    "notes": notes,
                }),
            )
        } else {
            self.client.call(
                "events.add",
                json!({
                    "title": title,
                    "start": start_ms,
                    "end": end_ms,
                    "allDay": all_day,
                    "kind": kind,
                    "channel": channel,
                    "status": status,
                    "noteId": note_id,
                    "notes": notes,
                }),
            )
        };
        match result {
            Ok(_) => {
                self.selected_date.set(date);
                self.close_editor();
                self.refresh();
                (self.on_data_changed)();
            }
            Err(error) => (self.on_notify)(&error),
        }
    }

    fn archive_editing(self: &Rc<Self>) {
        let Some(id) = self.editing_id.borrow().clone() else {
            return;
        };
        match self.client.call("events.archive", json!({"id": id})) {
            Ok(_) => {
                self.close_editor();
                self.refresh();
                (self.on_data_changed)();
                (self.on_notify)("Archived");
            }
            Err(error) => (self.on_notify)(&error),
        }
    }

    fn add_task_on_selected_day(self: &Rc<Self>) {
        let title = self.task_schedule_entry.text().trim().to_string();
        if title.is_empty() {
            return;
        }
        let due = self.selected_date.get().to_string();
        match self
            .client
            .call("tasks.add", json!({"title": title, "due": due}))
        {
            Ok(_) => {
                self.task_schedule_entry.set_text("");
                self.refresh();
                (self.on_data_changed)();
            }
            Err(error) => (self.on_notify)(&error),
        }
    }

    fn assign_existing_task_to_selected_day(self: &Rc<Self>) {
        let idx = self.existing_task_combo.selected() as usize;
        let Some(id) = self.existing_task_ids.borrow().get(idx).cloned() else {
            return;
        };
        if id.is_empty() {
            return;
        }
        let due = self.selected_date.get().to_string();
        match self.client.call("tasks.set", json!({"id": id, "due": due})) {
            Ok(_) => {
                self.refresh();
                (self.on_data_changed)();
                (self.on_notify)("Task scheduled on calendar");
            }
            Err(error) => (self.on_notify)(&error),
        }
    }
}

#[derive(Clone)]
enum CalendarEntry {
    Event(Value),
    Task(Value),
}

fn matches_status_filter(filter: &str, entry: &CalendarEntry) -> bool {
    match filter {
        "all" => true,
        "open" => match entry {
            CalendarEntry::Event(ev) => {
                if ev["kind"].as_str() == Some("content") {
                    content_status(ev) != "published"
                } else {
                    true
                }
            }
            CalendarEntry::Task(task) => !task["done"].as_bool().unwrap_or(false),
        },
        "done" => match entry {
            CalendarEntry::Event(ev) => {
                ev["kind"].as_str() == Some("content") && content_status(ev) == "published"
            }
            CalendarEntry::Task(task) => task["done"].as_bool().unwrap_or(false),
        },
        stage @ ("idea" | "scripted" | "production" | "ready") => match entry {
            CalendarEntry::Event(ev) => {
                ev["kind"].as_str() == Some("content") && content_status(ev) == stage
            }
            CalendarEntry::Task(_) => false,
        },
        _ => true,
    }
}

fn status_pill_markup(text: &str, dot_color: Option<&str>, count: Option<usize>) -> String {
    let mut out = String::new();
    if let Some(color) = dot_color {
        out.push_str(&format!("<span foreground=\"{color}\">●</span> "));
    }
    out.push_str(text);
    if let Some(n) = count {
        out.push_str(&format!(" <span foreground=\"#7f7462\">{n}</span>"));
    }
    out
}

fn event_date(event: &Value) -> Option<NaiveDate> {
    event["start"]
        .as_i64()
        .and_then(|ms| Local.timestamp_millis_opt(ms).single())
        .map(|moment| moment.date_naive())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_content_statuses() {
        assert_eq!(content_status(&json!({"status": "idea"})), "idea");
        assert_eq!(content_status(&json!({"status": "SCRIPTED"})), "scripted");
        assert_eq!(
            content_status(&json!({"status": "production"})),
            "production"
        );
        assert_eq!(content_status(&json!({"status": "ready"})), "ready");
        assert_eq!(content_status(&json!({"status": "published"})), "published");
        assert_eq!(content_status(&json!({"status": "done"})), "published");
        assert_eq!(content_status(&json!({})), "idea");
    }

    #[test]
    fn filters_calendar_entries_by_status() {
        let idea = CalendarEntry::Event(json!({"kind": "content", "status": "idea"}));
        let ready = CalendarEntry::Event(json!({"kind": "content", "status": "ready"}));
        let published = CalendarEntry::Event(json!({"kind": "content", "status": "published"}));
        let plain = CalendarEntry::Event(json!({"title": "Sync"}));
        let open_task = CalendarEntry::Task(json!({"title": "Do it", "done": false}));
        let done_task = CalendarEntry::Task(json!({"title": "Done", "done": true}));

        assert!(matches_status_filter("all", &idea));
        assert!(matches_status_filter("open", &idea));
        assert!(matches_status_filter("open", &ready));
        assert!(!matches_status_filter("open", &published));
        assert!(matches_status_filter("open", &plain));
        assert!(matches_status_filter("open", &open_task));
        assert!(!matches_status_filter("open", &done_task));

        assert!(matches_status_filter("ready", &ready));
        assert!(!matches_status_filter("ready", &idea));
        assert!(!matches_status_filter("ready", &open_task));

        assert!(matches_status_filter("done", &published));
        assert!(matches_status_filter("done", &done_task));
        assert!(!matches_status_filter("done", &idea));
        assert!(!matches_status_filter("done", &open_task));
    }
}
