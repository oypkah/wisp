//! Layout dimensions (in device-independent pixels), timings, and thresholds.

pub const STANDARD_WINDOWS_DPI: f32 = 96.0;

/// Maximum width allocated for the overlay pill (in DIPs).
pub const OVERLAY_CANVAS_MAX_WIDTH_DIP: f32 = 620.0;

/// Pill geometry in DIPs.
pub const PILL_HEIGHT_DIP: f32 = 38.0;
pub const PILL_CORNER_RADIUS_DIP: f32 = 12.0;
pub const PILL_ARROW_HEIGHT_DIP: f32 = 7.0;
pub const PILL_ARROW_HALF_WIDTH_DIP: f32 = 8.0;
pub const PILL_HORIZONTAL_PADDING_DIP: f32 = 6.0;
pub const PILL_VERTICAL_PADDING_DIP: f32 = 4.0;
pub const ACTION_ITEM_GAP_DIP: f32 = 4.0;
pub const ACTION_ITEM_CORNER_RADIUS_DIP: f32 = 8.0;
pub const ACTION_ICON_ONLY_WIDTH_DIP: f32 = 34.0;
pub const ACTION_LABELED_HORIZONTAL_PADDING_DIP: f32 = 10.0;
pub const ACTION_ICON_LABEL_GAP_DIP: f32 = 6.0;
pub const COLOR_SWATCH_SIZE_DIP: f32 = 14.0;
pub const COLOR_SWATCH_CORNER_RADIUS_DIP: f32 = 4.0;
pub const SEPARATOR_WIDTH_DIP: f32 = 1.0;
pub const SEPARATOR_VERTICAL_MARGIN_DIP: f32 = 9.0;

/// Cursor offset and monitor edge safety margins (in DIPs).
pub const CURSOR_VERTICAL_OFFSET_DIP: f32 = 12.0;
pub const MONITOR_EDGE_SAFETY_MARGIN_DIP: f32 = 10.0;

/// Tooltip geometry in DIPs.
pub const TOOLTIP_HEIGHT_DIP: f32 = 28.0;
pub const TOOLTIP_CORNER_RADIUS_DIP: f32 = 7.0;
pub const TOOLTIP_HORIZONTAL_PADDING_DIP: f32 = 10.0;
pub const TOOLTIP_GAP_DIP: f32 = 6.0;

/// Mouse gesture detection thresholds.
pub const MINIMUM_DRAG_DISTANCE_PHYSICAL_PX: i32 = 6;
pub const MAXIMUM_CLICK_HOLD_FOR_DOUBLE_CLICK_MS: u64 = 500;

/// Selection text constraints.
/// Measured in UTF-16 units; longer selections are ignored rather than truncated.
pub const MAXIMUM_SELECTION_UTF16_LENGTH: usize = 100_000;
pub const MAXIMUM_MATH_EXPRESSION_BYTE_LENGTH: usize = 256;
pub const MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT: usize = 24;
pub const MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT: usize = 512;

/// Clipboard fallback timings.
pub const CLIPBOARD_COPY_POLL_INTERVAL_MS: u64 = 12;
pub const CLIPBOARD_COPY_MAX_ATTEMPTS: usize = 25;
/// How long an application gets to read pasted text before the user's own
/// clipboard contents are put back.
pub const PASTE_SETTLE_DELAY_MS: u64 = 500;
pub const CLIPBOARD_OPEN_MAX_ATTEMPTS: usize = 6;
pub const CLIPBOARD_OPEN_RETRY_INTERVAL_MS: u64 = 10;
/// Clipboards larger than this are left alone instead of being backed up.
pub const MAXIMUM_CLIPBOARD_SNAPSHOT_BYTES: usize = 256 * 1024 * 1024;
pub const INPUT_MODIFIER_SETTLE_DELAY_MS: u64 = 15;

/// Compositor GPU animation parameters.
pub const SPRING_ANIMATION_DAMPING_RATIO: f32 = 0.82;
pub const SPRING_ANIMATION_PERIOD_100NS: i64 = 380_000; // 38 ms
pub const FADE_IN_DURATION_MS: i64 = 110;
