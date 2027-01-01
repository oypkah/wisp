//! Text selection extraction strategies following the Strategy and Chain of
//! Responsibility patterns.

pub mod clipboard_fallback_reader;
pub mod pending_copy;
pub mod selection_reader;
pub mod selection_worker;
pub mod stale_selection_filter;
pub mod ui_automation_reader;
