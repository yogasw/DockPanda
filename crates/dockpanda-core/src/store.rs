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
        let state: PersistedState = serde_json::from_slice(&fs::read(&self.path)?)?;
        if state.schema_version != STORE_VERSION {
            return Err(StoreError::UnsupportedVersion(state.schema_version));
        }
        Ok(state)
    }

    pub fn save(&self, state: &PersistedState) -> Result<(), StoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut tmp = self.path.clone();
        tmp.set_extension(format!("tmp-{}", std::process::id()));
        let bytes = serde_json::to_vec_pretty(state)?;
        let result = (|| {
            use std::io::Write;
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::rename(&tmp, &self.path)?;
            Ok::<_, io::Error>(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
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
}
