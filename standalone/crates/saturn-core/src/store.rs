//! Workspace persistence: XDG paths, a file lock, and atomic replacement.

use crate::model::{SCHEMA_VERSION, Workspace};
use fs2::FileExt;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{message}")]
    App { code: i32, message: String },
}

impl CoreError {
    pub fn app(message: impl Into<String>) -> Self {
        Self::App {
            code: -32000,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::App {
            code: -32602,
            message: message.into(),
        }
    }

    pub fn code(&self) -> i32 {
        match self {
            Self::App { code, .. } => *code,
            Self::Json(_) => -32700,
            Self::Io(_) => -32000,
        }
    }
}

pub fn data_home() -> PathBuf {
    if let Some(value) = std::env::var_os("XDG_DATA_HOME")
        && !value.is_empty()
    {
        return PathBuf::from(value);
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
}

pub fn data_dir() -> PathBuf {
    data_home().join("saturn")
}

pub fn assets_dir() -> PathBuf {
    data_dir().join("assets")
}

/// Content-addressed image/attachment storage under `<data_dir>/assets/`.
/// Returns a portable relative path like `assets/<hash>.png`.
pub fn save_asset_to(base_dir: &Path, ext: &str, bytes: &[u8]) -> Result<String, CoreError> {
    if bytes.is_empty() || bytes.len() > 25_000_000 {
        return Err(CoreError::invalid("Asset must be between 1 byte and 25 MB"));
    }
    let clean_ext: String = ext
        .trim()
        .trim_start_matches('.')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .take(8)
        .collect();
    let clean_ext = if clean_ext.is_empty() {
        "png".to_string()
    } else {
        clean_ext
    };
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let hex: String = hasher
        .finalize()
        .iter()
        .take(12)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let dir = base_dir.join("assets");
    ensure_private_dir(&dir)?;
    let filename = format!("{hex}.{clean_ext}");
    let target = dir.join(&filename);
    if !target.exists() {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&target)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    Ok(format!("assets/{filename}"))
}

pub fn runtime_dir() -> PathBuf {
    if let Some(value) = std::env::var_os("XDG_RUNTIME_DIR")
        && !value.is_empty()
    {
        return PathBuf::from(value).join("saturn");
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    PathBuf::from("/tmp").join(format!("saturn-{user}"))
}

pub fn socket_path() -> PathBuf {
    runtime_dir().join("core.sock")
}

pub fn ensure_private_dir(path: &Path) -> std::io::Result<()> {
    fs::create_dir_all(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Default for Store {
    fn default() -> Self {
        Self::at(data_dir())
    }
}

impl Store {
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn workspace_path(&self) -> PathBuf {
        self.dir.join("workspace.json")
    }

    pub fn read(&self) -> Result<Workspace, CoreError> {
        ensure_private_dir(&self.dir)?;
        let lock = self.lock_file()?;
        // Exclusive even for reads: a missing workspace is created here, and
        // two readers must not race that first write.
        lock.lock_exclusive()?;
        let workspace = self.read_unlocked();
        let _ = lock.unlock();
        workspace
    }

    /// Read, mutate and atomically write while holding the exclusive lock.
    pub fn mutate<T>(
        &self,
        change: impl FnOnce(&mut Workspace) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        ensure_private_dir(&self.dir)?;
        let lock = self.lock_file()?;
        lock.lock_exclusive()?;
        let mut workspace = self.read_unlocked()?;
        workspace.normalize();
        let value = change(&mut workspace)?;
        self.write_unlocked(&workspace)?;
        let _ = lock.unlock();
        Ok(value)
    }

    fn lock_file(&self) -> Result<File, CoreError> {
        let path = self.dir.join(".workspace.lock");
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        Ok(file)
    }

    fn read_unlocked(&self) -> Result<Workspace, CoreError> {
        let path = self.workspace_path();
        if !path.exists() {
            let workspace = Workspace::fresh();
            self.write_unlocked(&workspace)?;
            return Ok(workspace);
        }
        let raw = fs::read_to_string(&path)?;
        let mut workspace: Workspace = serde_json::from_str(&raw)?;
        if workspace.version != SCHEMA_VERSION {
            return Err(CoreError::app(format!(
                "Unsupported workspace version {}; schema {SCHEMA_VERSION} expected",
                workspace.version
            )));
        }
        workspace.normalize();
        Ok(workspace)
    }

    fn write_unlocked(&self, workspace: &Workspace) -> Result<(), CoreError> {
        ensure_private_dir(&self.dir)?;
        let raw = serde_json::to_string_pretty(workspace)? + "\n";
        let temporary = self
            .dir
            .join(format!(".workspace-{}-{}.json", std::process::id(), 0));
        {
            let mut file = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&temporary)?;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
            file.write_all(raw.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&temporary, self.workspace_path())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> Store {
        let dir =
            std::env::temp_dir().join(format!("saturn-core-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::at(dir)
    }

    #[test]
    fn a_missing_workspace_is_created_with_defaults() {
        let store = temp_store("fresh");
        let workspace = store.read().unwrap();
        assert_eq!(workspace.version, 2);
        assert!(store.workspace_path().exists());
        let mode = fs::metadata(store.workspace_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        fs::remove_dir_all(store.dir()).ok();
    }

    #[test]
    fn a_mutation_is_persisted_and_visible_to_the_next_read() {
        let store = temp_store("mutate");
        let id = store
            .mutate(|workspace| Ok(workspace.add_task("Persist me", None).id.clone()))
            .unwrap();
        let workspace = store.read().unwrap();
        assert_eq!(workspace.task(&id).unwrap().title, "Persist me");
        fs::remove_dir_all(store.dir()).ok();
    }

    #[test]
    fn an_unknown_schema_version_is_refused_without_overwriting() {
        let store = temp_store("version");
        ensure_private_dir(store.dir()).unwrap();
        fs::write(store.workspace_path(), r#"{"version": 99}"#).unwrap();
        let error = store.read().unwrap_err();
        assert!(error.to_string().contains("Unsupported workspace version"));
        assert_eq!(
            fs::read_to_string(store.workspace_path()).unwrap(),
            r#"{"version": 99}"#
        );
        fs::remove_dir_all(store.dir()).ok();
    }

    #[test]
    fn the_written_document_keeps_the_plugin_shape() {
        let store = temp_store("shape");
        store
            .mutate(|workspace| {
                workspace.add_task("Shape", None);
                Ok(())
            })
            .unwrap();
        let raw = fs::read_to_string(store.workspace_path()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert!(value["tasks"].is_array());
        assert!(value["notesV2"].is_array());
        assert!(value["focus"]["duration"].is_number());
        assert!(value["settings"]["llm"]["model"].is_string());
        fs::remove_dir_all(store.dir()).ok();
    }
}
