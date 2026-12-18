//! The workspace document, schema-compatible with the Omarchy plugin.
//!
//! Unknown fields are preserved through `flatten` maps so a workspace written
//! by a newer plugin is never silently truncated by the standalone app.

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub const SCHEMA_VERSION: u32 = 2;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

fn new_id() -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    id[..14].to_string()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub due: Option<String>,
    #[serde(default, rename = "createdAt")]
    pub created_at: i64,
    #[serde(default, rename = "completedAt")]
    pub completed_at: i64,
    #[serde(default, rename = "updatedAt")]
    pub updated_at: i64,
    #[serde(default)]
    pub archived: bool,
    #[serde(default, rename = "archivedAt")]
    pub archived_at: i64,
    #[serde(default = "local_source")]
    pub source: String,
    #[serde(default, rename = "externalId")]
    pub external_id: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn local_source() -> String {
    "local".to_string()
}

impl Task {
    pub fn new(title: impl Into<String>) -> Self {
        let stamp = now_ms();
        Self {
            id: new_id(),
            title: title.into().trim().to_string(),
            done: false,
            body: String::new(),
            tags: Vec::new(),
            due: None,
            created_at: stamp,
            completed_at: 0,
            updated_at: stamp,
            archived: false,
            archived_at: 0,
            source: local_source(),
            external_id: None,
            extra: Map::new(),
        }
    }

