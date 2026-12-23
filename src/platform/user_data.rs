//! The folder in which Wisp keeps its files for the signed-in user.

use std::fs;
use std::path::{Path, PathBuf};

const USER_DATA_FOLDER_NAME: &str = "Wisp";

pub fn user_data_folder() -> Option<PathBuf> {
    let roaming_folder = std::env::var_os("APPDATA")?;
    Some(Path::new(&roaming_folder).join(USER_DATA_FOLDER_NAME))
}

pub fn user_data_file(file_name: &str) -> Option<PathBuf> {
    Some(user_data_folder()?.join(file_name))
}

/// Replaces the file in one step, so a crash cannot leave it half written.
pub fn write_atomically(file_path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(folder) = file_path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary_path = file_path.with_extension("tmp");
    fs::write(&temporary_path, contents)?;
    fs::rename(&temporary_path, file_path)
}
