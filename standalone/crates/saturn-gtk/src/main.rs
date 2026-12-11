//! Saturn's standalone GTK view.
//!
//! The view is a client of `saturn-core`: it opens the local socket, sends
//! JSON-RPC calls and never touches `workspace.json`. That keeps the Omarchy
//! plugin and this app on the same data with one writer.

use adw::prelude::*;
use chrono::{Local, TimeZone};
use gtk::prelude::*;
use libadwaita as adw;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

const APP_ID: &str = "io.github.k0d3d.Saturn";

#[derive(Clone)]
struct RpcClient {
    socket: PathBuf,
    next_id: Arc<AtomicI64>,
}

impl RpcClient {
    fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            next_id: Arc::new(AtomicI64::new(1)),
        }
    }

    fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let stream = UnixStream::connect(&self.socket)
            .map_err(|error| format!("Core is not reachable: {error}"))?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        (&stream)
            .write_all(request.to_string().as_bytes())
            .and_then(|_| (&stream).write_all(b"\n"))
            .map_err(|error| error.to_string())?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?;
        let response: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        if let Some(error) = response.get("error") {
            return Err(error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("The core returned an error")
                .to_string());
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }
}

struct App {
    window: adw::ApplicationWindow,
    toast: adw::ToastOverlay,
    client: RpcClient,
    task_list: gtk::ListBox,
    task_count: gtk::Label,
    task_title: gtk::Entry,
    task_due: gtk::Entry,
    task_body: gtk::TextView,
    task_save: gtk::Button,
    task_archive: gtk::Button,
    selected_task: RefCell<Option<String>>,
    note_list: gtk::ListBox,
    note_title: gtk::Entry,
    note_body: gtk::TextView,
    note_save: gtk::Button,
    selected_note: RefCell<Option<String>>,
    events_list: gtk::ListBox,
    focus_label: gtk::Label,
    focus_title: gtk::Label,
    focus_button: gtk::Button,
    focus_running: RefCell<bool>,
}

impl App {
    fn notify(&self, message: &str) {
        self.toast.add_toast(adw::Toast::new(message));
    }

    fn refresh_all(self: &Rc<Self>) {
        self.refresh_tasks();
        self.refresh_notes();
        self.refresh_events();
        self.refresh_focus();
    }

