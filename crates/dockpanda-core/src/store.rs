use crate::{PersistedState, STORE_VERSION};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("could not access state file: {0}")]
    Io(#[from] io::Error),
    #[error("state file is invalid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported state schema version {0}")]
    UnsupportedVersion(u32),
}

/// Stores user state with an atomic replace so interrupted writes preserve the last valid file.
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<PersistedState, StoreError> {
        if !self.path.exists() {
            let state = PersistedState::default();
            self.save(&state)?;
            return Ok(state);
        }
        let mut state: PersistedState = serde_json::from_slice(&fs::read(&self.path)?)?;
        if state.schema_version != STORE_VERSION {
            return Err(StoreError::UnsupportedVersion(state.schema_version));
        }
        // Older files list paired websites; they become grants that must reconnect once.
        let migrated = state.migrate_allowed_origins();
        // Every shortcut has a manifest, and it follows older clients' edits.
        let reconciled = state.reconcile_manifests();
        if migrated || reconciled {
            self.save(&state)?;
        }
        Ok(state)
    }

    pub fn save(&self, state: &PersistedState) -> Result<(), StoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(state)?;
        use std::io::Write;
        let mut file = atomic_write_file::AtomicWriteFile::open(&self.path)?;
        file.write_all(&bytes)?;
        file.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_survives_reload_with_profile_ids() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        let mut first = store.load().unwrap();
        let id = first.create_profile("work").unwrap().id;
        store.save(&first).unwrap();
        let second = store.load().unwrap();
        assert_eq!(second.profile_by_name("work").unwrap().id, id);
    }

    #[test]
    fn loading_migrates_paired_websites_and_saves_the_result() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        std::fs::write(
            &path,
            r#"{"schema_version":1,"profiles":{},"shortcuts":{},"allowed_origins":["https://wick.example.com"]}"#,
        )
        .unwrap();
        let store = Store::new(&path);
        let state = store.load().unwrap();
        assert_eq!(state.grants.len(), 1);
        assert!(state.origin_allowed("https://wick.example.com"));
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("allowed_origins"));
        assert_eq!(store.load().unwrap().grants.len(), 1);
    }
}
