//! Win32 class names, mutex identifiers, custom window messages, and resource IDs.

use windows::Win32::UI::WindowsAndMessaging::WM_APP;
use windows::core::{PCWSTR, w};

pub const SINGLE_INSTANCE_MUTEX_NAME: PCWSTR = w!("Local\\WispSingleInstanceMutex");
pub const OVERLAY_WINDOW_CLASS_NAME: PCWSTR = w!("WispOverlayWindowClass");
/// Not the class of the bar, by which a second instance finds the first one.
pub const TOOLTIP_WINDOW_CLASS_NAME: PCWSTR = w!("WispTooltipWindowClass");
pub const OVERLAY_WINDOW_TITLE: PCWSTR = w!("Wisp");
pub const SETTINGS_WINDOW_CLASS_NAME: PCWSTR = w!("WispSettingsWindowClass");
pub const WELCOME_WINDOW_CLASS_NAME: PCWSTR = w!("WispWelcomeWindowClass");
pub const BUTTON_EDITOR_WINDOW_CLASS_NAME: PCWSTR = w!("WispButtonEditorWindowClass");
pub const POPUP_MENU_WINDOW_CLASS_NAME: PCWSTR = w!("WispPopupMenuWindowClass");
pub const REGION_SELECTOR_WINDOW_CLASS_NAME: PCWSTR = w!("WispRegionSelectorWindowClass");
pub const DEFERRED_CLIPBOARD_WINDOW_CLASS_NAME: PCWSTR = w!("WispDeferredClipboardWindowClass");
/// Clipboard managers and the clipboard history of Windows skip such contents.
pub const CLIPBOARD_FORMAT_HIDDEN_FROM_HISTORY: PCWSTR =
    w!("ExcludeClipboardContentFromMonitorProcessing");
/// A calculation, because its result shows best that the bar fits the selection.
pub const PRACTICE_TEXT: PCWSTR = w!("100 + 25");
/// Drawn as part of a picture, to be read from the screen. Windows recognizes
/// these digits reliably; it often misses parts of others, such as `60 + 40`.
pub const PICTURE_PRACTICE_TEXT: &str = "120 + 80";

/// Posted by the mouse hook when a drag-select or double-click gesture completes.
pub const WM_APP_SELECTION_GESTURE: u32 = WM_APP + 1;
/// Posted by the mouse hook when a click or scroll occurs outside the visible pill.
pub const WM_APP_DISMISS_OVERLAY: u32 = WM_APP + 2;
/// Posted by the background selection worker when text extraction finishes.
pub const WM_APP_SELECTION_READY: u32 = WM_APP + 3;
/// Posted by the system tray icon callback on user interaction.
pub const WM_APP_TRAY_ICON_EVENT: u32 = WM_APP + 4;
/// Posted by the settings window after the user picks another interface language.
pub const WM_APP_LANGUAGE_CHANGED: u32 = WM_APP + 5;
/// Posted by a second instance, which then exits.
pub const WM_APP_OPEN_SETTINGS: u32 = WM_APP + 6;
/// Posted to the welcome window when the bar has opened for its practice text.
pub const WM_APP_PRACTICE_SUCCEEDED: u32 = WM_APP + 7;
/// Posted when the text of a framed screen region has been recognized.
pub const WM_APP_SCREEN_TEXT_READY: u32 = WM_APP + 8;
/// Posted to the welcome window when text has been read from the screen.
pub const WM_APP_SCREEN_TEXT_PRACTICE_SUCCEEDED: u32 = WM_APP + 9;
/// Posted when a search for a new version or its download has ended.
pub const WM_APP_UPDATE_PROGRESS: u32 = WM_APP + 10;
/// Posted to the settings window when what it shows about updates has changed.
pub const WM_APP_UPDATE_STATE_CHANGED: u32 = WM_APP + 11;
/// Posted when the download of the exchange rates has ended.
pub const WM_APP_EXCHANGE_RATES_READY: u32 = WM_APP + 12;
/// Posted by the keyboard hook when the keys of a selection are released.
pub const WM_APP_KEYBOARD_SELECTION: u32 = WM_APP + 13;
/// Posted by the settings or the welcome window when Wisp should react to the
/// keyboard, the mouse, or updates in another way.
pub const WM_APP_BEHAVIOR_CHANGED: u32 = WM_APP + 14;
/// Posted by the mouse hook when it has held back a press that may paste.
pub const WM_APP_PASTE_BUTTON_PRESSED: u32 = WM_APP + 15;
/// Posted when the settings or the welcome window has been closed.
pub const WM_APP_OWN_WINDOW_CLOSED: u32 = WM_APP + 16;
/// Posted by the hooks when it is clear what happens to text selected in a text field.
/// `WPARAM` is zero if the text has been replaced and must not be copied.
pub const WM_APP_PENDING_COPY_DECIDED: u32 = WM_APP + 17;
/// Posted by the mouse hook after a click while such text has not been copied yet.
pub const WM_APP_PENDING_COPY_CLICK: u32 = WM_APP + 18;

pub const TRAY_ICON_IDENTIFIER: u32 = 1;
pub const SCREEN_TEXT_SHORTCUT_IDENTIFIER: i32 = 1;
pub const SELECTION_SHORTCUT_IDENTIFIER: i32 = 2;
/// These match the numbers in `assets/wisp.rc`.
pub const APPLICATION_ICON_RESOURCE_ID: u16 = 1;
pub const OPEN_HAND_CURSOR_RESOURCE_ID: u16 = 2;
pub const CLOSED_HAND_CURSOR_RESOURCE_ID: u16 = 3;

/// Broadcast by Explorer to every top-level window whenever the taskbar is recreated.
pub const TASKBAR_CREATED_MESSAGE_NAME: PCWSTR = w!("TaskbarCreated");

/// Top-level class shared by Chromium and Electron applications. These accept
/// `Ctrl+Insert` as copy, which unlike `Ctrl+C` cannot interrupt a process
/// running in an embedded terminal (e.g., the one inside VS Code).
pub const CHROMIUM_WINDOW_CLASS: &str = "Chrome_WidgetWin_1";

/// Visual Studio copies the whole line when nothing is selected and marks it
/// with this clipboard format.
pub const LINE_COPIED_WITHOUT_SELECTION_FORMAT: PCWSTR =
    w!("VisualStudioEditorOperationsLineCutCopyClipboardTag");

/// Window classes where simulated `Ctrl+C` fallback must never execute
/// (e.g., terminals where `Ctrl+C` sends `SIGINT`, or desktop/shell surfaces).
pub const CLIPBOARD_FALLBACK_BLOCKED_WINDOW_CLASSES: &[&str] = &[
    "CASCADIA_HOSTING_WINDOW_CLASS",
    "ConsoleWindowClass",
    "mintty",
    "VirtualConsoleClass",
    "PuTTY",
    "Alacritty",
    "org.wezfurlong.wezterm",
    "CabinetWClass",
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];