    fn refresh_tasks(self: &Rc<Self>) {
        let result = match self.client.call("tasks.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        while let Some(child) = self.task_list.first_child() {
            self.task_list.remove(&child);
        }
        let mut open = 0;
        for task in result["tasks"].as_array().cloned().unwrap_or_default() {
            if task["archived"].as_bool().unwrap_or(false) {
                continue;
            }
            let id = task["id"].as_str().unwrap_or_default().to_string();
            let title = task["title"].as_str().unwrap_or("Untitled");
            let done = task["done"].as_bool().unwrap_or(false);
            let due = task["due"].as_str().map(str::to_string);
            if !done {
                open += 1;
            }
            let row = gtk::ListBoxRow::new();
            row.set_widget_name(&id);
            row.set_activatable(true);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            line.set_margin_top(8);
            line.set_margin_bottom(8);
            line.set_margin_start(12);
            line.set_margin_end(12);
            let check = gtk::CheckButton::new();
            check.set_active(done);
            check.set_valign(gtk::Align::Center);
            let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let label = gtk::Label::new(Some(title));
            label.set_xalign(0.0);
            label.set_hexpand(true);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.add_css_class("heading");
            if done {
                label.add_css_class("dim-label");
            }
            text.append(&label);
            if let Some(due) = &due {
                let meta = gtk::Label::new(Some(due));
                meta.set_xalign(0.0);
                meta.add_css_class("caption");
                meta.add_css_class("dim-label");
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
                if let Err(error) = app.client.call("tasks.toggle", json!({"id": task_id})) {
                    app.notify(&error);
                }
                app.refresh_tasks();
                app.refresh_focus();
            });
        }
        self.task_count.set_label(&format!(
            "{open} open · {} shown",
            self.task_list.observe_children().n_items()
        ));
    }

    fn load_task(self: &Rc<Self>, id: &str) {
        let result = match self.client.call("tasks.get", json!({"id": id})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        let task = &result["task"];
        self.task_title
            .set_text(task["title"].as_str().unwrap_or(""));
        self.task_due.set_text(task["due"].as_str().unwrap_or(""));
        self.task_body
            .buffer()
            .set_text(task["body"].as_str().unwrap_or(""));
        self.task_save.set_sensitive(true);
        self.task_archive.set_sensitive(true);
        *self.selected_task.borrow_mut() = Some(id.to_string());
    }

    fn clear_task(self: &Rc<Self>) {
        self.task_title.set_text("");
        self.task_due.set_text("");
        self.task_body.buffer().set_text("");
        self.task_save.set_sensitive(false);
        self.task_archive.set_sensitive(false);
        *self.selected_task.borrow_mut() = None;
    }

    fn save_task(self: &Rc<Self>) {
        let Some(id) = self.selected_task.borrow().clone() else {
            return;
        };
        let body = buffer_text(&self.task_body.buffer());
        let result = self.client.call(
            "tasks.set",
            json!({
                "id": id,
                "title": self.task_title.text().as_str(),
                "body": body,
                "due": self.task_due.text().as_str()
            }),
        );
        match result {
            Ok(_) => {
                self.notify("Task saved");
                self.refresh_tasks();
            }
            Err(error) => self.notify(&error),
        }
    }

    fn add_task(self: &Rc<Self>, entry: &gtk::Entry) {
        let title = entry.text().trim().to_string();
        if title.is_empty() {
            return;
        }
        match self.client.call("tasks.add", json!({"title": title})) {
            Ok(result) => {
                entry.set_text("");
                self.refresh_tasks();
                if let Some(id) = result["task"]["id"].as_str() {
                    self.load_task(id);
                }
            }
            Err(error) => self.notify(&error),
        }
    }

    fn archive_task(self: &Rc<Self>) {
        let Some(id) = self.selected_task.borrow().clone() else {
            return;
        };
        match self.client.call("tasks.archive", json!({"id": id})) {
            Ok(_) => {
                self.clear_task();
                self.refresh_tasks();
                self.notify("Task archived");
            }
            Err(error) => self.notify(&error),
        }
    }

    fn refresh_notes(self: &Rc<Self>) {
        let result = match self.client.call("notes.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        while let Some(child) = self.note_list.first_child() {
            self.note_list.remove(&child);
        }
        for note in result["library"].as_array().cloned().unwrap_or_default() {
            if note["archived"].as_bool().unwrap_or(false) {
                continue;
            }
            let id = note["id"].as_str().unwrap_or_default().to_string();
            let row = gtk::ListBoxRow::new();
            row.set_widget_name(&id);
            row.set_activatable(true);
            let label = gtk::Label::new(Some(note["title"].as_str().unwrap_or("Untitled")));
            label.set_xalign(0.0);
            label.set_margin_top(8);
            label.set_margin_bottom(8);
            label.set_margin_start(12);
            label.set_margin_end(12);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.set_child(Some(&label));
            self.note_list.append(&row);
        }
    }

    fn load_note(self: &Rc<Self>, id: &str) {
        let result = match self.client.call("notes.list", json!({})) {
            Ok(result) => result,
            Err(error) => {
                self.notify(&error);
                return;
            }
        };
        let note = result["library"]
            .as_array()
            .and_then(|notes| notes.iter().find(|note| note["id"].as_str() == Some(id)))
            .cloned()
            .unwrap_or(Value::Null);
        if note.is_null() {
            return;
        }
        self.note_title
            .set_text(note["title"].as_str().unwrap_or(""));
        self.note_body
            .buffer()
            .set_text(note["body"].as_str().unwrap_or(""));
        self.note_save.set_sensitive(true);
        *self.selected_note.borrow_mut() = Some(id.to_string());
    }

    fn new_note(self: &Rc<Self>) {
        self.note_title.set_text("");
        self.note_body.buffer().set_text("");
        self.note_save.set_sensitive(true);
        *self.selected_note.borrow_mut() = None;
        self.note_title.grab_focus();
    }

    fn save_note(self: &Rc<Self>) {
        let title = self.note_title.text().trim().to_string();
        if title.is_empty() {
            self.notify("A note needs a title");
            return;
        }
        let body = buffer_text(&self.note_body.buffer());
        let mut params = json!({
            "title": title,
            "body": body
        });
        if let Some(id) = self.selected_note.borrow().clone() {
            params["id"] = json!(id);
        }
        match self.client.call("notes.save", params) {
            Ok(result) => {
                self.notify("Note saved");
                self.refresh_notes();
                if let Some(id) = result["note"]["id"].as_str() {
                    *self.selected_note.borrow_mut() = Some(id.to_string());
                }
            }
            Err(error) => self.notify(&error),
        }
    }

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
        for event in result["events"].as_array().cloned().unwrap_or_default() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            let line = gtk::Box::new(gtk::Orientation::Vertical, 2);
            line.set_margin_top(8);
            line.set_margin_bottom(8);
            line.set_margin_start(12);
            line.set_margin_end(12);
            let title = gtk::Label::new(Some(event["title"].as_str().unwrap_or("Event")));
            title.set_xalign(0.0);
            title.add_css_class("heading");
            let meta = gtk::Label::new(Some(&format_event(&event)));
            meta.set_xalign(0.0);
            meta.add_css_class("caption");
            meta.add_css_class("dim-label");
            line.append(&title);
            line.append(&meta);
            row.set_child(Some(&line));
            self.events_list.append(&row);
        }
        if self.events_list.first_child().is_none() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            let label = gtk::Label::new(Some("No local events yet"));
            label.add_css_class("dim-label");
            label.set_margin_top(18);
            label.set_margin_bottom(18);
            row.set_child(Some(&label));
            self.events_list.append(&row);
        }
    }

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
        self.focus_title
            .set_label(focus["title"].as_str().unwrap_or("Open focus"));
        self.focus_label.set_label(&format!(
            "{} / {}",
            format_time(elapsed),
            format_time(duration)
        ));
        *self.focus_running.borrow_mut() = running;
        self.focus_button
            .set_label(if running { "Stop" } else { "Start" });
    }

    fn toggle_focus(self: &Rc<Self>) {
        let running = *self.focus_running.borrow();
        let method = if running { "focus.stop" } else { "focus.start" };
        let params = if running {
            json!({})
        } else {
            json!({"title": self.focus_title.label().to_string(), "duration": 1500})
        };
        match self.client.call(method, params) {
            Ok(_) => self.refresh_focus(),
            Err(error) => self.notify(&error),
        }
    }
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

