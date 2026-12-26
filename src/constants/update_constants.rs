//! Where updates come from and how the running file is replaced.

use std::time::Duration;

use windows::core::{PCWSTR, w};

use crate::update::release::ReleaseVersion;

pub const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/oypkah/wisp/releases/latest";
/// Opened in the browser when Wisp cannot replace its own file.
pub const RELEASE_PAGE_URL: &str = "https://github.com/oypkah/wisp/releases/latest";
/// Files from anywhere else are refused.
pub const RELEASE_DOWNLOAD_URL_PREFIX: &str = "https://github.com/oypkah/wisp/releases/download/";
pub const RELEASE_FILE_NAME: &str = "wisp.exe";
pub const RELEASE_TAG_PREFIX: char = 'v';
pub const SHA256_DIGEST_PREFIX: &str = "sha256:";

/// GitHub refuses requests without a user agent.
pub const HTTP_USER_AGENT: PCWSTR = w!("Wisp");
pub const HTTP_RESOLVE_TIMEOUT_MILLISECONDS: i32 = 10_000;
pub const HTTP_CONNECT_TIMEOUT_MILLISECONDS: i32 = 10_000;
pub const HTTP_TRANSFER_TIMEOUT_MILLISECONDS: i32 = 30_000;
pub const HTTP_READ_BUFFER_LENGTH: usize = 16 * 1024;
pub const MAXIMUM_RELEASE_DESCRIPTION_LENGTH: usize = 1024 * 1024;
pub const MAXIMUM_EXECUTABLE_LENGTH: usize = 32 * 1024 * 1024;

/// The version whose news the welcome window shows once after an update. Stays the
/// same for versions that only fix mistakes.
pub const LATEST_NEWS_VERSION: ReleaseVersion = ReleaseVersion::new(0, 5, 0);

/// Time after which using Wisp looks for updates again.
pub const UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Appended to the name of the running file.
pub const DOWNLOADED_FILE_SUFFIX: &str = ".new";
pub const PREVIOUS_FILE_SUFFIX: &str = ".old";
/// Followed by the identifier of the process that the new version replaces.
pub const REPLACED_PROCESS_ARGUMENT: &str = "--replaces-process";
pub const PROCESS_EXIT_TIMEOUT_MILLISECONDS: u32 = 30_000;