    pub fn open(&self) -> bool {
        !self.done && !self.archived
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Note {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, rename = "createdAt")]
    pub created_at: i64,
    #[serde(default, rename = "updatedAt")]
    pub updated_at: i64,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Note {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        let stamp = now_ms();
        Self {
            id: new_id(),
            title: title.into().trim().to_string(),
            body: body.into(),
            date: None,
            tags: Vec::new(),
            created_at: stamp,
            updated_at: stamp,
            archived: false,
            pinned: false,
            extra: Map::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Event {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub start: i64,
    #[serde(default)]
    pub end: i64,
    #[serde(default, rename = "all_day")]
    pub all_day: bool,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default, rename = "externalId")]
    pub external_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, rename = "noteId", skip_serializing_if = "Option::is_none")]
    pub note_id: Option<String>,
    #[serde(default, rename = "taskId", skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default, rename = "createdAt")]
    pub created_at: i64,
    #[serde(default, rename = "updatedAt")]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Event {
    pub fn local(title: impl Into<String>, start: i64, end: i64) -> Self {
        let stamp = now_ms();
        Self {
            id: new_id(),
            title: title.into().trim().to_string(),
            start,
            end,
            all_day: false,
            source: Some("local".to_string()),
            external_id: None,
            kind: None,
            channel: None,
            status: None,
            notes: None,
            note_id: None,
            task_id: None,
            archived: false,
            created_at: stamp,
            updated_at: stamp,
            extra: Map::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Focus {
    #[serde(default = "open_focus")]
    pub title: String,
    #[serde(default = "default_duration")]
    pub duration: i64,
    #[serde(default)]
    pub elapsed: f64,
    #[serde(default)]
    pub running: bool,
}

fn open_focus() -> String {
    "Open focus".to_string()
}

fn default_duration() -> i64 {
    1500
}

impl Default for Focus {
    fn default() -> Self {
        Self {
            title: open_focus(),
            duration: default_duration(),
            elapsed: 0.0,
            running: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Workspace {
    #[serde(default = "schema_version")]
    pub version: u32,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub notes: BTreeMap<String, String>,
    #[serde(default, rename = "notesV2")]
    pub notes_v2: Vec<Note>,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub activity: BTreeMap<String, f64>,
    #[serde(default)]
    pub focus: Focus,
    #[serde(default)]
    pub sync: Value,
    #[serde(default)]
    pub insights: Value,
    #[serde(default = "fresh_settings")]
    pub settings: Value,
    #[serde(default, rename = "mailSource")]
    pub mail_source: Option<String>,
    #[serde(default, rename = "calendarSource")]
    pub calendar_source: Option<String>,
    #[serde(default, rename = "messageKeyOnly")]
    pub message_key_only: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn schema_version() -> u32 {
    SCHEMA_VERSION
}

pub fn fresh_settings() -> Value {
    serde_json::json!({
        "llm": {
            "enabled": true,
            "model": "opencode/deepseek-v4.1-flash-free",
            "batch": 20,
            "timeout": 120,
            "prompt": ""
        },
        "automations": {"enabled": true}
    })
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            tasks: Vec::new(),
            notes: BTreeMap::new(),
            notes_v2: Vec::new(),
            events: Vec::new(),
            activity: BTreeMap::new(),
            focus: Focus::default(),
            sync: serde_json::json!({
                "providers": {},
                "conflicts": [],
                "tombstones": []
            }),
            insights: serde_json::json!({}),
            settings: fresh_settings(),
            mail_source: None,
            calendar_source: None,
            message_key_only: None,
            extra: Map::new(),
        }
    }
}

impl Workspace {
    pub fn fresh() -> Self {
        Self::default()
    }

    /// Fill defaults for a document loaded from disk and drop nothing else.
    pub fn normalize(&mut self) {
        self.version = SCHEMA_VERSION;
        if !self.settings.is_object() {
            self.settings = fresh_settings();
        }
        if !self.sync.is_object() {
            self.sync = serde_json::json!({
                "providers": {},
                "conflicts": [],
                "tombstones": []
            });
        }
        if !self.insights.is_object() {
            self.insights = serde_json::json!({});
        }
        for task in &mut self.tasks {
            if task.source.is_empty() {
                task.source = local_source();
            }
        }
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|task| task.id == id)
    }

    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes_v2.iter().find(|note| note.id == id)
    }

    pub fn note_mut(&mut self, id: &str) -> Option<&mut Note> {
        self.notes_v2.iter_mut().find(|note| note.id == id)
    }

    pub fn event(&self, id: &str) -> Option<&Event> {
        self.events.iter().find(|event| event.id == id)
    }

    pub fn event_mut(&mut self, id: &str) -> Option<&mut Event> {
        self.events.iter_mut().find(|event| event.id == id)
    }

    pub fn archive_note(&mut self, id: &str) -> Option<&Note> {
        let stamp = now_ms();
        let note = self.note_mut(id)?;
        note.archived = true;
        note.updated_at = stamp;
        Some(note)
    }

    pub fn restore_note(&mut self, id: &str) -> Option<&Note> {
        let stamp = now_ms();
        let note = self.note_mut(id)?;
        note.archived = false;
        note.updated_at = stamp;
        Some(note)
    }

    pub fn archive_event(&mut self, id: &str) -> Option<&Event> {
        let stamp = now_ms();
        let event = self.event_mut(id)?;
        event.archived = true;
        event.updated_at = stamp;
        Some(event)
    }

    pub fn add_task(&mut self, title: &str, due: Option<String>) -> &Task {
        let mut task = Task::new(title);
        task.due = due;
        self.tasks.insert(0, task);
        &self.tasks[0]
    }

    pub fn toggle_task(&mut self, id: &str) -> Option<&Task> {
        let stamp = now_ms();
        let task = self.task_mut(id)?;
        task.done = !task.done;
        task.completed_at = if task.done { stamp } else { 0 };
        task.updated_at = stamp;
        Some(task)
    }

    pub fn archive_task(&mut self, id: &str) -> Option<&Task> {
        let stamp = now_ms();
        let task = self.task_mut(id)?;
        task.archived = true;
        task.archived_at = stamp;
        task.updated_at = stamp;
        Some(task)
    }

    pub fn restore_task(&mut self, id: &str) -> Option<&Task> {
        let stamp = now_ms();
        let task = self.task_mut(id)?;
        task.archived = false;
        task.archived_at = 0;
        task.updated_at = stamp;
        Some(task)
    }

    /// Open tasks, newest first, the order the dashboard uses.
    pub fn open_tasks(&self) -> Vec<&Task> {
        let mut tasks: Vec<&Task> = self.tasks.iter().filter(|task| task.open()).collect();
        tasks.sort_by_key(|task| std::cmp::Reverse(task.created_at));
        tasks
    }

    pub fn upcoming_events(&self) -> Vec<&Event> {
        let mut events: Vec<&Event> = self.events.iter().filter(|event| !event.archived).collect();
        events.sort_by_key(|event| event.start);
        events
    }
}

/// Accept the same due-date words as the plugin, plus ISO dates.
pub fn parse_due(input: &str, today: NaiveDate) -> Result<Option<String>, String> {
    let value = input.trim().to_lowercase();
    if value.is_empty() {
        return Ok(None);
    }
    if value == "today" {
        return Ok(Some(today.to_string()));
    }
    if value == "tomorrow" {
        return Ok(Some((today + Duration::days(1)).to_string()));
    }
    if let Some(name) = value.strip_prefix("next ") {
        let weekday = match name {
            "monday" => Some(Weekday::Mon),
            "tuesday" => Some(Weekday::Tue),
            "wednesday" => Some(Weekday::Wed),
            "thursday" => Some(Weekday::Thu),
            "friday" => Some(Weekday::Fri),
            "saturday" => Some(Weekday::Sat),
            "sunday" => Some(Weekday::Sun),
            _ => None,
        };
        if let Some(weekday) = weekday {
            let mut ahead = (weekday.num_days_from_monday() as i64
                - today.weekday().num_days_from_monday() as i64
                + 7)
                % 7;
            if ahead == 0 {
                ahead = 7;
            }
            return Ok(Some((today + Duration::days(ahead)).to_string()));
        }
    }
    NaiveDate::parse_from_str(&value, "%Y-%m-%d")
        .map(|date| Some(date.to_string()))
        .map_err(|_| format!("Unrecognised due date: {input}"))
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct TaskDraft {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub due: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_workspace_matches_the_plugin_defaults() {
        let workspace = Workspace::fresh();
        assert_eq!(workspace.version, 2);
        assert_eq!(workspace.focus.duration, 1500);
        assert_eq!(workspace.focus.title, "Open focus");
        assert!(workspace.tasks.is_empty());
        assert_eq!(workspace.settings["automations"]["enabled"], true);
    }

    #[test]
    fn unknown_fields_survive_a_round_trip() {
        let raw = r#"{
            "version": 2,
            "tasks": [{"id":"a","title":"Keep me","done":false,"mystery":{"x":1}}],
            "notes": {},
            "notesV2": [],
            "events": [],
            "activity": {},
            "focus": {"title":"Open focus","duration":1500,"elapsed":0,"running":false},
            "sync": {},
            "insights": {},
            "settings": {},
            "futureTopLevel": true
        }"#;
        let workspace: Workspace = serde_json::from_str(raw).unwrap();
        assert_eq!(workspace.extra["futureTopLevel"], true);
        assert_eq!(workspace.tasks[0].extra["mystery"]["x"], 1);
        let encoded = serde_json::to_string(&workspace).unwrap();
        assert!(encoded.contains("futureTopLevel"));
        assert!(encoded.contains("mystery"));
    }

    #[test]
    fn toggling_sets_and_clears_the_completion_stamp() {
        let mut workspace = Workspace::fresh();
        let id = workspace.add_task("Write the core", None).id.clone();
        workspace.toggle_task(&id).unwrap();
        assert!(workspace.task(&id).unwrap().done);
        assert!(workspace.task(&id).unwrap().completed_at > 0);
        workspace.toggle_task(&id).unwrap();
        assert!(!workspace.task(&id).unwrap().done);
        assert_eq!(workspace.task(&id).unwrap().completed_at, 0);
    }

    #[test]
    fn archiving_hides_a_task_from_the_open_list() {
        let mut workspace = Workspace::fresh();
        let id = workspace.add_task("Archive me", None).id.clone();
        workspace.archive_task(&id).unwrap();
        assert!(workspace.open_tasks().is_empty());
        workspace.restore_task(&id).unwrap();
        assert_eq!(workspace.open_tasks().len(), 1);
    }

    #[test]
    fn due_words_match_the_plugin() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(); // Friday
        assert_eq!(parse_due("today", today).unwrap().unwrap(), "2026-12-11");
        assert_eq!(parse_due("tomorrow", today).unwrap().unwrap(), "2026-12-12");
        assert_eq!(
            parse_due("2027-01-02", today).unwrap().unwrap(),
            "2027-01-02"
        );
        assert_eq!(
            parse_due("next monday", today).unwrap().unwrap(),
            "2026-12-14"
        );
        assert_eq!(
            parse_due("next friday", today).unwrap().unwrap(),
            "2026-12-18"
        );
        assert_eq!(parse_due("", today).unwrap(), None);
        assert!(parse_due("someday", today).is_err());
    }
}
