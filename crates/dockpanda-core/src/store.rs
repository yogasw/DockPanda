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
        // Every app lists the profiles it holds (state from before per-app profiles has none).
        let profiles = state.reconcile_app_profiles();
        if migrated || reconciled || profiles {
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
    use crate::DomainError;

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

    fn app_state() -> (PersistedState, uuid::Uuid) {
        let mut state = PersistedState::default();
        let id = state
            .create_shortcut("Acme Mail", "https://mail.example.com", None)
            .unwrap()
            .id;
        (state, id)
    }

    #[test]
    fn loading_gives_old_apps_a_profile_list() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let store = Store::new(&path);
        let (mut state, id) = app_state();
        let default = state.shortcuts[&id].profile_id;
        // State written before per-app profiles has no `profileIds` at all.
        let mut json = serde_json::to_value(&state).unwrap();
        json["shortcuts"][id.to_string()]
            .as_object_mut()
            .unwrap()
            .remove("profileIds");
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.shortcuts[&id].profile_ids, vec![default]);
        assert_eq!(
            loaded.shortcuts[&id].profile_id, default,
            "the default is untouched"
        );
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("profileIds"),
            "the migration is saved"
        );
        // A default that was set without touching the list is added on the next read.
        let work = state.create_profile("work").unwrap().id;
        state.shortcuts.get_mut(&id).unwrap().profile_id = work;
        state.shortcuts.get_mut(&id).unwrap().profile_ids = vec![default];
        store.save(&state).unwrap();
        assert_eq!(
            store.load().unwrap().shortcuts[&id].profile_ids,
            vec![work, default]
        );
    }

    #[test]
    fn an_app_holds_several_profiles_and_opens_with_a_chosen_one() {
        let (mut state, id) = app_state();
        let default = state.shortcuts[&id].profile_id;
        let work = state
            .add_shortcut_profile(id, Some("work"), None)
            .unwrap()
            .profile_ids[1];
        assert_eq!(state.profiles[&work].name, "work");
        let names: Vec<_> = state
            .shortcut_profiles(id)
            .unwrap()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        assert_eq!(names, ["default", "work"]);

        assert_eq!(state.profile_for_open(id, None).unwrap().id, default);
        assert_eq!(state.profile_for_open(id, Some("WORK")).unwrap().id, work);
        assert_eq!(
            state.shortcuts[&id].profile_id, default,
            "opening never changes the default"
        );

        let other = state.create_profile("personal").unwrap().id;
        assert_eq!(
            state.profile_for_open(id, Some("personal")).err(),
            Some(DomainError::ProfileNotInApp)
        );
        assert_eq!(
            state.profile_for_open(id, Some("nope")).err(),
            Some(DomainError::ProfileNotFound)
        );
        state
            .add_shortcut_profile(id, None, Some("personal"))
            .unwrap();
        assert_eq!(
            state.profile_for_open(id, Some("personal")).unwrap().id,
            other
        );
    }

    #[test]
    fn a_new_app_profile_never_clashes_with_another_apps_name() {
        let (mut state, a) = app_state();
        let b = state
            .create_shortcut("Acme Chat", "https://chat.example.com", None)
            .unwrap()
            .id;
        state.add_shortcut_profile(a, Some("work"), None).unwrap();
        state.add_shortcut_profile(b, Some("work"), None).unwrap();
        let name = |id| state.shortcut_profiles(id).unwrap()[1].name.clone();
        assert_eq!(name(a), "work");
        assert_eq!(name(b), "acme-chat-work");
        assert_eq!(
            state.add_shortcut_profile(a, None, None).err(),
            Some(DomainError::InvalidProfileName)
        );
    }

    #[test]
    fn removing_a_profile_keeps_one_and_moves_the_default() {
        let (mut state, id) = app_state();
        let default = state.shortcuts[&id].profile_id;
        let work = state
            .add_shortcut_profile(id, Some("work"), None)
            .unwrap()
            .profile_ids[1];
        assert_eq!(
            state.remove_shortcut_profile(id, work).unwrap().profile_ids,
            vec![default]
        );
        assert_eq!(
            state.remove_shortcut_profile(id, default).err(),
            Some(DomainError::LastAppProfile)
        );
        assert_eq!(
            state.remove_shortcut_profile(id, work).err(),
            Some(DomainError::ProfileNotInApp)
        );
        state.add_shortcut_profile(id, None, Some("work")).unwrap();
        let after = state.remove_shortcut_profile(id, default).unwrap();
        assert_eq!(
            (after.profile_id, after.profile_ids.clone()),
            (work, vec![work])
        );
        assert!(
            state.profiles.contains_key(&default),
            "the profile and its data stay"
        );
    }

    #[test]
    fn choosing_a_default_adds_it_to_the_list() {
        let (mut state, id) = app_state();
        let work = state.create_profile("work").unwrap().id;
        state.update_shortcut_view(id, Some("work"), None).unwrap();
        let shortcut = &state.shortcuts[&id];
        assert_eq!(shortcut.profile_id, work);
        assert_eq!(shortcut.profile_ids.len(), 2);
    }
}
