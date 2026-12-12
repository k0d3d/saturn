//! Small, private UI state for the standalone app. The plugin's own
//! `ui-state.json` is deliberately left alone.

use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn path() -> PathBuf {
    saturn_core::data_dir().join("standalone-ui.json")
}

pub fn load() -> Value {
    fs::read_to_string(path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
}

pub fn get(key: &str) -> Value {
    load().get(key).cloned().unwrap_or(Value::Null)
}

pub fn get_string(key: &str) -> Option<String> {
    get(key).as_str().map(str::to_string)
}

pub fn set(key: &str, value: Value) {
    let mut value_root = load();
    if let Some(object) = value_root.as_object_mut() {
        object.insert(key.to_string(), value);
    }
    save(&value_root);
}

pub fn set_str(key: &str, value: &str) {
    set(key, json!(value));
}

fn save(value: &Value) {
    let path = path();
    if let Some(directory) = path.parent() {
        let _ = fs::create_dir_all(directory);
    }
    let temporary = path.with_extension("json.tmp");
    let Ok(text) = serde_json::to_string_pretty(value) else {
        return;
    };
    if fs::write(&temporary, text).is_ok() {
        let _ = fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600));
        let _ = fs::rename(&temporary, &path);
    }
}
