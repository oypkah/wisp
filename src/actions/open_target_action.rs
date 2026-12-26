//! Opens selected URLs in the browser, shows selected coordinates on a map, starts
//! a message to selected e-mail addresses, and reveals selected file paths in File Explorer. Selected files are never launched.

use std::path::Path;

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::{
    ACTION_ID_OPEN_TARGET, DOMAIN_WWW_PREFIX, FILE_EXPLORER_SELECT_ARGUMENT, MAP_URL_PREFIX,
    SCHEME_HTTP_PREFIX, SCHEME_HTTPS_PREFIX, SCHEME_MAIL_PREFIX,
};
use crate::constants::theme_palette::{GLYPH_MAIL, GLYPH_MAP_PIN, GLYPH_OPEN_EXTERNAL};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::coordinates::Coordinates;
use crate::domain::selection_context::SelectionContext;
use crate::domain::url_encoding::percent_encode;
use crate::localization::ui_text::UiText;
use crate::platform::display_environment::is_network_drive;

const MINIMUM_DOMAIN_ENDING_LENGTH: usize = 2;
const NETWORK_PATH_PREFIX: &str = r"\\";
const CHARACTERS_INVALID_IN_PATHS: &[char] = &['"', '<', '>', '|', '?', '*'];

/// A quote could end the address on the command line of a browser.
fn is_invalid_in_url(character: char) -> bool {
    character == '"' || character.is_whitespace()
}

/// A name, a number, or an address such as `[::1]`.
fn can_begin_host(character: char) -> bool {
    character.is_alphanumeric() || character == '['
}

/// Only plain addresses, because a mail program could read anything else in them
/// as a command.
fn is_email_address(text: &str) -> bool {
    let Some((name, domain)) = text.split_once('@') else {
        return false;
    };
    let has_only = |part: &str, punctuation: &[char]| {
        !part.is_empty()
            && part.chars().all(|ch| ch.is_ascii_alphanumeric() || punctuation.contains(&ch))
    };
    let (_, ending) = domain.rsplit_once('.').unwrap_or_default();
    name.split('.').all(|part| has_only(part, &['_', '+', '-']))
        && domain.split('.').all(|part| has_only(part, &['-']) && !part.starts_with('-'))
        && ending.len() >= MINIMUM_DOMAIN_ENDING_LENGTH
        && ending.chars().all(|character| character.is_ascii_alphabetic())
}

#[derive(Clone, Debug, PartialEq)]
enum DetectedTarget {
    WebUrl(String),
    MapLocation(Coordinates),
    EmailAddress(String),
    FilesystemPath(String),
    /// `\\server\share` itself, which has no parent folder to select it in.
    NetworkShareRoot(String),
}

pub struct OpenTargetAction;

impl OpenTargetAction {
    fn classify_target(candidate: &str) -> Option<DetectedTarget> {
        if let Some(coordinates) = Coordinates::parse(candidate) {
            return Some(DetectedTarget::MapLocation(coordinates));
        }

        let stripped = candidate.trim().trim_matches(|ch| matches!(ch, '"' | '\'' | '<' | '>'));
        if stripped.is_empty() || stripped.contains('\n') || stripped.contains('\r') {
            return None;
        }

        let lower = stripped.to_ascii_lowercase();
        let web_address = lower
            .strip_prefix(SCHEME_HTTPS_PREFIX)
            .or_else(|| lower.strip_prefix(SCHEME_HTTP_PREFIX));
        // Computers in the local network have names without a dot.
        if web_address.is_some_and(|address| address.starts_with(can_begin_host))
            && !stripped.contains(is_invalid_in_url)
        {
            return Some(DetectedTarget::WebUrl(stripped.to_string()));
        }

        if lower.starts_with(DOMAIN_WWW_PREFIX)
            && !stripped.contains(is_invalid_in_url)
            && stripped[DOMAIN_WWW_PREFIX.len()..].contains('.')
        {
            return Some(DetectedTarget::WebUrl(format!(
                "{SCHEME_HTTPS_PREFIX}{stripped}"
            )));
        }

        let address = lower.strip_prefix(SCHEME_MAIL_PREFIX).map_or(stripped, |address| {
            &stripped[stripped.len() - address.len()..]
        });
        if is_email_address(address) {
            return Some(DetectedTarget::EmailAddress(address.to_string()));
        }

        Self::classify_filesystem_path(stripped)
    }

