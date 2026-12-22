//! Action identifiers, URL templates, shell verbs, and parsing prefixes.

use windows::core::{PCWSTR, w};

pub const ACTION_ID_MATH_EVALUATION: &str = "math_evaluation";
pub const ACTION_ID_COLOR_PREVIEW: &str = "color_preview";
pub const ACTION_ID_OPEN_TARGET: &str = "open_target";
pub const ACTION_ID_COPY_TEXT: &str = "copy_text";
pub const ACTION_ID_CUT_TEXT: &str = "cut_text";
pub const ACTION_ID_PASTE_TEXT: &str = "paste_text";
pub const ACTION_ID_CHANGE_CASE: &str = "change_case";
pub const ACTION_ID_CLEAN_WHITESPACE: &str = "clean_whitespace";
pub const ACTION_ID_TRANSLATE: &str = "translate";
pub const ACTION_ID_WEB_SEARCH: &str = "web_search";
pub const ACTION_ID_ASK_ASSISTANT: &str = "ask_assistant";
pub const ACTION_ID_OPEN_SETTINGS: &str = "open_settings";
pub const ACTION_ID_MESSAGE: &str = "message";

pub const SHELL_VERB_OPEN: PCWSTR = w!("open");

pub const SCHEME_HTTP_PREFIX: &str = "http://";
pub const SCHEME_HTTPS_PREFIX: &str = "https://";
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

pub const FILE_EXPLORER_EXECUTABLE: PCWSTR = w!("explorer.exe");
pub const FILE_EXPLORER_SELECT_ARGUMENT: &str = "/select,";

pub const MATH_RESULT_LABEL_PREFIX: &str = "= ";
