//! Saturn's standalone GTK view.
//!
//! A client of `saturn-core`: the view never touches `workspace.json`, it sends
//! JSON-RPC calls over the local socket. This file is the card workspace:
//! Tasks, Notepad, Focus, Events and a Library shelf.

mod coach_ui;
mod rpc;
mod state;
mod theme;

use adw::prelude::*;
use chrono::{Duration as ChronoDuration, Local, NaiveDate, TimeZone, Timelike};
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

use rpc::RpcClient;

const APP_ID: &str = "io.github.k0d3d.Saturn";
const MARK: &[u8] = include_bytes!("../../../assets/saturn.png");

const SLOGANS: &[&str] = &[
    "The hour is fixed; the day is yours to shape.",
    "A little, well done, beats a great deal, imperfectly.",
    "Attention is the only budget that never refunds.",
    "Make the day small enough to finish.",
];

struct App {
    window: adw::ApplicationWindow,
    toast: adw::ToastOverlay,
    client: RpcClient,
    task_count: gtk::Label,
    task_attention: gtk::Label,
    task_list: gtk::ListBox,
    task_stack: gtk::Stack,
    task_filter: RefCell<String>,
    task_filters: Vec<(String, gtk::ToggleButton)>,
    task_filter_row: gtk::Box,
    tasks: RefCell<Vec<Value>>,
    task_title: gtk::TextView,
    task_due: gtk::Entry,
    task_body: gtk::TextView,
    task_archive: gtk::Button,
    task_save: gtk::Button,
    task_loading: Cell<bool>,
    task_save_source: RefCell<Option<glib::SourceId>>,
    tag_cloud: gtk::FlowBox,
    tag_scroll: gtk::ScrolledWindow,
    tag_filter: RefCell<Option<String>>,
    selected_task: RefCell<Option<String>>,
    detail_back: gtk::Button,
    add_title: gtk::Entry,
    add_due: gtk::Entry,
    note_date: Cell<NaiveDate>,
    note_date_label: gtk::Label,
    note_buffer: gtk::TextBuffer,
    note_words: gtk::Label,
    note_loading: Cell<bool>,
    note_save_source: RefCell<Option<glib::SourceId>>,
    note_prev: gtk::Button,
    note_next: gtk::Button,
    note_today: gtk::Button,
    new_note: gtk::Button,
    events_list: gtk::ListBox,
    events_count: gtk::Label,
    event_add: gtk::Entry,
    event_today: Cell<bool>,
    event_upcoming: gtk::ToggleButton,
    event_day: gtk::ToggleButton,
    focus_time: gtk::Label,
    focus_hint: gtk::Label,
    focus_title: gtk::Label,
    focus_today: gtk::Label,
    focus_dial: gtk::DrawingArea,
    focus_state: Rc<Cell<f64>>,
    focus_running: Cell<bool>,
    focus_elapsed: Cell<f64>,
    focus_duration: Cell<f64>,
    focus_presets: Vec<(&'static str, gtk::Button)>,
    focus_custom: gtk::Entry,
    focus_click: gtk::GestureClick,
    library_list: gtk::ListBox,
    library_count: gtk::Label,
    view_stack: gtk::Stack,
    workspace_button: gtk::Button,
    coach_button: gtk::Button,
    coach: RefCell<Option<Rc<coach_ui::CoachUi>>>,
    hold: RefCell<Option<gtk::gio::ApplicationHoldGuard>>,
    window_visible: Cell<bool>,
    status_left: gtk::Label,
}

fn main() -> glib::ExitCode {
    let application = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let state: Rc<RefCell<Option<Rc<App>>>> = Rc::new(RefCell::new(None));
    application.connect_startup(|_| {
        let provider = gtk::CssProvider::new();
        provider.load_from_data(theme::CSS);
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    {
        let state = Rc::clone(&state);
        application.connect_activate(move |application| {
            if state.borrow().is_some() {
                return;
            }
            match core_socket() {
                Ok(socket) => {
                    let client = RpcClient::new(socket);
                    let app = build_ui(application, client);
                    app.refresh_all();
                    app.window.present();
                    app.restore();
                    *state.borrow_mut() = Some(app);
                }
                Err(error) => {
                    eprintln!("saturn: {error}");
                    let window = adw::ApplicationWindow::builder()
                        .application(application)
                        .title("Saturn")
                        .default_width(520)
                        .default_height(220)
                        .build();
                    let label = gtk::Label::new(Some(&format!(
                        "Saturn could not start its core.\n\n{error}"
                    )));
                    label.set_wrap(true);
                    label.set_margin_top(24);
                    label.set_margin_bottom(24);
                    label.set_margin_start(24);
                    label.set_margin_end(24);
                    window.set_content(Some(&label));
                    window.present();
                }
            }
        });
    }
    {
        let state = Rc::clone(&state);
        application.connect_command_line(move |application, command| {
            let args = command.arguments();
            let toggle = args.iter().any(|arg| arg == "toggle" || arg == "--toggle");
            let quit = args.iter().any(|arg| arg == "quit" || arg == "--quit");
            let desired = if let Some(app) = state.borrow().as_ref() {
                !app.window_visible.get()
            } else {
                true
            };
            if state.borrow().is_none() && !quit {
                application.activate();
            }
            let state = Rc::clone(&state);
            glib::idle_add_local_once(move || {
                let Some(app) = state.borrow().as_ref().cloned() else {
                    return;
                };
                if quit {
                    app.quit();
                } else if toggle {
                    if desired {
                        app.show_window();
                    } else {
                        app.hide_window();
                    }
                } else {
                    app.show_window();
                }
            });
            0.into()
        });
    }
    application.run()
}

fn core_socket() -> Result<PathBuf, String> {
    let socket = saturn_core::socket_path();
    if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
        return Ok(socket);
    }
    let core = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("saturn-core")))
        .filter(|path| path.exists())
        .unwrap_or_else(|| PathBuf::from("saturn-core"));
    Command::new(&core)
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Could not start {}: {error}", core.display()))?;
    for _ in 0..60 {
        if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
            return Ok(socket);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("saturn-core did not open {}", socket.display()))
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class(class);
    label.set_xalign(0.0);
    label
}