    /// Runs on every selection, so it must never contact another computer:
    /// probing a network path can hang and sends the user's Windows credentials
    /// to whichever server the text names. Network paths are recognized by
    /// shape only and reached when the user clicks.
    fn classify_filesystem_path(text: &str) -> Option<DetectedTarget> {
        if text.contains(CHARACTERS_INVALID_IN_PATHS) {
            return None;
        }
        let path = text.replace('/', r"\");

        if let Some(network_location) = path.strip_prefix(NETWORK_PATH_PREFIX) {
            let mut components = network_location.trim_end_matches('\\').split('\\');
            let server = components.next().unwrap_or_default();
            let share = components.next().unwrap_or_default();
            let is_plausible = !server.is_empty()
                && server != "."
                && !server.contains(char::is_whitespace)
                && !share.trim().is_empty();
            let has_item_below_share = components.next().is_some();
            return is_plausible.then_some(if has_item_below_share {
                DetectedTarget::FilesystemPath(path)
            } else {
                DetectedTarget::NetworkShareRoot(path)
            });
        }

        let bytes = path.as_bytes();
        let is_drive_path = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\';
        (is_drive_path && (is_network_drive(bytes[0] as char) || Path::new(&path).exists()))
            .then_some(DetectedTarget::FilesystemPath(path))
    }

    fn build_explorer_arguments(target_path: &str, select_in_parent: bool) -> String {
        // A trailing backslash would escape the closing quote; `C:\` needs its own.
        let target_path = if target_path.ends_with(r":\") {
            target_path
        } else {
            target_path.trim_end_matches('\\')
        };
        if select_in_parent {
            format!("{FILE_EXPLORER_SELECT_ARGUMENT}\"{target_path}\"")
        } else {
            format!("\"{target_path}\"")
        }
    }
}

impl SelectionAction for OpenTargetAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_OPEN_TARGET
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_open
    }

    fn settings_hint(&self, text: &UiText) -> &'static str {
        text.settings_hint_open
    }

    fn settings_glyph(&self) -> char {
        GLYPH_OPEN_EXTERNAL
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Result
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let text = environment.text;
        let (label, tooltip, glyph) = match Self::classify_target(context.trimmed_text())? {
            DetectedTarget::WebUrl(_) => {
                (text.label_open_link, text.tooltip_open_link, GLYPH_OPEN_EXTERNAL)
            }
            DetectedTarget::MapLocation(_) => {
                (text.label_open_map, text.tooltip_open_map, GLYPH_MAP_PIN)
            }
            DetectedTarget::EmailAddress(_) => {
                (text.label_write_email, text.tooltip_write_email, GLYPH_MAIL)
            }
            DetectedTarget::FilesystemPath(_) | DetectedTarget::NetworkShareRoot(_) => {
                (text.label_reveal_path, text.tooltip_reveal_path, GLYPH_OPEN_EXTERNAL)
            }
        };

        Some(ActionDescriptor::accented_label(
            ACTION_ID_OPEN_TARGET,
            tooltip,
            glyph,
            label.to_string(),
        ))
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        match Self::classify_target(context.trimmed_text()) {
            Some(DetectedTarget::WebUrl(url)) => ActionEffect::OpenUrl(url),
            Some(DetectedTarget::MapLocation(coordinates)) => {
                let query = percent_encode(&coordinates.to_string());
                ActionEffect::OpenUrl(format!("{MAP_URL_PREFIX}{query}"))
            }
            Some(DetectedTarget::EmailAddress(address)) => {
                ActionEffect::OpenUrl(format!("{SCHEME_MAIL_PREFIX}{address}"))
            }
            Some(DetectedTarget::FilesystemPath(path)) => ActionEffect::OpenFileExplorer {
                arguments: Self::build_explorer_arguments(&path, true),
            },
            Some(DetectedTarget::NetworkShareRoot(path)) => ActionEffect::OpenFileExplorer {
                arguments: Self::build_explorer_arguments(&path, false),
            },
            None => ActionEffect::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::english::ENGLISH;

    #[test]
    fn coordinates_open_on_a_map() {
        let text = "41°00'29.52\"N 28°58'42.24\"E".to_string();
        let context = SelectionContext::try_new(text, PhysicalPoint::new(0, 0)).expect("a selection");
        let environment = ActionEnvironment::with_text(&ENGLISH);
        let descriptor = OpenTargetAction.evaluate(&context, &environment).expect("a button");
        assert_eq!(descriptor.display_label.as_deref(), Some(ENGLISH.label_open_map));
        assert_eq!(
            OpenTargetAction.execute(&context, &environment),
            ActionEffect::OpenUrl(
                "https://www.google.com/maps/search/?api=1&query=41.008200%2C28.978400".to_string()
            )
        );
    }

    #[test]
    fn recognizes_https_and_www_urls_and_rejects_plain_words() {
        assert_eq!(
            OpenTargetAction::classify_target("https://github.com/rust-lang/rust"),
            Some(DetectedTarget::WebUrl(
                "https://github.com/rust-lang/rust".to_string()
            ))
        );
        assert_eq!(
            OpenTargetAction::classify_target("www.microsoft.com"),
            Some(DetectedTarget::WebUrl(
                "https://www.microsoft.com".to_string()
            ))
        );
        assert!(OpenTargetAction::classify_target("just some selected sentence").is_none());
    }

    #[test]
    fn addresses_in_the_local_network_need_no_dot() {
        for text in ["http://localhost:3000", "https://intranet/wiki", "http://[::1]:8080/"] {
            let expected = Some(DetectedTarget::WebUrl(text.to_string()));
            assert_eq!(OpenTargetAction::classify_target(text), expected, "{text}");
        }
        for text in ["http://", "https://...", "https:///path", "http://?a=b.c"] {
            assert!(OpenTargetAction::classify_target(text).is_none(), "{text}");
        }
    }

    #[test]
    fn only_plain_email_addresses_are_recognized() {
        for (text, address) in [
            ("name.surname+tag@mail.example.com", "name.surname+tag@mail.example.com"),
            ("<name@example.com>", "name@example.com"),
            ("MAILTO:Name@example.com", "Name@example.com"),
        ] {
            let expected = Some(DetectedTarget::EmailAddress(address.to_string()));
            assert_eq!(OpenTargetAction::classify_target(text), expected, "{text}");
        }
        for text in [
            "name@example", "@example.com", "name@", "a b@example.com", "a@b@example.com",
            "name@example.com?attach=C:\\file", "name@.com", "name@example.1", "name.@example.com",
            "name@example.com%0Acc",
        ] {
            assert!(OpenTargetAction::classify_target(text).is_none(), "{text}");
        }
    }

    #[test]
    fn addresses_with_a_quote_or_a_space_are_not_opened() {
        for text in ["https://a.com\"--flag", "www.a.com\"--flag", "https://a.com b"] {
            assert!(OpenTargetAction::classify_target(text).is_none(), "{text}");
        }
    }

    #[test]
    fn network_paths_are_recognized_without_contacting_the_server() {
        // `.invalid` never resolves, so reaching for it would return `None`.
        assert_eq!(
            OpenTargetAction::classify_target(r"\\server.invalid\share\report.docx"),
            Some(DetectedTarget::FilesystemPath(
                r"\\server.invalid\share\report.docx".to_string()
            ))
        );
        assert_eq!(
            OpenTargetAction::classify_target(r"\\server.invalid\share\"),
            Some(DetectedTarget::NetworkShareRoot(r"\\server.invalid\share\".to_string()))
        );
        for text in [r"\\hline", r"\\ a comment \ here", r"\\?\C:\Windows", r"\\.\pipe\name"] {
            assert!(OpenTargetAction::classify_target(text).is_none(), "{text}");
        }
    }

    #[test]
    fn local_paths_must_exist_and_are_selected_rather_than_launched() {
        let executable = std::env::current_exe().expect("test executable path");
        let path = executable.to_string_lossy().into_owned();
        assert_eq!(
            OpenTargetAction::classify_target(&path),
            Some(DetectedTarget::FilesystemPath(path.clone()))
        );
        assert_eq!(
            OpenTargetAction::build_explorer_arguments(&path, true),
            format!("/select,\"{path}\"")
        );
        assert!(OpenTargetAction::classify_target(r"C:\no\such\file.txt").is_none());
    }
}
