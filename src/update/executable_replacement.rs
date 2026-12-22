//! Replaces the running file. Windows lets a running program be renamed, but
//! neither overwritten nor deleted.

use std::ffi::OsString;
use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

use crate::constants::update_constants::{
    DOWNLOADED_FILE_SUFFIX, PREVIOUS_FILE_SUFFIX, PROCESS_EXIT_TIMEOUT_MILLISECONDS,
    REPLACED_PROCESS_ARGUMENT,
};

/// Saved next to the running file, so that putting it in place only takes a
/// renaming.
pub fn save_downloaded_executable(contents: &[u8]) -> Result<()> {
    let executable = std::env::current_exe()?;
    fs::write(with_suffix(&executable, DOWNLOADED_FILE_SUFFIX), contents)
}

/// Starts the downloaded version, which waits until this process has ended.
/// If that fails, the current file is back in its place.
pub fn start_downloaded_executable() -> Result<()> {
    let executable = std::env::current_exe()?;
    replace_with_downloaded(&executable)?;
    unsafe {
        // Otherwise Windows shows a message about a file that cannot run and
        // blocks this thread until the user closes it.
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None);
    }
    let start = Command::new(&executable)
        .arg(REPLACED_PROCESS_ARGUMENT)
        .arg(std::process::id().to_string())
        .spawn();
    if start.is_err() {
        restore_previous(&executable)?;
    }
    start.map(|_| ())
}

/// Lets a new version wait for the one it replaces, which still holds the file
/// and the single instance.
pub fn wait_for_replaced_process() {
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() != Some(REPLACED_PROCESS_ARGUMENT) {
        return;
    }
    let Some(process_id) = arguments.next().and_then(|argument| argument.parse().ok()) else {
        return;
    };
    unsafe {
        // Fails when the process has already ended.
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, process_id) {
            WaitForSingleObject(process, PROCESS_EXIT_TIMEOUT_MILLISECONDS);
            let _ = CloseHandle(process);
        }
    }
}

pub fn delete_previous_executable() {
    if let Ok(executable) = std::env::current_exe() {
        let _ = fs::remove_file(with_suffix(&executable, PREVIOUS_FILE_SUFFIX));
    }
}

fn replace_with_downloaded(executable: &Path) -> Result<()> {
    fs::rename(executable, with_suffix(executable, PREVIOUS_FILE_SUFFIX))?;
    let replacement = fs::rename(with_suffix(executable, DOWNLOADED_FILE_SUFFIX), executable);
    if replacement.is_err() {
        restore_previous(executable)?;
    }
    replacement
}

fn restore_previous(executable: &Path) -> Result<()> {
    fs::rename(with_suffix(executable, PREVIOUS_FILE_SUFFIX), executable)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with a file that stands for the running program.
    fn create_executable(name: &str) -> (PathBuf, PathBuf) {
        let folder = std::env::temp_dir().join(format!("wisp-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let executable = folder.join("wisp (1).exe");
        fs::write(&executable, "current").expect("a file");
        (folder, executable)
    }

    #[test]
    fn the_downloaded_file_takes_the_name_of_the_current_one() {
        let (folder, executable) = create_executable("replacement-test");
        let previous = with_suffix(&executable, PREVIOUS_FILE_SUFFIX);
        fs::write(&previous, "left over").expect("a file");
        fs::write(with_suffix(&executable, DOWNLOADED_FILE_SUFFIX), "new").expect("a file");

        let replacement = replace_with_downloaded(&executable);
        let (current, previous) = (fs::read(&executable), fs::read(&previous));
        let _ = fs::remove_dir_all(&folder);
        assert!(replacement.is_ok());
        assert_eq!(current.ok().as_deref(), Some(b"new".as_slice()));
        assert_eq!(previous.ok().as_deref(), Some(b"current".as_slice()));
    }

    #[test]
    fn the_current_file_stays_when_there_is_nothing_to_replace_it() {
        let (folder, executable) = create_executable("missing-replacement-test");

        let replacement = replace_with_downloaded(&executable);
        let current = fs::read(&executable);
        let _ = fs::remove_dir_all(&folder);
        assert!(replacement.is_err());
        assert_eq!(current.ok().as_deref(), Some(b"current".as_slice()));
    }
}
