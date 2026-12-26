//! The latest release, as GitHub describes it.

use std::fmt;

use windows::Data::Json::JsonObject;
use windows::core::HSTRING;

use crate::constants::update_constants::{
    RELEASE_DOWNLOAD_URL_PREFIX, RELEASE_FILE_NAME, RELEASE_TAG_PREFIX, SHA256_DIGEST_PREFIX,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReleaseVersion {
    major: u32,
    minor: u32,
    patch: u32,
}

impl ReleaseVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// Accepts exactly three numbers, so test versions such as `1.0.0-beta`
    /// are never offered.
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.split('.').map(|number| number.parse().ok());
        let version = Self {
            major: numbers.next()??,
            minor: numbers.next()??,
            patch: numbers.next()??,
        };
        numbers.next().is_none().then_some(version)
    }

    pub fn of_this_build() -> Option<Self> {
        Self::parse(env!("CARGO_PKG_VERSION"))
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: ReleaseVersion,
    pub download_url: String,
    /// Lowercase hexadecimal digits.
    pub sha256: String,
}

impl Release {
    /// `None` as well for a release whose file cannot be verified.
    pub fn parse(description: &str) -> Option<Self> {
        let release = JsonObject::Parse(&HSTRING::from(description)).ok()?;
        let tag = read_string(&release, "tag_name")?;
        let assets = release.GetNamedArray(&HSTRING::from("assets")).ok()?;
        let asset = (0..assets.Size().ok()?)
            .filter_map(|index| assets.GetObjectAt(index).ok())
            .find(|asset| read_string(asset, "name").as_deref() == Some(RELEASE_FILE_NAME))?;
        let download_url = read_string(&asset, "browser_download_url")
            .filter(|url| url.starts_with(RELEASE_DOWNLOAD_URL_PREFIX))?;
        let digest = read_string(&asset, "digest")?;
        Some(Self {
            version: ReleaseVersion::parse(tag.strip_prefix(RELEASE_TAG_PREFIX)?)?,
            download_url,
            sha256: digest.strip_prefix(SHA256_DIGEST_PREFIX)?.to_ascii_lowercase(),
        })
    }
}

fn read_string(object: &JsonObject, name: &str) -> Option<String> {
    let value = object.GetNamedString(&HSTRING::from(name)).ok()?;
    Some(value.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIPTION: &str = r#"{
        "tag_name": "v1.10.0",
        "body": "A \"quoted\" note with \"tag_name\": \"v9.9.9\"",
        "assets": [
            { "name": "notes.txt", "digest": null },
            {
                "name": "wisp.exe",
                "digest": "sha256:AB12",
                "browser_download_url": "https://github.com/oypkah/wisp/releases/download/v1.10.0/wisp.exe"
            }
        ]
    }"#;

    #[test]
    fn versions_are_compared_by_number() {
        let version = |text| ReleaseVersion::parse(text).expect("a version");
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("0.2.0").to_string(), "0.2.0");
        assert!(ReleaseVersion::of_this_build().is_some());
    }

    #[test]
    fn incomplete_and_test_versions_are_not_accepted() {
        for text in ["", "1", "1.0", "1.0.0.0", "1.0.0-beta", "v1.0.0", "1..0"] {
            assert_eq!(ReleaseVersion::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_program_is_found_among_the_files_of_a_release() {
        assert_eq!(
            Release::parse(DESCRIPTION),
            Some(Release {
                version: ReleaseVersion { major: 1, minor: 10, patch: 0 },
                download_url: format!("{RELEASE_DOWNLOAD_URL_PREFIX}v1.10.0/wisp.exe"),
                sha256: "ab12".to_string(),
            })
        );
    }

    #[test]
    fn releases_that_cannot_be_trusted_are_ignored() {
        for description in [
            String::new(),
            "[]".to_string(),
            r#"{ "message": "Not Found" }"#.to_string(),
            r#"{ "tag_name": "v1.0.0", "assets": [] }"#.to_string(),
            DESCRIPTION.replace("sha256:AB12", "md5:AB12"),
            DESCRIPTION.replace("github.com/oypkah", "example.com/oypkah"),
        ] {
            assert_eq!(Release::parse(&description), None, "{description}");
        }
    }
}