fn card(title: &str) -> (gtk::Box, gtk::Box, gtk::Box) {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("card");
    root.set_hexpand(true);
    root.set_vexpand(true);
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    header.set_margin_top(14);
    header.set_margin_bottom(8);
    header.set_margin_start(16);
    header.set_margin_end(16);
    header.append(&label(title, "card-title"));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.set_margin_start(16);
    body.set_margin_end(16);
    body.set_margin_bottom(14);
    body.set_vexpand(true);
    root.append(&header);
    root.append(&body);
    (root, header, body)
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

fn build_ui(application: &adw::Application, client: RpcClient) -> Rc<App> {
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("Saturn")
        .default_width(1520)
        .default_height(940)
        .build();
    window.set_decorated(false);
    window.add_css_class("saturn");

    // Header: brand, tagline, nav, close.
    let mark = gtk::Image::from_paintable(
        gtk::gdk::Texture::from_bytes(&glib::Bytes::from_static(MARK))
            .ok()
            .as_ref(),
    );
    mark.set_pixel_size(44);
    mark.set_valign(gtk::Align::Center);
    let brand = gtk::Box::new(gtk::Orientation::Vertical, 1);
    brand.set_valign(gtk::Align::Center);
    brand.set_size_request(-1, 50);
    brand.append(&label("Saturn", "brand-title"));
    let tagline = label(SLOGANS[0], "brand-tagline");
    tagline.set_valign(gtk::Align::Start);
    brand.append(&tagline);
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    header.set_margin_top(16);
    header.set_margin_bottom(8);
    header.set_margin_start(24);
    header.set_margin_end(20);
    header.append(&mark);
    header.append(&brand);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);
    let nav = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    nav.set_valign(gtk::Align::Center);
    let workspace = gtk::Button::with_label("Workspace");
    workspace.add_css_class("nav");
    workspace.add_css_class("nav-active");
    nav.append(&workspace);
    let mut nav_buttons = Vec::new();
    for name in ["Coach", "Insights", "Connections", "Frost"] {
        let button = gtk::Button::with_label(name);
        button.add_css_class("nav");
        nav.append(&button);
        nav_buttons.push((name, button));
    }
    header.append(&nav);
    let close = gtk::Button::with_label("×");
    close.add_css_class("window-close");
    close.set_valign(gtk::Align::Center);
    header.append(&close);
    let handle = gtk::WindowHandle::new();
    handle.set_child(Some(&header));

    // Tasks card.
    let (task_card, task_header, task_body) = card("Today's tasks");
    let task_attention = label("●", "attention");
    task_attention.set_visible(false);
    task_attention.set_valign(gtk::Align::Center);
    task_header.prepend(&task_attention);
    let task_count = label("", "card-count");
    task_count.set_hexpand(true);
    task_count.set_halign(gtk::Align::End);
    task_header.append(&task_count);
    let filter_row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let mut task_filters = Vec::new();
    for (key, text) in [
        ("today", "Today"),
        ("upcoming", "Upcoming"),
        ("all", "All"),
        ("done", "Done"),
        ("archive", "Archive"),
        ("tags", "Tags"),
    ] {
        let button = gtk::ToggleButton::with_label(text);
        button.add_css_class("filter-tab");
        button.set_active(key == "today");
        filter_row.append(&button);
        task_filters.push((key.to_string(), button));
    }
    task_body.append(&filter_row);
    let task_list = gtk::ListBox::new();
    task_list.set_selection_mode(gtk::SelectionMode::Single);
    task_list.add_css_class("task-list");
    let task_scroll = scroll(&task_list);
    let tag_cloud = gtk::FlowBox::new();
    tag_cloud.set_selection_mode(gtk::SelectionMode::None);
    tag_cloud.set_max_children_per_line(4);
    tag_cloud.set_column_spacing(4);
    tag_cloud.set_row_spacing(4);
    tag_cloud.set_halign(gtk::Align::Start);
    let tag_scroll = scroll(&tag_cloud);
    tag_scroll.set_vexpand(false);
    tag_scroll.set_height_request(112);
    tag_scroll.set_visible(false);
    let add_title = gtk::Entry::builder()
        .placeholder_text("Add a task — try \"tomorrow\"")
        .build();
    add_title.add_css_class("add-entry");
    add_title.set_width_chars(10);
    add_title.set_hexpand(true);
    let add_due = gtk::Entry::builder()
        .placeholder_text("Due date (optional) · Enter to add")
        .build();
    add_due.add_css_class("add-entry");
    add_due.set_width_chars(10);
    add_due.set_hexpand(true);
    let list_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    list_page.set_vexpand(true);
    list_page.append(&tag_scroll);
    list_page.append(&task_scroll);
    list_page.append(&add_title);
    list_page.append(&add_due);

    let detail_back = gtk::Button::with_label("‹  Back");
    detail_back.add_css_class("tab");
    detail_back.set_halign(gtk::Align::Start);
    let detail_title_buffer = gtk::TextBuffer::new(None);
    let detail_title = gtk::TextView::builder()
        .buffer(&detail_title_buffer)
        .wrap_mode(gtk::WrapMode::Word)
        .height_request(64)
        .build();
    detail_title.add_css_class("editor");
    let detail_due = gtk::Entry::builder()
        .placeholder_text("Due: today, tomorrow, next friday or 2027-01-02")
        .build();
    detail_due.add_css_class("add-entry");
    let detail_buffer = gtk::TextBuffer::new(None);
    let detail_body = gtk::TextView::builder()
        .buffer(&detail_buffer)
        .wrap_mode(gtk::WrapMode::Word)
        .build();
    detail_body.add_css_class("editor");
    let detail_save = gtk::Button::with_label("Done");
    detail_save.add_css_class("tab");
    let detail_archive = gtk::Button::with_label("Archive");
    detail_archive.add_css_class("tab");
    let detail_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    detail_actions.set_halign(gtk::Align::End);
    detail_actions.append(&detail_archive);
    detail_actions.append(&detail_save);
    let detail_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    detail_page.set_vexpand(true);
    detail_page.append(&detail_back);
    detail_page.append(&detail_title);
    detail_page.append(&detail_due);
    detail_page.append(&scroll(&detail_body));
    detail_page.append(&detail_actions);
    let task_stack = gtk::Stack::new();
    task_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    task_stack.set_vexpand(true);
    task_stack.add_named(&list_page, Some("list"));
    task_stack.add_named(&detail_page, Some("detail"));
    task_body.append(&task_stack);

    // Notepad card.
    let (note_card, note_header, note_body) = card("Notepad");
    let note_meta = label("DAILY HUB", "card-count");
    note_meta.set_hexpand(true);
    note_meta.set_halign(gtk::Align::End);
    note_header.append(&note_meta);
    let new_note = gtk::Button::with_label("+ New note");
    new_note.add_css_class("tab");
    note_header.append(&new_note);
    let note_date_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let note_prev = gtk::Button::with_label("‹");
    note_prev.add_css_class("tab");
    let note_next = gtk::Button::with_label("›");
    note_next.add_css_class("tab");
    let note_today = gtk::Button::with_label("Today");
    note_today.add_css_class("tab");
    let note_date_label = label("Today", "card-count");
    note_date_label.set_hexpand(true);
    note_date_label.set_halign(gtk::Align::Center);
    note_date_row.append(&note_prev);
    note_date_row.append(&note_date_label);
    note_date_row.append(&note_next);
    note_date_row.append(&note_today);
    note_body.append(&note_date_row);
    let note_buffer = gtk::TextBuffer::new(None);
    let note_view = gtk::TextView::builder()
        .buffer(&note_buffer)
        .wrap_mode(gtk::WrapMode::Word)
        .build();
    note_view.add_css_class("editor");
    note_body.append(&scroll(&note_view));
    let note_footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let note_words = label("0 words", "library-meta");
    note_words.set_hexpand(true);
    let note_hint = label("Ctrl+Enter → task", "library-meta");
    note_hint.set_halign(gtk::Align::End);
    note_footer.append(&note_words);
    note_footer.append(&note_hint);
    note_body.append(&note_footer);

    // Events card.
    let (event_card, event_header, event_body) = card("Events");
    let events_count = label("", "card-count");
    events_count.set_hexpand(true);
    events_count.set_halign(gtk::Align::End);
    event_header.append(&events_count);
    let event_tabs = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let event_upcoming = gtk::ToggleButton::with_label("Upcoming");
    event_upcoming.add_css_class("filter-tab");
    event_upcoming.set_active(true);
    let event_day = gtk::ToggleButton::with_label("Day");
    event_day.add_css_class("filter-tab");
    event_tabs.append(&event_upcoming);
    event_tabs.append(&event_day);
    let event_local = label("LOCAL", "card-count");
    event_local.set_hexpand(true);
    event_local.set_halign(gtk::Align::End);
    event_tabs.append(&event_local);
    event_body.append(&event_tabs);
    let events_list = gtk::ListBox::new();
    events_list.set_selection_mode(gtk::SelectionMode::None);
    event_body.append(&scroll(&events_list));
    let event_add = gtk::Entry::builder()
        .placeholder_text("Add an event — Enter to add")
        .build();
    event_add.add_css_class("add-entry");
    event_body.append(&event_add);

    // Focus card.
    let (focus_card, focus_header, focus_body) = card("Focus");
    let focus_meta = label("TIMER", "card-count");
    focus_meta.set_hexpand(true);
    focus_meta.set_halign(gtk::Align::End);
    focus_header.append(&focus_meta);
    let focus_title = label("Open focus", "focus-title");
    focus_body.append(&focus_title);
    let focus_state = Rc::new(Cell::new(0.0f64));
    let focus_dial = gtk::DrawingArea::new();
    focus_dial.set_content_width(188);
    focus_dial.set_content_height(188);
    focus_dial.set_halign(gtk::Align::Center);
    focus_dial.set_valign(gtk::Align::Center);
    {
        let state = Rc::clone(&focus_state);
        focus_dial.set_draw_func(move |_, cr, width, height| {
            let cx = width as f64 / 2.0;
            let cy = height as f64 / 2.0;
            let radius = (width.min(height) as f64) / 2.0 - 8.0;
            cr.set_line_width(2.0);
            let _ = cr.set_source_rgba(0.91, 0.87, 0.81, 0.10);
            let _ = cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            let fraction = state.get().clamp(0.0, 1.0);
            if fraction > 0.0 {
                cr.set_line_width(3.0);
                let _ = cr.set_source_rgba(0.816, 0.647, 0.290, 0.95);
                let _ = cr.arc(
                    cx,
                    cy,
                    radius,
                    -std::f64::consts::FRAC_PI_2,
                    -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * fraction,
                );
                let _ = cr.stroke();
            }
        });
    }
    let focus_time = label("25:00", "dial-time");
    focus_time.set_halign(gtk::Align::Center);
    let focus_hint = label("tap to start", "dial-hint");
    focus_hint.set_halign(gtk::Align::Center);
    let dial_center = gtk::Box::new(gtk::Orientation::Vertical, 0);
    dial_center.set_halign(gtk::Align::Center);
    dial_center.set_valign(gtk::Align::Center);
    dial_center.append(&focus_time);
    dial_center.append(&focus_hint);
    let dial_overlay = gtk::Overlay::new();
    dial_overlay.set_child(Some(&focus_dial));
    dial_overlay.add_overlay(&dial_center);
    let focus_click = gtk::GestureClick::new();
    focus_click.set_button(1);
    dial_overlay.add_controller(focus_click.clone());
    focus_body.append(&dial_overlay);
    let presets_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    presets_row.set_halign(gtk::Align::Center);
    let mut focus_presets = Vec::new();
    for (key, text) in [("25", "25m"), ("50", "50m"), ("inf", "∞"), ("5", "+5m")] {
        let button = gtk::Button::with_label(text);
        button.add_css_class("preset");
        presets_row.append(&button);
        focus_presets.push((key, button));
    }
    focus_body.append(&presets_row);
    let focus_custom = gtk::Entry::builder()
        .placeholder_text("Custom minutes · Enter")
        .build();
    focus_custom.add_css_class("add-entry");
    focus_body.append(&focus_custom);
    let focus_today = label("0 minutes focused today", "library-meta");
    focus_today.set_halign(gtk::Align::Center);
    focus_body.append(&focus_today);

    // Library card.
    let (library_card, library_header, library_body) = card("Library");
    let library_count = label("", "card-count");
    library_count.set_hexpand(true);
    library_count.set_halign(gtk::Align::End);
    library_header.append(&library_count);
    let library_list = gtk::ListBox::new();
    library_list.set_selection_mode(gtk::SelectionMode::Single);
    library_body.append(&scroll(&library_list));

    // Grid.
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(14)
        .row_spacing(14)
        .margin_start(24)
        .margin_end(24)
        .margin_top(8)
        .margin_bottom(8)
        .vexpand(true)
        .build();
    grid.attach(&task_card, 0, 0, 1, 2);
    grid.attach(&note_card, 1, 0, 1, 1);
    grid.attach(&focus_card, 1, 1, 1, 1);
    grid.attach(&event_card, 2, 0, 1, 1);
    grid.attach(&library_card, 2, 1, 1, 1);

    // Status.
    let status = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    status.set_margin_top(4);
    status.set_margin_bottom(10);
    status.set_margin_start(24);
    status.set_margin_end(24);
    let status_left = label("Local workspace", "status");
    status_left.set_hexpand(true);
    let status_right = label(
        &format!("v{} · local only", env!("CARGO_PKG_VERSION")),
        "status",
    );
    status_right.set_halign(gtk::Align::End);
    status.append(&status_left);
    status.append(&status_right);

    let view_stack = gtk::Stack::new();
    view_stack.set_vexpand(true);
    view_stack.add_named(&grid, Some("workspace"));
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("saturn-root");
    root.append(&handle);
    root.append(&view_stack);
    root.append(&status);
    let toast = adw::ToastOverlay::new();
    toast.set_child(Some(&root));
    window.set_content(Some(&toast));

    let hold = application.hold();
    let app = Rc::new(App {
        window,
        toast,
        client,
        task_count,
        task_attention,
        task_list,
        task_stack,
        task_filter: RefCell::new("today".to_string()),
        task_filters,
        task_filter_row: filter_row.clone(),
        tasks: RefCell::new(Vec::new()),
        task_title: detail_title,
        task_due: detail_due,
        task_body: detail_body,
        task_archive: detail_archive,
        task_save: detail_save,
        task_loading: Cell::new(false),
        task_save_source: RefCell::new(None),
        tag_cloud,
        tag_scroll,
        tag_filter: RefCell::new(None),
        selected_task: RefCell::new(None),
        detail_back,
        add_title,
        add_due,
        note_date: Cell::new(Local::now().date_naive()),
        note_date_label,
        note_buffer,
        note_words,
        note_loading: Cell::new(false),
        note_save_source: RefCell::new(None),
        note_prev,
        note_next,
        note_today,
        new_note,
        events_list,
        events_count,
        event_add,
        event_today: Cell::new(false),
        event_upcoming,
        event_day,
        focus_time,
        focus_hint,
        focus_title,
        focus_today,
        focus_dial,
        focus_state,
        focus_running: Cell::new(false),
        focus_elapsed: Cell::new(0.0),
        focus_duration: Cell::new(1500.0),
        focus_presets,
        focus_custom,
        focus_click,
        library_list,
        library_count,
        view_stack,
        workspace_button: workspace.clone(),
        coach_button: nav_buttons
            .iter()
            .find(|(name, _)| *name == "Coach")
            .map(|(_, button)| button.clone())
            .unwrap_or_else(|| workspace.clone()),
        coach: RefCell::new(None),
        hold: RefCell::new(Some(hold)),
        window_visible: Cell::new(true),
        status_left,
    });
    app.clone().wire(workspace, nav_buttons, close, tagline);
    app
}

