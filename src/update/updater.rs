//! Knows whether a newer version exists and downloads it in the background.

use std::cell::{Cell, RefCell};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::constants::update_constants::{
    LATEST_RELEASE_URL, MAXIMUM_EXECUTABLE_LENGTH, MAXIMUM_RELEASE_DESCRIPTION_LENGTH,
    UPDATE_CHECK_INTERVAL,
};
use crate::constants::window_identifiers::WM_APP_UPDATE_PROGRESS;
use crate::platform::file_digest::sha256_hex;
use crate::platform::https_client::download;
use crate::update::executable_replacement::save_downloaded_executable;
use crate::update::release::{Release, ReleaseVersion};

enum BackgroundResult {
    /// Contains the release if it is newer than this version.
    Checked(Option<Release>),
    CheckFailed,
    Downloaded(UpdateTrigger),
    DownloadFailed(UpdateTrigger),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateState {
    NoneKnown,
    Available(ReleaseVersion),
    Downloading,
}

/// Who has asked for a download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateTrigger {
    /// The user, who waits for the new version.
    User,
    /// Wisp itself, so nothing may disturb the user.
    Automatic,
}

/// What the application has to do after a background thread has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStep {
    StateChanged,
    ReadyToRestart(UpdateTrigger),
    DownloadFailed(UpdateTrigger),
}

pub struct Updater {
    notified_window: HWND,
    result_sender: Sender<BackgroundResult>,
    result_receiver: Receiver<BackgroundResult>,
    newer_release: RefCell<Option<Release>>,
    last_check: Cell<Option<Instant>>,
    is_checking: Cell<bool>,
    /// Set from the start of a download until the new version takes over.
    download_trigger: Cell<Option<UpdateTrigger>>,
}

impl Updater {
    pub fn new(notified_window: HWND) -> Self {
        let (result_sender, result_receiver) = mpsc::channel();
        Self {
            notified_window,
            result_sender,
            result_receiver,
            newer_release: RefCell::new(None),
            last_check: Cell::new(None),
            is_checking: Cell::new(false),
            download_trigger: Cell::new(None),
        }
    }

    pub fn state(&self) -> UpdateState {
        if self.download_trigger.get().is_some() {
            return UpdateState::Downloading;
        }
        self.newer_version().map_or(UpdateState::NoneKnown, UpdateState::Available)
    }

    /// Stays known while the version is downloaded.
    pub fn newer_version(&self) -> Option<ReleaseVersion> {
        self.newer_release.borrow().as_ref().map(|release| release.version)
    }

    /// Does nothing when the last successful check was not long ago. A failed
    /// one is repeated, because Windows starts Wisp before it is online.
    pub fn check_if_due(&self) {
        let is_recent =
            self.last_check.get().is_some_and(|check| check.elapsed() < UPDATE_CHECK_INTERVAL);
        if is_recent || self.is_checking.get() || self.download_trigger.get().is_some() {
            return;
        }
        self.is_checking.set(true);
        self.run_in_background(|| match find_newer_release() {
            Ok(release) => BackgroundResult::Checked(release),
            Err(_) => BackgroundResult::CheckFailed,
        });
    }

    pub fn start_download(&self, trigger: UpdateTrigger) {
        let Some(release) = self.newer_release.borrow().clone() else {
            return;
        };
        if self.download_trigger.get().is_some() {
            return;
        }
        self.download_trigger.set(Some(trigger));
        self.run_in_background(move || {
            if download_release(&release).is_some() {
                BackgroundResult::Downloaded(trigger)
            } else {
                BackgroundResult::DownloadFailed(trigger)
            }
        });
    }

    /// Takes over the next result of a background thread, if there is one.
    pub fn take_next_step(&self) -> Option<UpdateStep> {
        self.result_receiver.try_recv().ok().map(|result| self.process(result))
    }

