//! Loads the preferences once and saves them after every change.

use std::cell::{Ref, RefCell};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::settings::user_settings::UserSettings;

const SETTINGS_FOLDER_NAME: &str = "Wisp";
const SETTINGS_FILE_NAME: &str = "settings.ini";

pub struct SettingsStore {
    /// `None` keeps changes in memory only.
    file_path: Option<PathBuf>,
    current: RefCell<UserSettings>,
}

impl SettingsStore {
    pub fn load_for_current_user() -> Self {
        let file_path = std::env::var_os("APPDATA").map(|roaming_folder| {
            Path::new(&roaming_folder)
                .join(SETTINGS_FOLDER_NAME)
                .join(SETTINGS_FILE_NAME)
        });
        Self::load(file_path)
    }

    fn load(file_path: Option<PathBuf>) -> Self {
        let (file_path, settings) = match file_path.as_deref().map(fs::read_to_string) {
            Some(Ok(text)) => (file_path, UserSettings::parse(&text)),
            Some(Err(error)) if error.kind() == ErrorKind::NotFound => {
                (file_path, UserSettings::default())
            }
            // The file exists but cannot be read; saving would destroy it.
            Some(Err(_)) | None => (None, UserSettings::default()),
        };
        Self {
            file_path,
            current: RefCell::new(settings),
        }
    }

    /// Returns `true` only once per user, and never when that cannot be saved.
    pub fn claim_startup_default(&self) -> bool {
        if self.current().is_startup_default_applied {
            return false;
        }
        self.current.borrow_mut().is_startup_default_applied = true;
        self.save().is_ok_and(|is_saved| is_saved)
    }

    pub fn current(&self) -> Ref<'_, UserSettings> {
        self.current.borrow()
    }

    pub fn update(&self, change: impl FnOnce(&mut UserSettings)) {
        change(&mut self.current.borrow_mut());
        let _ = self.save();
    }

    /// `Ok(false)` when changes are kept in memory only.
    fn save(&self) -> std::io::Result<bool> {
        match &self.file_path {
            Some(file_path) => {
                write_atomically(file_path, &self.current().serialize()).map(|()| true)
            }
            None => Ok(false),
        }
    }
}

/// Replaces the file in one step, so a crash cannot leave it half written.
fn write_atomically(file_path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(folder) = file_path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary_path = file_path.with_extension("tmp");
    fs::write(&temporary_path, contents)?;
    fs::rename(&temporary_path, file_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action_identifier::ActionIdentifier;

    #[test]
    fn changes_are_saved_and_loaded_again() {
        let folder = std::env::temp_dir().join(format!("wisp-test-{}", std::process::id()));
        let file_path = folder.join(SETTINGS_FILE_NAME);

        let store = SettingsStore::load(Some(file_path.clone()));
        assert_eq!(*store.current(), UserSettings::default());
        store.update(|settings| settings.exclude_application("KeePass.exe"));
        store.update(|settings| settings.toggle_action(ActionIdentifier::BuiltIn("cut_text")));

        let reloaded = SettingsStore::load(Some(file_path));
        let is_equal = *reloaded.current() == *store.current();
        let _ = fs::remove_dir_all(&folder);
        assert!(is_equal);
        assert!(reloaded.current().is_application_excluded("KeePass.exe"));
    }

    #[test]
    fn startup_default_is_claimed_once_even_with_an_older_settings_file() {
        let folder = std::env::temp_dir().join(format!("wisp-startup-test-{}", std::process::id()));
        let file_path = folder.join(SETTINGS_FILE_NAME);
        write_atomically(&file_path, "theme=dark\n").expect("settings file");

        let first_claim = SettingsStore::load(Some(file_path.clone())).claim_startup_default();
        let second_claim = SettingsStore::load(Some(file_path)).claim_startup_default();
        let _ = fs::remove_dir_all(&folder);
        assert!(first_claim);
        assert!(!second_claim);
        assert!(!SettingsStore::load(None).claim_startup_default());
    }
}