impl App {
    fn notify(&self, message: &str) {
        self.toast.add_toast(adw::Toast::new(message));
    }

    fn quit(self: &Rc<Self>) {
        self.hide_window();
        if let Some(coach) = self.coach.borrow().as_ref() {
            coach.clear_media();
        }
        self.hold.borrow_mut().take();
        if let Some(application) = self.window.application() {
            application.quit();
        }
    }

    fn hide_window(self: &Rc<Self>) {
        self.flush_task();
        if let Some(source) = self.note_save_source.borrow_mut().take() {
            source.remove();
        }
        self.save_daily();
        self.window_visible.set(false);
        self.window.set_visible(false);
    }

    fn toggle_visible(self: &Rc<Self>) {
        if self.window_visible.get() {
            self.hide_window();
        } else {
            self.window_visible.set(true);
            self.window.set_visible(true);
            self.window.present();
        }
    }

    fn show_window(&self) {
        self.window_visible.set(true);
        self.window.set_visible(true);
        self.window.present();
    }

    fn show_coach(self: &Rc<Self>) {
        state::set("coach_open", json!(true));
        if self.coach.borrow().is_none() {
            let app = Rc::clone(self);
            let ui = coach_ui::build(
                self.window.upcast_ref::<gtk::Window>(),
                self.client.clone(),
                Rc::new(move || app.show_workspace()),
            );
            self.view_stack.add_named(ui.pane(), Some("coach"));
            *self.coach.borrow_mut() = Some(ui);
        }
        self.view_stack.set_visible_child_name("coach");
        self.coach_button.add_css_class("nav-active");
        self.workspace_button.remove_css_class("nav-active");
        if let Some(ui) = self.coach.borrow().as_ref() {
            ui.refresh();
        }
    }

