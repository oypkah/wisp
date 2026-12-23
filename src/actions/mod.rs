//! Open/Closed contextual action engine for selected text.
//!
//! Adding a new capability requires only implementing [`selection_action::SelectionAction`]
//! and registering it in [`action_registry::ActionRegistry`].

pub mod action_registry;
pub mod ask_assistant_action;
pub mod bank_account_action;
pub mod change_case_action;
pub mod clean_whitespace_action;
pub mod color_preview_action;
pub mod copy_text_action;
pub mod currency_conversion_action;
pub mod cut_text_action;
pub mod date_and_time_action;
pub mod math_evaluation_action;
pub mod open_settings_action;
pub mod open_target_action;
pub mod paste_text_action;
pub mod selection_action;
pub mod translate_action;
pub mod unit_conversion_action;
pub mod web_button_action;
pub mod web_search_action;