    fn process(&self, result: BackgroundResult) -> UpdateStep {
        match result {
            BackgroundResult::Checked(release) => {
                self.is_checking.set(false);
                self.last_check.set(Some(Instant::now()));
                self.newer_release.replace(release);
                UpdateStep::StateChanged
            }
            BackgroundResult::CheckFailed => {
                self.is_checking.set(false);
                UpdateStep::StateChanged
            }
            BackgroundResult::Downloaded(trigger) => UpdateStep::ReadyToRestart(trigger),
            BackgroundResult::DownloadFailed(trigger) => {
                self.abandon_download();
                UpdateStep::DownloadFailed(trigger)
            }
        }
    }

    /// Offers the update again after it could not be installed.
    pub fn abandon_download(&self) {
        self.download_trigger.set(None);
    }

    /// Posts `WM_APP_UPDATE_PROGRESS` when `work` is done.
    fn run_in_background(&self, work: impl FnOnce() -> BackgroundResult + Send + 'static) {
        let notified_window_handle = self.notified_window.0 as isize;
        let result_sender = self.result_sender.clone();
        thread::spawn(move || {
            if result_sender.send(work()).is_ok() {
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(notified_window_handle as *mut _)),
                        WM_APP_UPDATE_PROGRESS,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        });
    }
}

fn find_newer_release() -> windows::core::Result<Option<Release>> {
    let description = download(LATEST_RELEASE_URL, MAXIMUM_RELEASE_DESCRIPTION_LENGTH)?;
    let release = Release::parse(&String::from_utf8_lossy(&description));
    Ok(release.filter(|release| Some(release.version) > ReleaseVersion::of_this_build()))
}

fn download_release(release: &Release) -> Option<()> {
    let contents = download(&release.download_url, MAXIMUM_EXECUTABLE_LENGTH).ok()?;
    if sha256_hex(&contents)? != release.sha256 {
        return None;
    }
    save_downloaded_executable(&contents).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEWER_VERSION: &str = "999.0.0";

    fn newer_release() -> Release {
        Release {
            version: ReleaseVersion::parse(NEWER_VERSION).expect("a version"),
            download_url: String::new(),
            sha256: String::new(),
        }
    }

    #[test]
    fn an_update_is_offered_again_after_a_failed_download() {
        let updater = Updater::new(HWND::default());
        assert_eq!(updater.state(), UpdateState::NoneKnown);

        let release = newer_release();
        let version = release.version;
        assert_eq!(
            updater.process(BackgroundResult::Checked(Some(release))),
            UpdateStep::StateChanged
        );
        assert_eq!(updater.state(), UpdateState::Available(version));

        updater.download_trigger.set(Some(UpdateTrigger::User));
        assert_eq!(updater.state(), UpdateState::Downloading);
        let failure = updater.process(BackgroundResult::DownloadFailed(UpdateTrigger::User));
        assert_eq!(failure, UpdateStep::DownloadFailed(UpdateTrigger::User));
        assert_eq!(updater.state(), UpdateState::Available(version));
    }

    #[test]
    fn only_a_successful_check_counts_as_recent() {
        let updater = Updater::new(HWND::default());
        updater.process(BackgroundResult::CheckFailed);
        assert!(updater.last_check.get().is_none());
        updater.process(BackgroundResult::Checked(None));
        assert!(updater.last_check.get().is_some());
        updater.check_if_due();
        assert!(!updater.is_checking.get());
    }

    #[test]
    #[ignore = "asks GitHub for the latest release"]
    fn the_latest_release_can_be_read_and_verified() {
        let description =
            download(LATEST_RELEASE_URL, MAXIMUM_RELEASE_DESCRIPTION_LENGTH).expect("an answer");
        let release = Release::parse(&String::from_utf8_lossy(&description)).expect("a release");
        let contents =
            download(&release.download_url, MAXIMUM_EXECUTABLE_LENGTH).expect("a file");
        assert_eq!(sha256_hex(&contents), Some(release.sha256));
    }
}