    fn show_workspace(&self) {
        state::set("coach_open", json!(false));
        self.view_stack.set_visible_child_name("workspace");
        self.workspace_button.add_css_class("nav-active");
        self.coach_button.remove_css_class("nav-active");
    }

    fn wire(
        self: &Rc<Self>,
        workspace: gtk::Button,
        nav_buttons: Vec<(&'static str, gtk::Button)>,
        close: gtk::Button,
        tagline: gtk::Label,
    ) {
        let app = Rc::clone(self);
        close.connect_clicked(move |_| app.hide_window());
        let app = Rc::clone(self);
        workspace.connect_clicked(move |_| app.show_workspace());

        for (name, button) in nav_buttons {
            let app = Rc::clone(self);
            if name == "Coach" {
                button.connect_clicked(move |_| app.show_coach());
                continue;
            }
            button.connect_clicked(move |_| {
                let message = match name {
                    "Insights" => "Insights stay in the Omarchy app for now.",
                    "Connections" => {
                        "Mail and calendar sync stay in Omarchy; this app is local-first."
                    }
                    _ => "Frost needs a compositor capture and stays Omarchy-only.",
                };
                app.notify(message);
            });
        }

        {
            glib::timeout_add_seconds_local(9, move || {
                static INDEX: std::sync::atomic::AtomicUsize =
                    std::sync::atomic::AtomicUsize::new(0);
                let next =
                    (INDEX.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1) % SLOGANS.len();
                tagline.set_label(SLOGANS[next]);
                glib::ControlFlow::Continue
            });
        }

        let filters = self.task_filters.clone();
        for (key, button) in filters {
            let app = Rc::clone(self);
            button.connect_toggled(move |button| {
                if !button.is_active() {
                    return;
                }
                *app.task_filter.borrow_mut() = key.clone();
                state::set_str("task_filter", &key);
                for (other_key, other) in &app.task_filters {
                    other.set_active(other_key == &key);
                }
                app.render_tasks();
            });
        }

        {
            let app = Rc::clone(self);
            self.task_list.connect_row_activated(move |_, row| {
                let id = row.widget_name().to_string();
                if !id.is_empty() {
                    app.open_task(&id);
                }
            });
            let app = Rc::clone(self);
            self.detail_back
                .connect_clicked(move |_| app.close_task_detail());
            let app = Rc::clone(self);
            self.task_save
                .connect_clicked(move |_| app.close_task_detail());
            let app = Rc::clone(self);
            self.task_title
                .buffer()
                .connect_changed(move |_| app.task_changed());
            let app = Rc::clone(self);
            self.task_due.connect_changed(move |_| app.task_changed());
            let app = Rc::clone(self);
            self.task_archive
                .connect_clicked(move |_| app.archive_task());
        }

        for entry in [self.add_title.clone(), self.add_due.clone()] {
            let app = Rc::clone(self);
            entry.connect_activate(move |_| app.add_task());
        }

        {
            let app = Rc::clone(self);
            self.note_prev
                .connect_clicked(move |_| app.shift_note_day(-1));
            let app = Rc::clone(self);
            self.note_next
                .connect_clicked(move |_| app.shift_note_day(1));
            let app = Rc::clone(self);
            self.note_today
                .connect_clicked(move |_| app.go_note_today());
            let app = Rc::clone(self);
            self.new_note.connect_clicked(move |_| app.new_note());
            let app = Rc::clone(self);
            self.note_buffer
                .connect_changed(move |_| app.note_changed());
        }

        for (key, button) in self.focus_presets.clone() {
            let app = Rc::clone(self);
            button.connect_clicked(move |_| match key {
                "25" => app.set_focus_duration(25.0 * 60.0),
                "50" => app.set_focus_duration(50.0 * 60.0),
                "inf" => app.set_focus_duration(0.0),
                _ => app.add_focus_minutes(5.0),
            });
        }

        {
            let app = Rc::clone(self);
            self.focus_custom.connect_activate(move |entry| {
                if let Ok(minutes) = entry.text().trim().parse::<f64>() {
                    if minutes > 0.0 {
                        app.set_focus_duration(minutes * 60.0);
                        entry.set_text("");
                    }
                }
            });
            let app = Rc::clone(self);
            self.focus_click
                .connect_released(move |_, _, _, _| app.toggle_focus());
            let app = Rc::clone(self);
            glib::timeout_add_seconds_local(1, move || {
                app.tick_focus();
                glib::ControlFlow::Continue
            });
        }

        for button in [self.event_upcoming.clone(), self.event_day.clone()] {
            let app = Rc::clone(self);
            button.connect_toggled(move |button| {
                if !button.is_active() {
                    return;
                }
                let day = button == &app.event_day;
                app.event_today.set(day);
                app.event_upcoming.set_active(!day);
                app.event_day.set_active(day);
                app.refresh_events();
            });
        }
        {
            let app = Rc::clone(self);
            self.event_add
                .connect_activate(move |entry| app.add_event(entry));
        }

        {
            let app = Rc::clone(self);
            self.library_list.connect_row_activated(move |_, row| {
                let id = row.widget_name().to_string();
                if !id.is_empty() {
                    app.open_library_note(&id);
                }
            });
        }

        {
            let app = Rc::clone(self);
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    if app.task_stack.visible_child_name().as_deref() == Some("detail") {
                        app.close_task_detail();
                    } else if app.view_stack.visible_child_name().as_deref() == Some("coach") {
                        app.show_workspace();
                    } else {
                        app.hide_window();
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            self.window.add_controller(keys);
        }

        self.watch_core();
        #[cfg(target_os = "linux")]
        start_tray(Rc::clone(self));
    }

    fn watch_core(self: &Rc<Self>) {
        let (sender, receiver) = std::sync::mpsc::channel::<String>();
        let socket = self.client.socket.clone();
        std::thread::spawn(move || {
            loop {
                if let Ok(stream) = UnixStream::connect(&socket) {
                    let reader = BufReader::new(stream);
                    for line in reader.lines() {
                        let Ok(line) = line else { break };
                        let Ok(value) = serde_json::from_str::<Value>(&line) else {
                            continue;
                        };
                        if let Some(method) = value.get("method").and_then(Value::as_str) {
                            let _ = sender.send(method.to_string());
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        let app = Rc::clone(self);
        glib::timeout_add_local(Duration::from_millis(200), move || {
            while let Ok(method) = receiver.try_recv() {
                match method.as_str() {
                    "tasks.changed" => app.refresh_tasks(),
                    "notes.changed" => app.refresh_library(),
                    "events.changed" => app.refresh_events(),
                    "focus.changed" => app.refresh_focus(),
                    _ => {}
                }
            }
            glib::ControlFlow::Continue
        });
    }

    fn refresh_all(self: &Rc<Self>) {
        self.refresh_tasks();
        self.load_daily();
        self.refresh_events();
        self.refresh_focus();
        self.refresh_library();
    }

    fn restore(self: &Rc<Self>) {
        if let Some(filter) = state::get_string("task_filter") {
            *self.task_filter.borrow_mut() = filter.clone();
            for (key, button) in &self.task_filters {
                button.set_active(key == &filter);
            }
        }
        if let Some(tag) = state::get_string("tag_filter") {
            *self.tag_filter.borrow_mut() = Some(tag);
        }
        self.render_tasks();
        if let Some(date) = state::get_string("note_date") {
            if let Ok(date) = NaiveDate::parse_from_str(&date, "%Y-%m-%d") {
                self.note_date.set(date);
                self.load_daily();
            }
        }
        if let Some(id) = state::get_string("selected_task") {
            if !id.is_empty() {
                self.open_task(&id);
            }
        }
        if state::get("coach_open").as_bool().unwrap_or(false) {
            self.show_coach();
        }
    }

    // ---------- Tasks ----------

    fn refresh_tasks(self: &Rc<Self>) {
        match self.client.call("tasks.list", json!({})) {
            Ok(result) => {
                *self.tasks.borrow_mut() = result["tasks"].as_array().cloned().unwrap_or_default();
                self.render_tasks();
            }
            Err(error) => self.notify(&error),
        }
    }

    fn filtered_tasks(&self) -> Vec<Value> {
        let today = Local::now().date_naive();
        let filter = self.task_filter.borrow().clone();
        let tag = self.tag_filter.borrow().clone();
        let mut tasks: Vec<Value> = self
            .tasks
            .borrow()
            .iter()
            .filter(|task| {
                let done = task["done"].as_bool().unwrap_or(false);
                let archived = task["archived"].as_bool().unwrap_or(false);
                let due = task["due"]
                    .as_str()
                    .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok());
                match filter.as_str() {
                    "upcoming" => !done && !archived && due.is_some_and(|date| date > today),
                    "all" => !archived,
                    "done" => done && !archived,
                    "archive" => archived,
                    "tags" => {
                        !archived
                            && tag.as_ref().is_none_or(|tag| {
                                task["tags"].as_array().is_some_and(|tags| {
                                    tags.iter().any(|item| item.as_str() == Some(tag))
                                })
                            })
                    }
                    _ => !done && !archived,
                }
            })
            .cloned()
            .collect();
        tasks.sort_by(|left, right| {
            right["createdAt"]
                .as_i64()
                .unwrap_or(0)
                .cmp(&left["createdAt"].as_i64().unwrap_or(0))
        });
        tasks
    }

    fn render_tasks(self: &Rc<Self>) {
        while let Some(child) = self.task_list.first_child() {
            self.task_list.remove(&child);
        }
        let tasks = self.filtered_tasks();
        let tags_mode = self.task_filter.borrow().as_str() == "tags";
        self.tag_scroll.set_visible(tags_mode);
        let tag_count = if tags_mode {
            self.render_tag_cloud()
        } else {
            0
        };
        let today = Local::now().date_naive();
        let mut groups: Vec<(String, Vec<&Value>)> = Vec::new();
        for task in &tasks {
            let date = task["createdAt"]
                .as_i64()
                .and_then(|ms| Local.timestamp_millis_opt(ms).single())
                .map(|moment| moment.date_naive());
            let key = match date {
                Some(date) if date == today => "TODAY".to_string(),
                Some(date) if date == today - ChronoDuration::days(1) => "YESTERDAY".to_string(),
                Some(date) => date.format("%m/%d/%y").to_string(),
                None => "OLDER".to_string(),
            };
            if groups.last().map(|group| group.0.as_str()) == Some(key.as_str()) {
                groups.last_mut().unwrap().1.push(task);
            } else {
                groups.push((key, vec![task]));
            }
        }
        for (title, group) in groups {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_selectable(false);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let name = label(&title, "group-header");
            name.set_hexpand(true);
            let count = label(&format!("{}", group.len()), "group-header");
            count.set_halign(gtk::Align::End);
            line.append(&name);
            line.append(&count);
            row.set_child(Some(&line));
            self.task_list.append(&row);
            for task in group {
                self.task_row(task);
            }
        }
        let open = self
            .tasks
            .borrow()
            .iter()
            .filter(|task| {
                !task["done"].as_bool().unwrap_or(false)
                    && !task["archived"].as_bool().unwrap_or(false)
            })
            .count();
        let today_date = Local::now().date_naive();
        let overdue = self.tasks.borrow().iter().any(|task| {
            !task["done"].as_bool().unwrap_or(false)
                && !task["archived"].as_bool().unwrap_or(false)
                && task["due"]
                    .as_str()
                    .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
                    .is_some_and(|due| due < today_date)
        });
        self.task_attention.set_visible(overdue);
        if tags_mode {
            self.task_count
                .set_label(&format!("{tag_count} tags · {} tasks", tasks.len()));
        } else {
            self.task_count
                .set_label(&format!("{open} open · {} shown", tasks.len()));
        }
        self.status_left
            .set_label(&format!("{open} open · local workspace"));
    }

    fn render_tag_cloud(self: &Rc<Self>) -> usize {
        while let Some(child) = self.tag_cloud.first_child() {
            self.tag_cloud.remove(&child);
        }
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for task in self.tasks.borrow().iter() {
            if task["archived"].as_bool().unwrap_or(false) {
                continue;
            }
            if let Some(tags) = task["tags"].as_array() {
                for tag in tags {
                    if let Some(tag) = tag.as_str() {
                        *counts.entry(tag.to_string()).or_default() += 1;
                    }
                }
            }
        }
        let selected = self.tag_filter.borrow().clone();
        if selected.is_some() {
            let clear = gtk::Button::with_label("× clear");
            clear.add_css_class("tag-pill");
            clear.add_css_class("tag-clear");
            self.tag_cloud.append(&clear);
            let app = Rc::clone(self);
            clear.connect_clicked(move |_| {
                *app.tag_filter.borrow_mut() = None;
                state::set("tag_filter", Value::Null);
                let app = Rc::clone(&app);
                glib::timeout_add_local_once(Duration::from_millis(1), move || app.render_tasks());
            });
        }
        if counts.is_empty() {
            let empty = label("No tags yet", "library-meta");
            empty.set_margin_top(8);
            self.tag_cloud.append(&empty);
            return 0;
        }
        let mut entries: Vec<(String, usize)> = counts.into_iter().collect();
        entries.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
        for (tag, count) in &entries {
            let button = gtk::ToggleButton::new();
            button.add_css_class("tag-pill");
            button.add_css_class(&format!("tag-size-{}", (*count).min(6)));
            let text = label(&format!("#{tag}"), "tag-label");
            button.set_child(Some(&text));
            button.set_active(selected.as_deref() == Some(tag.as_str()));
            button.set_tooltip_text(Some(&format!("{count} tasks")));
            self.tag_cloud.append(&button);
            let app = Rc::clone(self);
            let tag = tag.clone();
            button.connect_toggled(move |button| {
                let value = if button.is_active() {
                    Some(tag.clone())
                } else {
                    None
                };
                *app.tag_filter.borrow_mut() = value.clone();
                state::set(
                    "tag_filter",
                    value.as_ref().map(|tag| json!(tag)).unwrap_or(Value::Null),
                );
                let app = Rc::clone(&app);
                glib::timeout_add_local_once(Duration::from_millis(1), move || app.render_tasks());
            });
        }
        entries.len()
    }

    fn task_row(self: &Rc<Self>, task: &Value) {
        let id = task["id"].as_str().unwrap_or_default().to_string();
        let title = task["title"].as_str().unwrap_or("Untitled");
        let done = task["done"].as_bool().unwrap_or(false);
        let row = gtk::ListBoxRow::new();
        row.add_css_class("task-row");
        row.set_activatable(true);
        row.set_widget_name(&id);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        line.set_margin_top(7);
        line.set_margin_bottom(7);
        line.set_margin_start(8);
        line.set_margin_end(8);
        let check = gtk::ToggleButton::with_label("✓");
        check.add_css_class("check-circle");
        check.set_active(done);
        check.set_valign(gtk::Align::Center);
        check.set_can_focus(false);
        let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
        text.set_hexpand(true);
        let task_title = label(title, "task-title");
        task_title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        task_title.set_wrap(true);
        task_title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        task_title.set_lines(2);
        task_title.set_width_chars(1);
        task_title.set_hexpand(true);
        if done {
            task_title.add_css_class("done");
        }
        let meta = label(&task_meta(task), "task-meta");
        meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
        meta.set_width_chars(1);
        text.append(&task_title);
        if !meta.label().is_empty() {
            text.append(&meta);
        }
        line.append(&check);
        line.append(&text);
        row.set_child(Some(&line));
        self.task_list.append(&row);

        let app = Rc::clone(self);
        let task_id = id.clone();
        check.connect_toggled(move |check| {
            if check.is_active() == done {
                return;
            }
            let app = Rc::clone(&app);
            let task_id = task_id.clone();
            glib::timeout_add_local_once(Duration::from_millis(1), move || {
                if let Err(error) = app.client.call("tasks.toggle", json!({"id": task_id})) {
                    app.notify(&error);
                }
                app.refresh_tasks();
            });
        });
    }

    fn open_task(self: &Rc<Self>, id: &str) {
        let result = match self.client.call("tasks.get", json!({"id": id})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        let task = &result["task"];
        if let Some(source) = self.task_save_source.borrow_mut().take() {
            source.remove();
        }
        self.task_loading.set(true);
        self.task_title
            .buffer()
            .set_text(task["title"].as_str().unwrap_or(""));
        self.task_due.set_text(task["due"].as_str().unwrap_or(""));
        self.task_body
            .buffer()
            .set_text(task["body"].as_str().unwrap_or(""));
        self.task_loading.set(false);
        *self.selected_task.borrow_mut() = Some(id.to_string());
        state::set_str("selected_task", id);
        self.task_filter_row.set_visible(false);
        self.task_stack.set_visible_child_name("detail");
    }

    fn task_changed(self: &Rc<Self>) {
        if self.task_loading.get() || self.selected_task.borrow().is_none() {
            return;
        }
        if let Some(source) = self.task_save_source.borrow_mut().take() {
            source.remove();
        }
        let app = Rc::clone(self);
        let source = glib::timeout_add_local_once(Duration::from_millis(700), move || {
            app.save_task(false);
            *app.task_save_source.borrow_mut() = None;
        });
        *self.task_save_source.borrow_mut() = Some(source);
    }

    fn save_task(self: &Rc<Self>, close: bool) {
        let Some(id) = self.selected_task.borrow().clone() else {
            return;
        };
        let title = buffer_text(&self.task_title.buffer()).trim().to_string();
        if title.is_empty() {
            if close {
                self.notify("A task needs a title");
            }
            return;
        }
        let body = buffer_text(&self.task_body.buffer());
        let due = self.task_due.text().to_string();
        match self.client.call(
            "tasks.set",
            json!({"id": id, "title": title, "body": body, "due": due}),
        ) {
            Ok(_) => {
                self.refresh_tasks();
                if close {
                    self.finish_task_detail();
                }
            }
            Err(error) => self.notify(&error),
        }
    }

    fn flush_task(self: &Rc<Self>) {
        if let Some(source) = self.task_save_source.borrow_mut().take() {
            source.remove();
        }
        if self.selected_task.borrow().is_some() {
            self.save_task(false);
        }
    }

    fn finish_task_detail(self: &Rc<Self>) {
        *self.selected_task.borrow_mut() = None;
        state::set_str("selected_task", "");
        self.task_filter_row.set_visible(true);
        self.task_stack.set_visible_child_name("list");
    }

    fn close_task_detail(self: &Rc<Self>) {
        self.flush_task();
        self.finish_task_detail();
    }

    fn archive_task(self: &Rc<Self>) {
        self.flush_task();
        let Some(id) = self.selected_task.borrow().clone() else {
            return;
        };
        match self.client.call("tasks.archive", json!({"id": id})) {
            Ok(_) => {
                self.finish_task_detail();
                self.refresh_tasks();
                self.notify("Task archived");
            }
            Err(error) => self.notify(&error),
        }
    }

    fn add_task(self: &Rc<Self>) {
        let title = self.add_title.text().trim().to_string();
        if title.is_empty() {
            self.add_title.grab_focus();
            return;
        }
        let due = self.add_due.text().trim().to_string();
        let params = if due.is_empty() {
            json!({"title": title})
        } else {
            json!({"title": title, "due": due})
        };
        match self.client.call("tasks.add", params) {
            Ok(_) => {
                self.add_title.set_text("");
                self.add_due.set_text("");
                self.refresh_tasks();
                self.add_title.grab_focus();
            }
            Err(error) => self.notify(&error),
        }
    }

    // ---------- Notepad ----------

    fn load_daily(self: &Rc<Self>) {
        let result = match self.client.call("notes.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        let date = self.note_date.get().to_string();
        let body = result["daily"][&date].as_str().unwrap_or("").to_string();
        self.note_loading.set(true);
        self.note_buffer.set_text(&body);
        self.note_loading.set(false);
        self.update_note_chrome();
    }

    fn update_note_chrome(self: &Rc<Self>) {
        let today = Local::now().date_naive();
        let date = self.note_date.get();
        self.note_date_label
            .set_label(&date.format("%d %b").to_string());
        self.note_today.set_sensitive(date != today);
        let text = self
            .note_buffer
            .text(
                &self.note_buffer.start_iter(),
                &self.note_buffer.end_iter(),
                true,
            )
            .to_string();
        let words = text.split_whitespace().count();
        self.note_words.set_label(&format!("{words} words"));
    }

    fn note_changed(self: &Rc<Self>) {
        if self.note_loading.get() {
            return;
        }
        self.update_note_chrome();
        if let Some(source) = self.note_save_source.borrow_mut().take() {
            source.remove();
        }
        let app = Rc::clone(self);
        let source = glib::timeout_add_local_once(Duration::from_millis(700), move || {
            app.save_daily();
            *app.note_save_source.borrow_mut() = None;
        });
        *self.note_save_source.borrow_mut() = Some(source);
    }

    fn save_daily(self: &Rc<Self>) {
        let date = self.note_date.get().to_string();
        let body = self
            .note_buffer
            .text(
                &self.note_buffer.start_iter(),
                &self.note_buffer.end_iter(),
                true,
            )
            .to_string();
        if let Err(error) = self
            .client
            .call("notes.daily", json!({"date": date, "body": body}))
        {
            self.notify(&error);
        }
    }

    fn shift_note_day(self: &Rc<Self>, days: i64) {
        self.note_date
            .set(self.note_date.get() + ChronoDuration::days(days));
        state::set_str("note_date", &self.note_date.get().to_string());
        self.load_daily();
    }

    fn go_note_today(self: &Rc<Self>) {
        self.note_date.set(Local::now().date_naive());
        state::set_str("note_date", &self.note_date.get().to_string());
        self.load_daily();
    }

    // ---------- Events ----------

    fn refresh_events(self: &Rc<Self>) {
        let result = match self.client.call("events.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        while let Some(child) = self.events_list.first_child() {
            self.events_list.remove(&child);
        }
        let today = Local::now().date_naive();
        let today_start = Local
            .from_local_datetime(&today.and_hms_opt(0, 0, 0).unwrap())
            .single()
            .map(|moment| moment.timestamp_millis())
            .unwrap_or(0);
        let only_today = self.event_today.get();
        let all: Vec<Value> = result["events"].as_array().cloned().unwrap_or_default();

        let mut sections: Vec<(String, Vec<(Value, bool)>)> = Vec::new();
        if only_today {
            let mut events: Vec<Value> = all
                .into_iter()
                .filter(|event| {
                    event["start"]
                        .as_i64()
                        .and_then(|ms| Local.timestamp_millis_opt(ms).single())
                        .map(|moment| moment.date_naive() == today)
                        .unwrap_or(false)
                })
                .collect();
            events.sort_by_key(|event| event["start"].as_i64().unwrap_or(0));
            if !events.is_empty() {
                sections.push((
                    "TODAY".to_string(),
                    events.into_iter().map(|event| (event, false)).collect(),
                ));
            }
        } else {
            let mut upcoming: Vec<Value> = all
                .iter()
                .filter(|event| event["start"].as_i64().unwrap_or(0) >= today_start)
                .cloned()
                .collect();
            upcoming.sort_by_key(|event| event["start"].as_i64().unwrap_or(0));
            for event in upcoming {
                let moment = event["start"]
                    .as_i64()
                    .and_then(|ms| Local.timestamp_millis_opt(ms).single());
                let key = match moment {
                    Some(moment) if moment.date_naive() == today => "TODAY".to_string(),
                    Some(moment) if moment.date_naive() == today + ChronoDuration::days(1) => {
                        "TOMORROW".to_string()
                    }
                    Some(moment) => moment.format("%a %d %b").to_string(),
                    None => "SOMEDAY".to_string(),
                };
                if let Some((last, items)) = sections.last_mut() {
                    if last == &key {
                        items.push((event, false));
                        continue;
                    }
                }
                sections.push((key, vec![(event, false)]));
            }
            let mut earlier: Vec<Value> = all
                .into_iter()
                .filter(|event| event["start"].as_i64().unwrap_or(0) < today_start)
                .collect();
            earlier.sort_by_key(|event| std::cmp::Reverse(event["start"].as_i64().unwrap_or(0)));
            earlier.truncate(6);
            if !earlier.is_empty() {
                sections.push((
                    "EARLIER".to_string(),
                    earlier.into_iter().map(|event| (event, true)).collect(),
                ));
            }
        }

        let mut shown = 0;
        for (heading, items) in sections {
            let header = gtk::ListBoxRow::new();
            header.set_activatable(false);
            header.set_selectable(false);
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let name = label(&heading, "group-header");
            name.set_hexpand(true);
            let count = label(&format!("{}", items.len()), "group-header");
            count.set_halign(gtk::Align::End);
            head.append(&name);
            head.append(&count);
            header.set_child(Some(&head));
            self.events_list.append(&header);
            for (event, earlier) in items {
                shown += 1;
                let moment = event["start"]
                    .as_i64()
                    .and_then(|ms| Local.timestamp_millis_opt(ms).single());
                let row = gtk::ListBoxRow::new();
                row.set_activatable(false);
                row.set_selectable(false);
                let line = gtk::Box::new(gtk::Orientation::Vertical, 1);
                line.set_margin_top(5);
                line.set_margin_bottom(5);
                line.set_margin_start(8);
                line.set_margin_end(8);
                let event_title = label(event["title"].as_str().unwrap_or("Event"), "task-title");
                event_title.set_ellipsize(gtk::pango::EllipsizeMode::End);
                event_title.set_width_chars(1);
                event_title.set_hexpand(true);
                line.append(&event_title);
                let meta = moment
                    .map(|moment| {
                        if event["all_day"].as_bool().unwrap_or(false) {
                            moment.format("%a %d %b · all day").to_string()
                        } else if earlier {
                            moment.format("%a %d %b · %H:%M").to_string()
                        } else {
                            moment.format("%H:%M").to_string()
                        }
                    })
                    .unwrap_or_default();
                line.append(&label(&meta, "task-meta"));
                row.set_child(Some(&line));
                self.events_list.append(&row);
            }
        }
        if shown == 0 {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_selectable(false);
            let empty = label(
                if only_today {
                    "Nothing on the calendar today"
                } else {
                    "No upcoming events"
                },
                "library-meta",
            );
            empty.set_margin_top(12);
            empty.set_margin_bottom(12);
            empty.set_margin_start(8);
            row.set_child(Some(&empty));
            self.events_list.append(&row);
        }
        self.events_count.set_label(&format!(
            "{shown} event{}",
            if shown == 1 { "" } else { "s" }
        ));
    }

    fn add_event(self: &Rc<Self>, entry: &gtk::Entry) {
        let title = entry.text().trim().to_string();
        if title.is_empty() {
            return;
        }
        let start = (Local::now() + ChronoDuration::hours(1))
            .with_minute(0)
            .and_then(|value| value.with_second(0))
            .and_then(|value| value.with_nanosecond(0))
            .unwrap_or_else(Local::now);
        match self.client.call(
            "events.add",
            json!({"title": title, "start": start.timestamp_millis()}),
        ) {
            Ok(_) => {
                entry.set_text("");
                self.refresh_events();
            }
            Err(error) => self.notify(&error),
        }
    }

    // ---------- Focus ----------

    fn refresh_focus(self: &Rc<Self>) {
        let result = match self.client.call("focus.get", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        let focus = &result["focus"];
        let running = focus["running"].as_bool().unwrap_or(false);
        let elapsed = focus["elapsed"].as_f64().unwrap_or(0.0);
        let duration = focus["duration"].as_i64().unwrap_or(1500) as f64;
        self.focus_running.set(running);
        self.focus_elapsed.set(elapsed);
        self.focus_duration.set(duration);
        self.focus_title
            .set_label(focus["title"].as_str().unwrap_or("Open focus"));
        let today = Local::now().date_naive().to_string();
        let minutes = result["activity"][&today].as_f64().unwrap_or(0.0);
        self.focus_today
            .set_label(&format!("{minutes:.0} minutes focused today"));
        self.update_focus_chrome();
    }

    fn update_focus_chrome(self: &Rc<Self>) {
        let elapsed = self.focus_elapsed.get();
        let duration = self.focus_duration.get();
        self.focus_time.set_label(&format_time(elapsed));
        let running = self.focus_running.get();
        if duration > 0.0 && elapsed >= duration {
            self.focus_hint.set_label("session complete");
        } else if running {
            self.focus_hint.set_label("tap to pause");
        } else {
            self.focus_hint.set_label("tap to start");
        }
        let fraction = if duration > 0.0 {
            (elapsed / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.focus_state.set(fraction);
        self.focus_dial.queue_draw();
    }

    fn set_focus_duration(self: &Rc<Self>, seconds: f64) {
        self.focus_duration.set(seconds);
        self.update_focus_chrome();
    }

    fn add_focus_minutes(self: &Rc<Self>, minutes: f64) {
        self.focus_duration
            .set(self.focus_duration.get() + minutes * 60.0);
        self.update_focus_chrome();
    }

    fn toggle_focus(self: &Rc<Self>) {
        if self.focus_running.get() {
            if let Err(error) = self.client.call("focus.stop", json!({})) {
                self.notify(&error);
            }
            self.focus_running.set(false);
            self.update_focus_chrome();
            return;
        }
        let duration = self.focus_duration.get().max(0.0) as i64;
        let params = json!({
            "title": self.focus_title.label().to_string(),
            "duration": if duration > 0 { duration } else { 86_400 }
        });
        match self.client.call("focus.start", params) {
            Ok(_) => {
                self.focus_running.set(true);
                self.focus_elapsed.set(0.0);
                self.update_focus_chrome();
            }
            Err(error) => self.notify(&error),
        }
    }

    fn tick_focus(self: &Rc<Self>) {
        if !self.focus_running.get() {
            return;
        }
        let elapsed = self.focus_elapsed.get() + 1.0;
        self.focus_elapsed.set(elapsed);
        let duration = self.focus_duration.get();
        if duration > 0.0 && elapsed >= duration {
            self.focus_running.set(false);
            let _ = self.client.call("focus.stop", json!({}));
        } else if (elapsed as i64) % 5 == 0 {
            let _ = self
                .client
                .call("focus.update", json!({"elapsed": elapsed, "running": true}));
        }
        self.update_focus_chrome();
    }

    // ---------- Library ----------

    fn refresh_library(self: &Rc<Self>) {
        let result = match self.client.call("notes.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        while let Some(child) = self.library_list.first_child() {
            self.library_list.remove(&child);
        }
        let mut notes: Vec<Value> = result["library"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|note| !note["archived"].as_bool().unwrap_or(false))
            .collect();
        notes.sort_by(|left, right| {
            let pinned = right["pinned"]
                .as_bool()
                .unwrap_or(false)
                .cmp(&left["pinned"].as_bool().unwrap_or(false));
            if pinned != std::cmp::Ordering::Equal {
                return pinned;
            }
            right["updatedAt"]
                .as_i64()
                .unwrap_or(0)
                .cmp(&left["updatedAt"].as_i64().unwrap_or(0))
        });
        for note in &notes {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(true);
            row.set_widget_name(note["id"].as_str().unwrap_or(""));
            let line = gtk::Box::new(gtk::Orientation::Vertical, 1);
            line.set_margin_top(6);
            line.set_margin_bottom(6);
            line.set_margin_start(8);
            line.set_margin_end(8);
            let note_title = label(
                note["title"].as_str().unwrap_or("Untitled"),
                "library-title",
            );
            note_title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            note_title.set_width_chars(1);
            note_title.set_hexpand(true);
            line.append(&note_title);
            let moment = note["updatedAt"]
                .as_i64()
                .and_then(|ms| Local.timestamp_millis_opt(ms).single())
                .map(|moment| moment.format("%d %b").to_string())
                .unwrap_or_default();
            let bits = if note["pinned"].as_bool().unwrap_or(false) {
                format!("pinned · {moment}")
            } else {
                moment
            };
            let meta = label(&bits, "library-meta");
            meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
            meta.set_width_chars(1);
            line.append(&meta);
            row.set_child(Some(&line));
            self.library_list.append(&row);
        }
        self.library_count
            .set_label(&format!("{} notes", notes.len()));
    }

    fn new_note(self: &Rc<Self>) {
        match self
            .client
            .call("notes.save", json!({"title": "Untitled note", "body": ""}))
        {
            Ok(result) => {
                self.refresh_library();
                if let Some(id) = result["note"]["id"].as_str() {
                    self.open_library_note(id);
                }
            }
            Err(error) => self.notify(&error),
        }
    }

    fn open_library_note(self: &Rc<Self>, id: &str) {
        let result = match self.client.call("notes.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        let note = result["library"]
            .as_array()
            .and_then(|notes| {
                notes
                    .iter()
                    .find(|note| note["id"].as_str() == Some(id))
                    .cloned()
            })
            .unwrap_or(Value::Null);
        if note.is_null() {
            return;
        }
        let window = gtk::Window::builder()
            .title(note["title"].as_str().unwrap_or("Note"))
            .default_width(640)
            .default_height(540)
            .transient_for(&self.window)
            .modal(true)
            .decorated(false)
            .build();
        window.add_css_class("dialog");
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.add_css_class("dialog");
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        head.set_margin_top(12);
        head.set_margin_bottom(4);
        head.set_margin_start(18);
        head.set_margin_end(14);
        let head_title = label("Note", "card-title");
        head_title.set_hexpand(true);
        head.append(&head_title);
        let head_close = gtk::Button::with_label("×");
        head_close.add_css_class("window-close");
        head.append(&head_close);
        column.append(&head);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        body.set_margin_top(18);
        body.set_margin_bottom(18);
        body.set_margin_start(18);
        body.set_margin_end(18);
        let title = gtk::Entry::builder()
            .text(note["title"].as_str().unwrap_or(""))
            .placeholder_text("Note title")
            .build();
        title.add_css_class("add-entry");
        body.append(&title);
        let buffer = gtk::TextBuffer::new(None);
        buffer.set_text(note["body"].as_str().unwrap_or(""));
        let view = gtk::TextView::builder()
            .buffer(&buffer)
            .wrap_mode(gtk::WrapMode::Word)
            .build();
        view.add_css_class("editor");
        body.append(&scroll(&view));
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_halign(gtk::Align::End);
        let close = gtk::Button::with_label("Close");
        close.add_css_class("tab");
        let save = gtk::Button::with_label("Done");
        save.add_css_class("tab");
        actions.append(&close);
        actions.append(&save);
        body.append(&actions);
        column.append(&body);
        let handle = gtk::WindowHandle::new();
        handle.set_child(Some(&column));
        window.set_child(Some(&handle));

        let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let client = self.client.clone();
        let note_id = id.to_string();
        let title_for_save = title.clone();
        let buffer_for_save = buffer.clone();
        let flush: Rc<dyn Fn()> = {
            let timer = Rc::clone(&timer);
            let client = client.clone();
            let note_id = note_id.clone();
            let title = title_for_save.clone();
            let buffer = buffer_for_save.clone();
            Rc::new(move || {
                if let Some(source) = timer.borrow_mut().take() {
                    source.remove();
                }
                let title_text = title.text().trim().to_string();
                if title_text.is_empty() {
                    return;
                }
                let text = buffer
                    .text(&buffer.start_iter(), &buffer.end_iter(), true)
                    .to_string();
                let _ = client.call(
                    "notes.save",
                    json!({"id": note_id, "title": title_text, "body": text}),
                );
            })
        };
        let schedule: Rc<dyn Fn()> = {
            let timer = Rc::clone(&timer);
            let flush = Rc::clone(&flush);
            Rc::new(move || {
                if let Some(source) = timer.borrow_mut().take() {
                    source.remove();
                }
                let flush = Rc::clone(&flush);
                let timer_handle = Rc::clone(&timer);
                let source = glib::timeout_add_local_once(Duration::from_millis(700), move || {
                    flush();
                    *timer_handle.borrow_mut() = None;
                });
                *timer.borrow_mut() = Some(source);
            })
        };
        title.connect_changed({
            let schedule = Rc::clone(&schedule);
            move |_| schedule()
        });
        buffer.connect_changed({
            let schedule = Rc::clone(&schedule);
            move |_| schedule()
        });

        {
            let app = Rc::clone(self);
            let window = window.clone();
            let flush = Rc::clone(&flush);
            close.connect_clicked(move |_| {
                flush();
                app.refresh_library();
                window.close();
            });
        }
        {
            let app = Rc::clone(self);
            let window = window.clone();
            let flush = Rc::clone(&flush);
            head_close.connect_clicked(move |_| {
                flush();
                app.refresh_library();
                window.close();
            });
        }
        {
            let app = Rc::clone(self);
            let window = window.clone();
            let flush = Rc::clone(&flush);
            save.connect_clicked(move |_| {
                flush();
                app.refresh_library();
                window.close();
            });
        }
        {
            let window_for_close = window.clone();
            let flush = Rc::clone(&flush);
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    flush();
                    window_for_close.close();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(keys);
        }
        window.present();
    }
}

#[cfg(target_os = "linux")]
enum TrayAction {
    Toggle,
    Quit,
}

#[cfg(target_os = "linux")]
struct SaturnTray {
    sender: std::sync::mpsc::Sender<TrayAction>,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for SaturnTray {
    fn id(&self) -> String {
        APP_ID.to_string()
    }

    fn title(&self) -> String {
        "Saturn".to_string()
    }

    fn icon_name(&self) -> String {
        APP_ID.to_string()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.sender.send(TrayAction::Toggle);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Open Saturn".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.sender.send(TrayAction::Toggle);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.sender.send(TrayAction::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

#[cfg(target_os = "linux")]
fn start_tray(app: Rc<App>) {
    use ksni::blocking::TrayMethods;
    let (sender, receiver) = std::sync::mpsc::channel::<TrayAction>();
    match (SaturnTray { sender }).spawn() {
        Ok(handle) => std::mem::forget(handle),
        Err(_) => return,
    }
    glib::timeout_add_local(Duration::from_millis(200), move || {
        while let Ok(action) = receiver.try_recv() {
            match action {
                TrayAction::Toggle => app.toggle_visible(),
                TrayAction::Quit => app.quit(),
            }
        }
        glib::ControlFlow::Continue
    });
}

fn task_meta(task: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(due) = task["due"].as_str() {
        let today = Local::now().date_naive();
        let text = NaiveDate::parse_from_str(due, "%Y-%m-%d")
            .ok()
            .map(|date| {
                if date == today {
                    "today".to_string()
                } else if date == today + ChronoDuration::days(1) {
                    "tomorrow".to_string()
                } else {
                    date.format("%d %b").to_string()
                }
            })
            .unwrap_or_else(|| due.to_string());
        parts.push(format!("due {text}"));
    }
    if let Some(tags) = task["tags"].as_array() {
        for tag in tags {
            if let Some(tag) = tag.as_str() {
                parts.push(format!("#{tag}"));
            }
        }
    }
    parts.join("  ")
}

fn buffer_text(buffer: &gtk::TextBuffer) -> String {
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), true)
        .to_string()
}

fn format_time(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}
