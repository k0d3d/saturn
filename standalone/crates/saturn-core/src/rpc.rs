//! JSON-RPC 2.0 over a local socket, with change notifications.

#[cfg(test)]
use crate::coach::COACH_MODEL;
use crate::coach::CoachService;
use crate::model::{Note, Task, now_ms, parse_due};
use crate::store::{CoreError, Store};
use chrono::Local;
use serde_json::{Map, Value, json};
use std::sync::{Arc, OnceLock};

#[derive(Debug, Default)]
pub struct Outcome {
    pub response: Option<Value>,
    pub events: Vec<&'static str>,
}

#[derive(Clone)]
pub struct Rpc {
    store: Store,
    coach: OnceLock<Arc<CoachService>>,
}

impl Rpc {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            coach: OnceLock::new(),
        }
    }

    fn coach(&self) -> Result<Arc<CoachService>, CoreError> {
        if let Some(coach) = self.coach.get() {
            return Ok(Arc::clone(coach));
        }
        let coach = Arc::new(CoachService::new(self.store.clone())?);
        let _ = self.coach.set(Arc::clone(&coach));
        Ok(coach)
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn handle_line(&self, line: &str) -> Outcome {
        let request: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(error) => {
                return Outcome {
                    response: Some(failure(Value::Null, -32700, &error.to_string())),
                    events: Vec::new(),
                };
            }
        };
        self.handle(request)
    }

    pub fn handle(&self, request: Value) -> Outcome {
        let id = request.get("id").cloned();
        if id.is_none() {
            // Notifications are accepted but produce no reply.
            return Outcome::default();
        }
        let id = id.unwrap_or(Value::Null);
        let method = match request.get("method").and_then(Value::as_str) {
            Some(method) => method,
            None => {
                return Outcome {
                    response: Some(failure(id.clone(), -32600, "Missing method")),
                    events: Vec::new(),
                };
            }
        };
        let params = request.get("params").cloned().unwrap_or(Value::Null);
        match self.call(method, &params) {
            Ok((result, events)) => Outcome {
                response: Some(success(id, result)),
                events,
            },
            Err(error) => Outcome {
                response: Some(failure(id, error.code(), &error.to_string())),
                events: Vec::new(),
            },
        }
    }

    fn call(&self, method: &str, params: &Value) -> Result<(Value, Vec<&'static str>), CoreError> {
        let object = params_object(params)?;
        match method {
            "ping" => Ok((
                json!({"pong": true, "version": env!("CARGO_PKG_VERSION"), "schema": 2}),
                Vec::new(),
            )),
            "workspace.get" => {
                let workspace = self.store.read()?;
                Ok((serde_json::to_value(workspace)?, Vec::new()))
            }
            "tasks.list" => {
                let workspace = self.store.read()?;
                Ok((json!({"tasks": workspace.tasks}), Vec::new()))
            }
            "tasks.open" => {
                let workspace = self.store.read()?;
                Ok((json!({"tasks": workspace.open_tasks()}), Vec::new()))
            }
            "tasks.add" => {
                let title = required_string(object, "title")?;
                if title.trim().is_empty() {
                    return Err(CoreError::invalid("A task needs a title"));
                }
                let due = optional_due(object)?;
                let task = self
                    .store
                    .mutate(|workspace| Ok(workspace.add_task(&title, due.clone()).clone()))?;
                Ok((json!({"task": task}), vec!["tasks.changed"]))
            }
            "tasks.set" => {
                let id = required_string(object, "id")?;
                let due = optional_due(object)?;
                let task = self.store.mutate(|workspace| {
                    let task = workspace
                        .task_mut(&id)
                        .ok_or_else(|| CoreError::app("No such task"))?;
                    if let Some(title) = object.get("title").and_then(Value::as_str) {
                        if title.trim().is_empty() {
                            return Err(CoreError::invalid("A task needs a title"));
                        }
                        task.title = title.trim().to_string();
                    }
                    if let Some(body) = object.get("body").and_then(Value::as_str) {
                        task.body = body.to_string();
                    }
                    if let Some(tags) = object.get("tags") {
                        task.tags = clean_tags(tags);
                    }
                    if object.contains_key("due") {
                        task.due = due.clone();
                    }
                    task.updated_at = now_ms();
                    Ok(task.clone())
                })?;
                Ok((json!({"task": task}), vec!["tasks.changed"]))
            }
            "tasks.get" => {
                let id = required_string(object, "id")?;
                let workspace = self.store.read()?;
                let task = workspace
                    .task(&id)
                    .cloned()
                    .ok_or_else(|| CoreError::app("No such task"))?;
                Ok((json!({"task": task}), Vec::new()))
            }
            "tasks.toggle" => {
                let id = required_string(object, "id")?;
                let task = self.store.mutate(|workspace| {
                    workspace
                        .toggle_task(&id)
                        .cloned()
                        .ok_or_else(|| CoreError::app("No such task"))
                })?;
                Ok((json!({"task": task}), vec!["tasks.changed"]))
            }
            "tasks.archive" => {
                let id = required_string(object, "id")?;
                let task = self.store.mutate(|workspace| {
                    workspace
                        .archive_task(&id)
                        .cloned()
                        .ok_or_else(|| CoreError::app("No such task"))
                })?;
                Ok((json!({"task": task}), vec!["tasks.changed"]))
            }
            "tasks.restore" => {
                let id = required_string(object, "id")?;
                let task = self.store.mutate(|workspace| {
                    workspace
                        .restore_task(&id)
                        .cloned()
                        .ok_or_else(|| CoreError::app("No such task"))
                })?;
                Ok((json!({"task": task}), vec!["tasks.changed"]))
            }
            "notes.list" => {
                let workspace = self.store.read()?;
                Ok((
                    json!({"daily": workspace.notes, "library": workspace.notes_v2}),
                    Vec::new(),
                ))
            }
            "notes.save" => {
                let title = required_string(object, "title")?;
                let body = object
                    .get("body")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let date = object
                    .get("date")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let pinned = object.get("pinned").and_then(Value::as_bool);
                let note = self.store.mutate(|workspace| {
                    if let Some(id) = object.get("id").and_then(Value::as_str) {
                        let note = workspace
                            .note_mut(id)
                            .ok_or_else(|| CoreError::app("No such note"))?;
                        note.title = title.trim().to_string();
                        note.body = body.clone();
                        if object.contains_key("date") {
                            note.date = date.clone();
                        }
                        if let Some(pinned) = pinned {
                            note.pinned = pinned;
                        }
                        if let Some(tags) = object.get("tags") {
                            note.tags = clean_tags(tags);
                        }
                        note.updated_at = now_ms();
                        return Ok(note.clone());
                    }
                    let mut note = Note::new(title.trim(), body.clone());
                    note.date = date;
                    if let Some(pinned) = pinned {
                        note.pinned = pinned;
                    }
                    if let Some(tags) = object.get("tags") {
                        note.tags = clean_tags(tags);
                    }
                    workspace.notes_v2.insert(0, note);
                    Ok(workspace.notes_v2[0].clone())
                })?;
                Ok((json!({"note": note}), vec!["notes.changed"]))
            }
            "notes.daily" => {
                let date = required_string(object, "date")?;
                let body = object
                    .get("body")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                self.store.mutate(|workspace| {
                    if body.trim().is_empty() {
                        workspace.notes.remove(&date);
                    } else {
                        workspace.notes.insert(date.clone(), body.clone());
                    }
                    Ok(())
                })?;
                Ok((json!({"ok": true}), vec!["notes.changed"]))
            }
            "notes.archive" => {
                let id = required_string(object, "id")?;
                let note = self.store.mutate(|workspace| {
                    workspace
                        .archive_note(&id)
                        .cloned()
                        .ok_or_else(|| CoreError::app("No such note"))
                })?;
                Ok((json!({"note": note}), vec!["notes.changed"]))
            }
            "notes.restore" => {
                let id = required_string(object, "id")?;
                let note = self.store.mutate(|workspace| {
                    workspace
                        .restore_note(&id)
                        .cloned()
                        .ok_or_else(|| CoreError::app("No such note"))
                })?;
                Ok((json!({"note": note}), vec!["notes.changed"]))
            }
            "events.list" => {
                let workspace = self.store.read()?;
                Ok((json!({"events": workspace.upcoming_events()}), Vec::new()))
            }
            "events.add" => {
                let title = required_string(object, "title")?;
                if title.trim().is_empty() {
                    return Err(CoreError::invalid("An event needs a title"));
                }
                let start = object.get("start").and_then(Value::as_i64).unwrap_or(0);
                let end = object
                    .get("end")
                    .and_then(Value::as_i64)
                    .unwrap_or(start + 3_600_000);
                let all_day = object
                    .get("allDay")
                    .or_else(|| object.get("all_day"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let kind = optional_non_empty(object, "kind");
                let channel = optional_non_empty(object, "channel");
                let status = optional_non_empty(object, "status");
                let notes = optional_non_empty(object, "notes");
                let note_id = optional_non_empty(object, "noteId");
                let task_id = optional_non_empty(object, "taskId");
                let event = self.store.mutate(|workspace| {
                    let mut event = crate::model::Event::local(&title, start, end);
                    event.all_day = all_day;
                    event.kind = kind;
                    event.channel = channel;
                    event.status = status;
                    event.notes = notes;
                    event.note_id = note_id;
                    event.task_id = task_id;
                    workspace.events.insert(0, event);
                    Ok(workspace.events[0].clone())
                })?;
                Ok((json!({"event": event}), vec!["events.changed"]))
            }
            "events.set" => {
                let id = required_string(object, "id")?;
                let event = self.store.mutate(|workspace| {
                    let event = workspace
                        .event_mut(&id)
                        .ok_or_else(|| CoreError::app("No such event"))?;
                    if let Some(title) = object.get("title").and_then(Value::as_str) {
                        if title.trim().is_empty() {
                            return Err(CoreError::invalid("An event needs a title"));
                        }
                        event.title = title.trim().to_string();
                    }
                    if let Some(start) = object.get("start").and_then(Value::as_i64) {
                        event.start = start;
                    }
                    if let Some(end) = object.get("end").and_then(Value::as_i64) {
                        event.end = end;
                    }
                    if let Some(all_day) = object
                        .get("allDay")
                        .or_else(|| object.get("all_day"))
                        .and_then(Value::as_bool)
                    {
                        event.all_day = all_day;
                    }
                    if object.contains_key("kind") {
                        event.kind = optional_non_empty(object, "kind");
                    }
                    if object.contains_key("channel") {
                        event.channel = optional_non_empty(object, "channel");
                    }
                    if object.contains_key("status") {
                        event.status = optional_non_empty(object, "status");
                    }
                    if object.contains_key("notes") {
                        event.notes = optional_non_empty(object, "notes");
                    }
                    if object.contains_key("noteId") {
                        event.note_id = optional_non_empty(object, "noteId");
                    }
                    if object.contains_key("taskId") {
                        event.task_id = optional_non_empty(object, "taskId");
                    }
                    event.updated_at = now_ms();
                    Ok(event.clone())
                })?;
                Ok((json!({"event": event}), vec!["events.changed"]))
            }
            "events.archive" => {
                let id = required_string(object, "id")?;
                let event = self.store.mutate(|workspace| {
                    workspace
                        .archive_event(&id)
                        .cloned()
                        .ok_or_else(|| CoreError::app("No such event"))
                })?;
                Ok((json!({"event": event}), vec!["events.changed"]))
            }
            "focus.get" => {
                let workspace = self.store.read()?;
                Ok((
                    json!({"focus": workspace.focus, "activity": workspace.activity}),
                    Vec::new(),
                ))
            }
            "focus.start" => {
                let title = object
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("Open focus")
                    .to_string();
                let duration = object
                    .get("duration")
                    .and_then(Value::as_i64)
                    .filter(|value| *value > 0)
                    .unwrap_or(1500);
                let focus = self.store.mutate(|workspace| {
                    workspace.focus.title = title.clone();
                    workspace.focus.duration = duration;
                    workspace.focus.elapsed = 0.0;
                    workspace.focus.running = true;
                    Ok(workspace.focus.clone())
                })?;
                Ok((json!({"focus": focus}), vec!["focus.changed"]))
            }
            "focus.stop" => {
                let focus = self.store.mutate(|workspace| {
                    workspace.focus.running = false;
                    Ok(workspace.focus.clone())
                })?;
                Ok((json!({"focus": focus}), vec!["focus.changed"]))
            }
            "focus.update" => {
                let elapsed = object.get("elapsed").and_then(Value::as_f64);
                let running = object.get("running").and_then(Value::as_bool);
                let focus = self.store.mutate(|workspace| {
                    if let Some(elapsed) = elapsed {
                        workspace.focus.elapsed = elapsed.max(0.0);
                    }
                    if let Some(running) = running {
                        workspace.focus.running = running;
                    }
                    Ok(workspace.focus.clone())
                })?;
                Ok((json!({"focus": focus}), vec!["focus.changed"]))
            }
            "settings.get" => {
                let workspace = self.store.read()?;
                Ok((json!({"settings": workspace.settings}), Vec::new()))
            }
            "settings.set" => {
                let patch = object
                    .get("patch")
                    .ok_or_else(|| CoreError::invalid("Missing patch"))?
                    .clone();
                if !patch.is_object() {
                    return Err(CoreError::invalid("The patch must be an object"));
                }
                let settings = self.store.mutate(|workspace| {
                    merge_object(&mut workspace.settings, &patch);
                    Ok(workspace.settings.clone())
                })?;
                Ok((json!({"settings": settings}), vec!["settings.changed"]))
            }
            "coach.status" => Ok((self.coach()?.status(), Vec::new())),
            "coach.list" => {
                let coach = self.coach()?;
                Ok((
                    json!({
                        "sources": coach.store().listing()?,
                        "status": coach.status(),
                        "model": coach.model(),
                    }),
                    Vec::new(),
                ))
            }
            "coach.detail" => {
                let id = required_string(object, "id")?;
                Ok((self.coach()?.store().detail(&id)?, Vec::new()))
            }
            "coach.progress" => {
                let id = required_string(object, "id")?;
                Ok((self.coach()?.store().progress(&id)?, Vec::new()))
            }
            "coach.add" => {
                let kind = required_string(object, "kind")?;
                let value = required_string(object, "value")?;
                let focus = object.get("focus").and_then(Value::as_str).unwrap_or("");
                self.coach()?.start_ingest(&kind, &value, focus)?;
                Ok((json!({"started": true}), vec!["coach.changed"]))
            }
            "coach.resume" => {
                let id = required_string(object, "id")?;
                self.coach()?.start_analyse(&id)?;
                Ok((json!({"started": true}), vec!["coach.changed"]))
            }
            "coach.pause" => {
                let id = object.get("id").and_then(Value::as_str);
                self.coach()?.pause(id)?;
                Ok((json!({"ok": true}), vec!["coach.changed"]))
            }
            "coach.feedback" => {
                let id = required_string(object, "id")?;
                let action = required_string(object, "action")?;
                self.coach()?.store().feedback(&id, &action)?;
                Ok((json!({"ok": true}), vec!["coach.changed"]))
            }
            "coach.ask" => {
                let id = required_string(object, "id")?;
                let question = required_string(object, "question")?;
                let guidance = object.get("guidance").and_then(Value::as_str).unwrap_or("");
                self.coach()?.start_ask(&id, &question, guidance)?;
                Ok((json!({"started": true}), vec!["coach.changed"]))
            }
            "coach.kept" => Ok((json!({"groups": self.coach()?.store().kept()?}), Vec::new())),
            "coach.play" => {
                let id = required_string(object, "id")?;
                self.coach()?.start_play(&id)?;
                Ok((json!({"started": true}), Vec::new()))
            }
            "coach.setModel" => {
                let model = required_string(object, "model")?;
                self.coach()?.set_model(&model)?;
                Ok((json!({"model": model}), Vec::new()))
            }
            "coach.memory" => {
                self.coach()?.start_memory_refresh()?;
                Ok((json!({"started": true}), vec!["coach.changed"]))
            }
            "coach.memories" => {
                let memories = self.coach()?.memories()?;
                Ok((json!({"memories": memories}), Vec::new()))
            }
            _ => Err(CoreError::App {
                code: -32601,
                message: format!("Unknown method: {method}"),
            }),
        }
    }
}

fn params_object(params: &Value) -> Result<&Map<String, Value>, CoreError> {
    static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    match params {
        Value::Object(map) => Ok(map),
        Value::Null => Ok(EMPTY.get_or_init(Map::new)),
        _ => Err(CoreError::invalid("Params must be an object")),
    }
}

fn required_string(object: &Map<String, Value>, key: &str) -> Result<String, CoreError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| CoreError::invalid(format!("Missing {key}")))
}

