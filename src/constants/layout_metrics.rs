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
/// How far beside the selected text a gesture still counts as touching it.
pub const SELECTION_TOUCH_TOLERANCE_PHYSICAL_PX: i32 = 8;
/// How long Wisp waits before it asks again, because some applications report a new
/// selection only a moment after the mouse button has been released.
pub const SELECTION_RETRY_DELAYS_MS: [u64; 3] = [40, 80, 160];
/// A selection counts as complete when it has not changed for this long. Firefox still
/// reports it without the last letters right after the mouse button has been released.
pub const SELECTION_SETTLE_DELAY_MS: u64 = 30;
pub const SELECTION_SETTLE_MAX_ATTEMPTS: usize = 5;
/// Chromium only starts describing its contents when it is asked for the first
/// time, so the first answer has no text.
pub const FOCUSED_ELEMENT_MAX_ATTEMPTS: usize = 2;
/// How many elements around the mouse are asked whether they are a text field.
pub const TEXT_FIELD_SEARCH_DEPTH: usize = 12;

/// Selection text constraints.
/// Measured in UTF-16 units; longer selections are ignored rather than truncated.
pub const MAXIMUM_SELECTION_UTF16_LENGTH: usize = 100_000;
pub const MAXIMUM_MATH_EXPRESSION_BYTE_LENGTH: usize = 256;
pub const MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT: usize = 24;
pub const MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT: usize = 512;

/// Clipboard fallback timings.
pub const CLIPBOARD_COPY_POLL_INTERVAL_MS: u64 = 12;
pub const CLIPBOARD_COPY_MAX_ATTEMPTS: usize = 25;
/// How long an application gets to finish a copy that it has begun. Some try for
/// a second when another program reads the clipboard at the same time.
pub const MAXIMUM_COPY_COMPLETION_WAIT_MS: u32 = 1_500;
/// How long a slow application gets to copy after all. The bar no longer opens
/// then, but the user's own clipboard contents are put back.
pub const MAXIMUM_LATE_COPY_WAIT_MS: u64 = 3_000;
/// Contents that arrive this soon after a click were copied by the user.
pub const OWN_COPY_AFTER_CLICK_MS: u64 = 250;
/// How long an application gets to start reading pasted text.
pub const MAXIMUM_PASTE_WAIT_MS: u64 = 3_000;
/// Pause between reading pasted text and putting the user's own clipboard
/// contents back, for applications that read more than once.
pub const PASTE_SETTLE_DELAY_MS: u64 = 200;
/// How long the paste shortcut gets to arrive when something else, such as a
/// clipboard manager, has read the text first.
pub const PASTE_START_DELAY_AFTER_UNKNOWN_READER_MS: u64 = 500;
pub const CLIPBOARD_OPEN_MAX_ATTEMPTS: usize = 30;
/// Putting the user's own contents back is worth a longer wait.
pub const CLIPBOARD_RESTORE_MAX_ATTEMPTS: usize = 100;
pub const CLIPBOARD_OPEN_RETRY_INTERVAL_MS: u64 = 10;
/// Clipboards larger than this are left alone instead of being backed up.
pub const MAXIMUM_CLIPBOARD_SNAPSHOT_BYTES: usize = 256 * 1024 * 1024;
pub const INPUT_MODIFIER_SETTLE_DELAY_MS: u64 = 15;
/// At most this much time passes between two steps of the clock that Windows uses for
/// the times of clicks.
pub const CLICK_CLOCK_STEP_MS: u64 = 16;
/// How long a window gets to become active after it has been clicked.
pub const WINDOW_ACTIVATION_MAX_ATTEMPTS: usize = 50;
pub const WINDOW_ACTIVATION_POLL_INTERVAL_MS: u64 = 10;

/// Compositor GPU animation parameters.
pub const SPRING_ANIMATION_DAMPING_RATIO: f32 = 0.82;
pub const SPRING_ANIMATION_PERIOD_100NS: i64 = 380_000; // 38 ms
pub const FADE_IN_DURATION_MS: i64 = 110;