fn format_event(event: &Value) -> String {
    let start = event["start"].as_i64().unwrap_or(0);
    let all_day = event["all_day"].as_bool().unwrap_or(false);
    let Some(moment) = Local.timestamp_millis_opt(start).single() else {
        return String::new();
    };
    if all_day {
        moment.format("%a %d %b").to_string()
    } else {
        moment.format("%a %d %b · %H:%M").to_string()
    }
}

fn core_socket() -> Result<PathBuf, String> {
    let socket = saturn_core::socket_path();
    if UnixStream::connect(&socket).is_ok() {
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
        if UnixStream::connect(&socket).is_ok() {
            return Ok(socket);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("saturn-core did not open {}", socket.display()))
}

fn build_ui(application: &adw::Application, client: RpcClient) -> Rc<App> {
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("Saturn")
        .default_width(1100)
        .default_height(720)
        .build();

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);

    let switcher = gtk::StackSwitcher::builder().stack(&stack).build();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&switcher));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);

    // Tasks
    let add_entry = gtk::Entry::builder()
        .placeholder_text("Add a task")
        .hexpand(true)
        .build();
    let add_button = gtk::Button::with_label("Add");
    add_button.add_css_class("suggested-action");
    let add_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    add_row.append(&add_entry);
    add_row.append(&add_button);
    let task_count = gtk::Label::new(Some(""));
    task_count.set_xalign(0.0);
    task_count.add_css_class("caption");
    task_count.add_css_class("dim-label");
    let task_list = gtk::ListBox::new();
    task_list.set_selection_mode(gtk::SelectionMode::Single);
    task_list.add_css_class("boxed-list");
    let task_scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&task_list)
        .build();
    let task_left = gtk::Box::new(gtk::Orientation::Vertical, 10);
    task_left.set_margin_top(16);
    task_left.set_margin_bottom(16);
    task_left.set_margin_start(16);
    task_left.set_margin_end(16);
    task_left.append(&add_row);
    task_left.append(&task_count);
    task_left.append(&task_scroll);

    let task_title = gtk::Entry::builder().placeholder_text("Task title").build();
    let task_due = gtk::Entry::builder()
        .placeholder_text("Due: today, tomorrow, next friday or 2027-01-02")
        .build();
    let task_buffer = gtk::TextBuffer::new(None);
    let task_body = gtk::TextView::builder()
        .buffer(&task_buffer)
        .wrap_mode(gtk::WrapMode::Word)
        .build();
    let task_body_scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .child(&task_body)
        .build();
    let task_save = gtk::Button::with_label("Save");
    task_save.add_css_class("suggested-action");
    task_save.set_sensitive(false);
    let task_archive = gtk::Button::with_label("Archive");
    task_archive.set_sensitive(false);
    let task_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    task_actions.set_halign(gtk::Align::End);
    task_actions.append(&task_archive);
    task_actions.append(&task_save);
    let task_detail = gtk::Box::new(gtk::Orientation::Vertical, 10);
    task_detail.set_margin_top(16);
    task_detail.set_margin_bottom(16);
    task_detail.set_margin_start(16);
    task_detail.set_margin_end(16);
    task_detail.append(&task_title);
    task_detail.append(&task_due);
    task_detail.append(&task_body_scroll);
    task_detail.append(&task_actions);

    let task_pane = gtk::Paned::builder()
        .orientation(gtk::Orientation::Horizontal)
        .start_child(&task_left)
        .end_child(&task_detail)
        .position(380)
        .resize_start_child(false)
        .shrink_start_child(false)
        .build();
    stack.add_titled(&task_pane, Some("tasks"), "Tasks");

    // Notes
    let note_list = gtk::ListBox::new();
    note_list.add_css_class("boxed-list");
    let note_scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&note_list)
        .build();
    let note_new = gtk::Button::with_label("New note");
    let note_left = gtk::Box::new(gtk::Orientation::Vertical, 10);
    note_left.set_margin_top(16);
    note_left.set_margin_bottom(16);
    note_left.set_margin_start(16);
    note_left.set_margin_end(16);
    note_left.append(&note_new);
    note_left.append(&note_scroll);
    let note_title = gtk::Entry::builder().placeholder_text("Note title").build();
    let note_buffer = gtk::TextBuffer::new(None);
    let note_body = gtk::TextView::builder()
        .buffer(&note_buffer)
        .wrap_mode(gtk::WrapMode::Word)
        .build();
    let note_body_scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .child(&note_body)
        .build();
    let note_save = gtk::Button::with_label("Save");
    note_save.add_css_class("suggested-action");
    let note_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    note_actions.set_halign(gtk::Align::End);
    note_actions.append(&note_save);
    let note_detail = gtk::Box::new(gtk::Orientation::Vertical, 10);
    note_detail.set_margin_top(16);
    note_detail.set_margin_bottom(16);
    note_detail.set_margin_start(16);
    note_detail.set_margin_end(16);
    note_detail.append(&note_title);
    note_detail.append(&note_body_scroll);
    note_detail.append(&note_actions);
    let note_pane = gtk::Paned::builder()
        .orientation(gtk::Orientation::Horizontal)
        .start_child(&note_left)
        .end_child(&note_detail)
        .position(300)
        .resize_start_child(false)
        .shrink_start_child(false)
        .build();
    stack.add_titled(&note_pane, Some("notes"), "Notes");

    // Events
    let events_list = gtk::ListBox::new();
    events_list.set_selection_mode(gtk::SelectionMode::None);
    events_list.add_css_class("boxed-list");
    let events_scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&events_list)
        .build();
    let events_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    events_page.set_margin_top(16);
    events_page.set_margin_bottom(16);
    events_page.set_margin_start(16);
    events_page.set_margin_end(16);
    let events_hint = gtk::Label::new(Some(
        "Local events only. Mail and calendar sync stay in the Omarchy plugin.",
    ));
    events_hint.set_xalign(0.0);
    events_hint.add_css_class("caption");
    events_hint.add_css_class("dim-label");
    events_page.append(&events_hint);
    events_page.append(&events_scroll);
    stack.add_titled(&events_page, Some("events"), "Events");

    // Focus
    let focus_title = gtk::Label::new(Some("Open focus"));
    focus_title.add_css_class("title-2");
    let focus_label = gtk::Label::new(Some("00:00 / 25:00"));
    focus_label.add_css_class("title-1");
    focus_label.add_css_class("monospace");
    let focus_button = gtk::Button::with_label("Start");
    focus_button.add_css_class("suggested-action");
    focus_button.set_halign(gtk::Align::Center);
    let focus_page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    focus_page.set_valign(gtk::Align::Center);
    focus_page.set_halign(gtk::Align::Center);
    focus_page.append(&focus_title);
    focus_page.append(&focus_label);
    focus_page.append(&focus_button);
    stack.add_titled(&focus_page, Some("focus"), "Focus");

    toolbar.set_content(Some(&stack));
    let toast = adw::ToastOverlay::new();
    toast.set_child(Some(&toolbar));
    window.set_content(Some(&toast));

    let app = Rc::new(App {
        window,
        toast,
        client,
        task_list,
        task_count,
        task_title,
        task_due,
        task_body,
        task_save,
        task_archive,
        selected_task: RefCell::new(None),
        note_list,
        note_title,
        note_body,
        note_save,
        selected_note: RefCell::new(None),
        events_list,
        focus_label,
        focus_title,
        focus_button,
        focus_running: RefCell::new(false),
    });

    {
        let app = Rc::clone(&app);
        add_entry.connect_activate(move |entry| app.add_task(entry));
    }
    {
        let app = Rc::clone(&app);
        add_button.connect_clicked(move |_| app.add_task(&add_entry));
    }
    {
        let app = Rc::clone(&app);
        let list = app.task_list.clone();
        list.connect_row_selected(move |_, row| {
            if let Some(row) = row {
                app.load_task(&row.widget_name());
            }
        });
    }
    {
        let app = Rc::clone(&app);
        let button = app.task_save.clone();
        button.connect_clicked(move |_| app.save_task());
    }
    {
        let app = Rc::clone(&app);
        let button = app.task_archive.clone();
        button.connect_clicked(move |_| app.archive_task());
    }
    {
        let app = Rc::clone(&app);
        let list = app.note_list.clone();
        list.connect_row_selected(move |_, row| {
            if let Some(row) = row {
                app.load_note(&row.widget_name());
            }
        });
    }
    {
        let app = Rc::clone(&app);
        note_new.connect_clicked(move |_| app.new_note());
    }
    {
        let app = Rc::clone(&app);
        let button = app.note_save.clone();
        button.connect_clicked(move |_| app.save_note());
    }
    {
        let app = Rc::clone(&app);
        let button = app.focus_button.clone();
        button.connect_clicked(move |_| app.toggle_focus());
    }
    {
        let app = Rc::clone(&app);
        gtk::glib::timeout_add_seconds_local(5, move || {
            app.refresh_focus();
            gtk::glib::ControlFlow::Continue
        });
    }

    app
}

fn main() -> gtk::glib::ExitCode {
    let application = adw::Application::builder().application_id(APP_ID).build();
    application.connect_activate(|application| match core_socket() {
        Ok(socket) => {
            let client = RpcClient::new(socket);
            let app = build_ui(application, client);
            app.refresh_all();
            app.window.present();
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
    });
    application.run()
}