fn optional_non_empty(object: &Map<String, Value>, key: &str) -> Option<String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn optional_due(object: &Map<String, Value>) -> Result<Option<String>, CoreError> {
    match object.get("due") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => {
            parse_due(value, Local::now().date_naive()).map_err(CoreError::invalid)
        }
        Some(_) => Err(CoreError::invalid("due must be a string")),
    }
}

fn clean_tags(value: &Value) -> Vec<String> {
    let raw: Vec<String> = match value {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        Value::String(text) => text
            .split(|character: char| {
                character == ',' || character == ';' || character.is_whitespace()
            })
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    let mut tags = Vec::new();
    for item in raw {
        let tag = item.trim().trim_start_matches('#').to_lowercase();
        if tag.is_empty() || tag.len() > 32 || tags.contains(&tag) {
            continue;
        }
        tags.push(tag);
        if tags.len() == 12 {
            break;
        }
    }
    tags
}

fn merge_object(target: &mut Value, patch: &Value) {
    if !target.is_object() || !patch.is_object() {
        *target = patch.clone();
        return;
    }
    let target = target.as_object_mut().unwrap();
    if let Some(patch) = patch.as_object() {
        for (key, value) in patch {
            if value.is_object() && target.get(key).is_some_and(Value::is_object) {
                merge_object(target.get_mut(key).unwrap(), value);
            } else {
                target.insert(key.clone(), value.clone());
            }
        }
    }
}

fn success(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn failure(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// A resolved task for callers that only want the fields the UI shows.
pub fn task_summary(task: &Task) -> Value {
    json!({
        "id": task.id,
        "title": task.title,
        "done": task.done,
        "due": task.due,
        "tags": task.tags,
        "body": task.body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use std::fs;

    fn rpc(name: &str) -> Rpc {
        let dir =
            std::env::temp_dir().join(format!("saturn-rpc-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Rpc::new(Store::at(dir))
    }

    fn call(rpc: &Rpc, method: &str, params: Value) -> Value {
        let outcome = rpc.handle(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params
        }));
        outcome.response.expect("a response")
    }

    #[test]
    fn adding_a_task_returns_it_and_announces_the_change() {
        let rpc = rpc("add");
        let outcome = rpc.handle(json!({
            "jsonrpc": "2.0", "id": 7, "method": "tasks.add",
            "params": {"title": "Wire the core", "due": "tomorrow"}
        }));
        let response = outcome.response.unwrap();
        assert_eq!(response["id"], 7);
        assert_eq!(response["result"]["task"]["title"], "Wire the core");
        assert!(response["result"]["task"]["due"].is_string());
        assert_eq!(outcome.events, vec!["tasks.changed"]);
    }

    #[test]
    fn listing_returns_the_persisted_task() {
        let rpc = rpc("list");
        call(&rpc, "tasks.add", json!({"title": "One"}));
        call(&rpc, "tasks.add", json!({"title": "Two"}));
        let response = call(&rpc, "tasks.list", json!({}));
        assert_eq!(response["result"]["tasks"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn toggling_and_archiving_round_trip() {
        let rpc = rpc("toggle");
        let response = call(&rpc, "tasks.add", json!({"title": "Toggle me"}));
        let id = response["result"]["task"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        let response = call(&rpc, "tasks.toggle", json!({"id": id}));
        assert_eq!(response["result"]["task"]["done"], true);
        let response = call(&rpc, "tasks.archive", json!({"id": id}));
        assert_eq!(response["result"]["task"]["archived"], true);
        let response = call(&rpc, "tasks.open", json!({}));
        assert!(response["result"]["tasks"].as_array().unwrap().is_empty());
    }

    #[test]
    fn notes_are_created_and_updated() {
        let rpc = rpc("notes");
        let response = call(
            &rpc,
            "notes.save",
            json!({"title": "First", "body": "Hello", "pinned": true}),
        );
        let id = response["result"]["note"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(response["result"]["note"]["pinned"], true);
        let response = call(
            &rpc,
            "notes.save",
            json!({"id": id, "title": "First", "body": "Changed"}),
        );
        assert_eq!(response["result"]["note"]["body"], "Changed");
        let response = call(&rpc, "notes.list", json!({}));
        assert_eq!(response["result"]["library"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn settings_patches_merge_instead_of_replacing() {
        let rpc = rpc("settings");
        call(
            &rpc,
            "settings.set",
            json!({"patch": {"llm": {"model": "local/test"}}}),
        );
        let response = call(&rpc, "settings.get", json!({}));
        assert_eq!(response["result"]["settings"]["llm"]["model"], "local/test");
        assert_eq!(response["result"]["settings"]["llm"]["batch"], 20);
        assert_eq!(
            response["result"]["settings"]["automations"]["enabled"],
            true
        );
    }

    #[test]
    fn an_unknown_method_is_an_rpc_error() {
        let rpc = rpc("unknown");
        let response = call(&rpc, "nope", json!({}));
        assert_eq!(response["error"]["code"], -32601);
    }

    #[test]
    fn coach_starts_with_an_empty_shelf() {
        let rpc = rpc("coach");
        let response = call(&rpc, "coach.list", json!({}));
        assert!(response["result"]["sources"].as_array().unwrap().is_empty());
        assert_eq!(response["result"]["model"], COACH_MODEL);
        let memories = call(&rpc, "coach.memories", json!({}));
        assert!(
            memories["result"]["memories"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn local_events_are_added_and_listed() {
        let rpc = rpc("events");
        let response = call(&rpc, "events.add", json!({"title": "Review notes"}));
        assert_eq!(response["result"]["event"]["title"], "Review notes");
        assert_eq!(response["result"]["event"]["source"], "local");
        let response = call(&rpc, "events.list", json!({}));
        assert_eq!(response["result"]["events"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn content_ideas_can_be_added_updated_and_archived() {
        let rpc = rpc("content-events");
        let added = call(
            &rpc,
            "events.add",
            json!({
                "title": "Behind the scenes of Saturn GTK",
                "start": 1_800_000_000_000i64,
                "allDay": true,
                "kind": "content",
                "channel": "YouTube",
                "status": "idea",
                "notes": "Hook: why we ditched Electron"
            }),
        );
        let id = added["result"]["event"]["id"].as_str().unwrap().to_string();
        assert_eq!(added["result"]["event"]["kind"], "content");
        assert_eq!(added["result"]["event"]["channel"], "YouTube");
        assert_eq!(added["result"]["event"]["status"], "idea");
        assert_eq!(added["result"]["event"]["all_day"], true);

        let updated = call(
            &rpc,
            "events.set",
            json!({"id": id, "status": "scripted", "noteId": "note123"}),
        );
        assert_eq!(updated["result"]["event"]["status"], "scripted");
        assert_eq!(updated["result"]["event"]["noteId"], "note123");

        call(&rpc, "events.archive", json!({"id": id}));
        let listed = call(&rpc, "events.list", json!({}));
        assert!(listed["result"]["events"].as_array().unwrap().is_empty());
    }

    #[test]
    fn notes_can_be_archived_and_restored() {
        let rpc = rpc("notes-archive");
        let saved = call(&rpc, "notes.save", json!({"title": "Temp", "body": "Hi"}));
        let id = saved["result"]["note"]["id"].as_str().unwrap().to_string();
        let archived = call(&rpc, "notes.archive", json!({"id": id}));
        assert_eq!(archived["result"]["note"]["archived"], true);
        let restored = call(&rpc, "notes.restore", json!({"id": id}));
        assert_eq!(restored["result"]["note"]["archived"], false);
    }

    #[test]
    fn a_missing_due_date_is_cleared() {
        let rpc = rpc("due");
        let response = call(
            &rpc,
            "tasks.add",
            json!({"title": "Due", "due": "tomorrow"}),
        );
        let id = response["result"]["task"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        let response = call(&rpc, "tasks.set", json!({"id": id, "due": ""}));
        assert!(response["result"]["task"]["due"].is_null());
    }
}
