//! Action identifiers, URL templates, shell verbs, and parsing prefixes.

use windows::core::{PCWSTR, w};

use crate::domain::action_identifier::ActionIdentifier;

/// Shown in the settings for each place where a result can be written.
pub const REPLACED_CALCULATION_EXAMPLE: &str = "100+25 → 125";
pub const CONTINUED_CALCULATION_EXAMPLE: &str = "100+25 → 100+25=125";
pub const ACTION_ID_MATH_EVALUATION: ActionIdentifier = ActionIdentifier::BuiltIn("math_evaluation");
pub const ACTION_ID_COLOR_PREVIEW: ActionIdentifier = ActionIdentifier::BuiltIn("color_preview");
pub const ACTION_ID_OPEN_TARGET: ActionIdentifier = ActionIdentifier::BuiltIn("open_target");
pub const ACTION_ID_UNIT_CONVERSION: ActionIdentifier = ActionIdentifier::BuiltIn("unit_conversion");
pub const ACTION_ID_CURRENCY_CONVERSION: ActionIdentifier =
    ActionIdentifier::BuiltIn("currency_conversion");
pub const ACTION_ID_DATE_AND_TIME: ActionIdentifier = ActionIdentifier::BuiltIn("date_and_time");
pub const ACTION_ID_BANK_ACCOUNT: ActionIdentifier = ActionIdentifier::BuiltIn("bank_account");
pub const ACTION_ID_COPY_TEXT: ActionIdentifier = ActionIdentifier::BuiltIn("copy_text");
pub const ACTION_ID_CUT_TEXT: ActionIdentifier = ActionIdentifier::BuiltIn("cut_text");
pub const ACTION_ID_PASTE_TEXT: ActionIdentifier = ActionIdentifier::BuiltIn("paste_text");
pub const ACTION_ID_CHANGE_CASE: ActionIdentifier = ActionIdentifier::BuiltIn("change_case");
pub const ACTION_ID_CLEAN_WHITESPACE: ActionIdentifier = ActionIdentifier::BuiltIn("clean_whitespace");
pub const ACTION_ID_TRANSLATE: ActionIdentifier = ActionIdentifier::BuiltIn("translate");
pub const ACTION_ID_WEB_SEARCH: ActionIdentifier = ActionIdentifier::BuiltIn("web_search");
pub const ACTION_ID_ASK_ASSISTANT: ActionIdentifier = ActionIdentifier::BuiltIn("ask_assistant");
pub const ACTION_ID_OPEN_SETTINGS: ActionIdentifier = ActionIdentifier::BuiltIn("open_settings");
pub const ACTION_ID_MESSAGE: ActionIdentifier = ActionIdentifier::BuiltIn("message");

pub const SHELL_VERB_OPEN: PCWSTR = w!("open");

pub const SCHEME_HTTP_PREFIX: &str = "http://";
pub const SCHEME_HTTPS_PREFIX: &str = "https://";
/// Opens a new message in the mail program.
pub const SCHEME_MAIL_PREFIX: &str = "mailto:";
pub const SCHEME_END: char = ':';
pub const DOMAIN_WWW_PREFIX: &str = "www.";
pub const RGB_FUNCTION_PREFIX: &str = "rgb(";
pub const RGBA_FUNCTION_PREFIX: &str = "rgba(";
pub const HEX_COLOR_PREFIX: char = '#';

pub const DEFAULT_WEB_SEARCH_URL_PREFIX: &str = "https://www.google.com/search?q=";
/// Followed by the target language. The language of the text is detected.
pub const TRANSLATION_URL_PREFIX: &str =
    "https://translate.google.com/?op=translate&sl=auto&tl=";
pub const TRANSLATION_URL_TEXT_PARAMETER: &str = "&text=";
/// Tested with Windows and Google Translate, which both accept longer addresses.
pub const MAXIMUM_TRANSLATION_QUERY_LENGTH: usize = 14_000;

/// Both fill in the text and let the user send it. ChatGPT sends it right away
/// when nobody is signed in.
pub const CHATGPT_URL_PREFIX: &str = "https://chatgpt.com/?q=";
pub const CLAUDE_URL_PREFIX: &str = "https://claude.ai/new?q=";
pub const GEMINI_URL: &str = "https://gemini.google.com/app";
pub const MAXIMUM_ASSISTANT_QUERY_LENGTH: usize = 14_000;

/// Followed by the latitude and the longitude.
pub const MAP_URL_PREFIX: &str = "https://www.google.com/maps/search/?api=1&query=";

pub const FILE_EXPLORER_EXECUTABLE: PCWSTR = w!("explorer.exe");
pub const FILE_EXPLORER_SELECT_ARGUMENT: &str = "/select,";

/// In front of exact results.
pub const RESULT_LABEL_PREFIX: &str = "= ";
