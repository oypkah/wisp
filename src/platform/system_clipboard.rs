//! RAII-guarded Windows clipboard access, full-content backup, and safe
//! simulation of the copy, cut, and paste shortcuts.

use std::ptr::copy_nonoverlapping;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardFormatNameW, GetClipboardOwner, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_DIB, CF_DIBV5, CF_ENHMETAFILE, CF_HDROP, CF_METAFILEPICT, CF_OWNERDISPLAY,
    CF_PALETTE, CF_UNICODETEXT, CLIPBOARD_FORMAT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_INSERT,
    VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{SMTO_NORMAL, SendMessageTimeoutW, WM_NULL};
use windows::core::Result;

use crate::constants::layout_metrics::{
    CLIPBOARD_OPEN_MAX_ATTEMPTS, CLIPBOARD_OPEN_RETRY_INTERVAL_MS, CLIPBOARD_RESTORE_MAX_ATTEMPTS,
    INPUT_MODIFIER_SETTLE_DELAY_MS, MAXIMUM_CLIPBOARD_SNAPSHOT_BYTES,
    MAXIMUM_COPY_COMPLETION_WAIT_MS,
};
use crate::constants::window_identifiers::{
    CHROMIUM_WINDOW_CLASS, LINE_COPIED_WITHOUT_SELECTION_FORMAT,
};
use crate::platform::mouse_input::OWN_INPUT_MARKER;

const VIRTUAL_KEY_C: VIRTUAL_KEY = VIRTUAL_KEY(0x43);
const VIRTUAL_KEY_V: VIRTUAL_KEY = VIRTUAL_KEY(0x56);
const VIRTUAL_KEY_X: VIRTUAL_KEY = VIRTUAL_KEY(0x58);
const KEY_PRESSED_HIGH_BIT_MASK: u16 = 0x8000;

/// Private and GDI-object format ranges (`CF_PRIVATEFIRST` to `CF_GDIOBJLAST`)
/// and display-only formats, whose data belongs to the application that set it.
const OWNER_BOUND_FORMAT_RANGES: [std::ops::RangeInclusive<u32>; 2] =
    [0x0080..=0x008E, 0x0200..=0x03FF];
const MAXIMUM_FORMAT_NAME_LENGTH: usize = 128;

/// Virtual files (e.g., Outlook attachments) live in the source application.
const VIRTUAL_FILE_FORMAT_NAMES: &[&str] = &["FileGroupDescriptorW", "FileGroupDescriptor"];
/// OLE bookkeeping that refers to the live source object and is stale once copied.
const OLE_LINK_FORMAT_NAMES: &[&str] = &[
    "DataObject",
    "Ole Private Data",
    "Object Descriptor",
    "Link Source",
    "Link Source Descriptor",
    "ObjectLink",
    "OwnerLink",
    "Native",
    "Embed Source",
    "Embedded Object",
];

/// Ensures `CloseClipboard` is always called when leaving scope.
pub struct ScopedClipboardGuard;

impl ScopedClipboardGuard {
    fn try_open() -> Option<Self> {
        Self::try_open_with_attempts(None, CLIPBOARD_OPEN_MAX_ATTEMPTS)
    }

    /// `new_owner` owns what is placed after the clipboard has been emptied.
    pub fn try_open_for(new_owner: HWND) -> Option<Self> {
        Self::try_open_with_attempts(Some(new_owner), CLIPBOARD_OPEN_MAX_ATTEMPTS)
    }

    /// Retries, because another application may hold the clipboard for a while
    /// right after it changes.
    fn try_open_with_attempts(new_owner: Option<HWND>, maximum_attempts: usize) -> Option<Self> {
        for attempt in 0..maximum_attempts {
            if attempt > 0 {
                thread::sleep(Duration::from_millis(CLIPBOARD_OPEN_RETRY_INTERVAL_MS));
            }
            if unsafe { OpenClipboard(new_owner) }.is_ok() {
                return Some(Self);
            }
        }
        None
    }

    pub fn empty(&self) -> Result<()> {
        unsafe { EmptyClipboard() }
    }
}

impl Drop for ScopedClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

/// Ensures `GlobalUnlock` is always called when leaving scope.
struct ScopedGlobalLock {
    memory_handle: HGLOBAL,
    pointer: *mut core::ffi::c_void,
}

impl ScopedGlobalLock {
    fn try_lock(memory_handle: HGLOBAL) -> Option<Self> {
        let pointer = unsafe { GlobalLock(memory_handle) };
        if pointer.is_null() {
            None
        } else {
            Some(Self { memory_handle, pointer })
        }
    }
}

impl Drop for ScopedGlobalLock {
    fn drop(&mut self) {
        unsafe {
            let _ = GlobalUnlock(self.memory_handle);
        }
    }
}

pub fn current_clipboard_sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Applications such as those with OLE copy in several steps and write their
/// contents again if something else replaces them in between. They answer a
/// message only after the last step.
pub fn wait_for_copy_completion() {
    if let Ok(owner) = unsafe { GetClipboardOwner() } {
        unsafe {
            SendMessageTimeoutW(
                owner,
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_NORMAL,
                MAXIMUM_COPY_COMPLETION_WAIT_MS,
                None,
            );
        }
    }
}

/// Whether the application has copied a line although nothing is selected.
pub fn is_line_copied_without_selection() -> bool {
    unsafe {
        let format = RegisterClipboardFormatW(LINE_COPIED_WITHOUT_SELECTION_FORMAT);
        IsClipboardFormatAvailable(format).is_ok()
    }
}

pub fn read_clipboard_unicode_text() -> Option<String> {
    let _clipboard_guard = ScopedClipboardGuard::try_open()?;
    let data_handle: HANDLE = unsafe { GetClipboardData(u32::from(CF_UNICODETEXT.0)).ok()? };
    if data_handle.is_invalid() {
        return None;
    }

    let global_handle = HGLOBAL(data_handle.0);
    let byte_capacity = unsafe { GlobalSize(global_handle) };
    if byte_capacity < size_of::<u16>() {
        return None;
    }

    let locked_memory = ScopedGlobalLock::try_lock(global_handle)?;
    let max_utf16_units = byte_capacity / size_of::<u16>();
    let utf16_slice =
        unsafe { std::slice::from_raw_parts(locked_memory.pointer.cast::<u16>(), max_utf16_units) };
    let terminator_index = utf16_slice
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(utf16_slice.len());

    Some(String::from_utf16_lossy(&utf16_slice[..terminator_index]))
}

pub fn write_clipboard_unicode_text(text: &str) -> bool {
    ScopedClipboardGuard::try_open()
        .is_some_and(|clipboard_guard| replace_open_clipboard_text(&clipboard_guard, text))
}

/// Keeps contents that are newer than `sequence_number`. Nothing can change them
/// between the check and the change, because the clipboard is open.
pub fn write_clipboard_unicode_text_unless_changed(text: &str, sequence_number: u32) -> bool {
    ScopedClipboardGuard::try_open().is_some_and(|clipboard_guard| {
        current_clipboard_sequence_number() == sequence_number
            && replace_open_clipboard_text(&clipboard_guard, text)
    })
}

fn replace_open_clipboard_text(clipboard_guard: &ScopedClipboardGuard, text: &str) -> bool {
    clipboard_guard.empty().is_ok()
        && place_bytes_on_open_clipboard(
            u32::from(CF_UNICODETEXT.0),
            &encode_clipboard_text(text),
        )
}

/// The memory layout of `CF_UNICODETEXT`.
pub fn encode_clipboard_text(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_ne_bytes)
        .collect()
}

/// Requires the clipboard to be open. Windows owns the memory on success.
pub fn place_bytes_on_open_clipboard(format: u32, bytes: &[u8]) -> bool {
    let Ok(allocated_memory) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) }) else {
        return false;
    };

    {
        let Some(locked_memory) = ScopedGlobalLock::try_lock(allocated_memory) else {
            unsafe {
                let _ = GlobalFree(Some(allocated_memory));
            }
            return false;
        };
        unsafe {
            copy_nonoverlapping(
                bytes.as_ptr(),
                locked_memory.pointer.cast::<u8>(),
                bytes.len(),
            );
        }
    }

    let transfer_handle = HANDLE(allocated_memory.0);
    if unsafe { SetClipboardData(format, Some(transfer_handle)) }.is_err() {
        unsafe {
            let _ = GlobalFree(Some(allocated_memory));
        }
        return false;
    }

    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FormatBackupPolicy {
    /// Plain memory block that can be copied and put back.
    Restorable,
    /// Skipped: Windows or the target app can work from the other formats.
    Redundant,
    /// Would be lost, so the clipboard must not be touched at all.
    Irreplaceable,
}

fn backup_policy_for_format(format: u32, format_name: &str) -> FormatBackupPolicy {
    let matches_any = |candidates: &[CLIPBOARD_FORMAT]| {
        candidates.iter().any(|candidate| u32::from(candidate.0) == format)
    };
    let has_name = |names: &[&str]| names.iter().any(|name| name.eq_ignore_ascii_case(format_name));

    if matches_any(&[CF_OWNERDISPLAY]) || has_name(VIRTUAL_FILE_FORMAT_NAMES) {
        FormatBackupPolicy::Irreplaceable
    } else if matches_any(&[CF_BITMAP, CF_PALETTE, CF_METAFILEPICT, CF_ENHMETAFILE])
        || OWNER_BOUND_FORMAT_RANGES.iter().any(|range| range.contains(&format))
        || has_name(OLE_LINK_FORMAT_NAMES)
    {
        FormatBackupPolicy::Redundant
    } else {
        FormatBackupPolicy::Restorable
    }
}

/// Copy of everything on the clipboard, so it can be put back after Wisp
/// borrows the clipboard to read a selection.
pub struct ClipboardSnapshot {
    entries: Vec<(u32, Vec<u8>)>,
}

impl ClipboardSnapshot {
    /// Returns `None` when the contents cannot be backed up faithfully.
    pub fn capture() -> Option<Self> {
        let _clipboard_guard = ScopedClipboardGuard::try_open()?;

        let mut available_formats: Vec<(u32, String)> = Vec::new();
        let mut format = unsafe { EnumClipboardFormats(0) };
        while format != 0 {
            available_formats.push((format, query_clipboard_format_name(format)));
            format = unsafe { EnumClipboardFormats(format) };
        }

        let contains_real_files = available_formats
            .iter()
            .any(|(format, _)| *format == u32::from(CF_HDROP.0));
        let bitmap_formats = [u32::from(CF_DIB.0), u32::from(CF_DIBV5.0)];

        let mut entries: Vec<(u32, Vec<u8>)> = Vec::new();
        let mut total_bytes = 0;
        for (format, format_name) in &available_formats {
            match backup_policy_for_format(*format, format_name) {
                FormatBackupPolicy::Irreplaceable if !contains_real_files => return None,
                FormatBackupPolicy::Irreplaceable | FormatBackupPolicy::Redundant => continue,
                FormatBackupPolicy::Restorable => {}
            }
            // The original bitmap format is listed first; Windows derives the other.
            if bitmap_formats.contains(format)
                && entries.iter().any(|(saved, _)| bitmap_formats.contains(saved))
            {
                continue;
            }
            if let Some(bytes) = read_open_clipboard_bytes(*format) {
                total_bytes += bytes.len();
                if total_bytes > MAXIMUM_CLIPBOARD_SNAPSHOT_BYTES {
                    return None;
                }
                entries.push((*format, bytes));
            }
        }

        let would_lose_everything = entries.is_empty() && !available_formats.is_empty();
        (!would_lose_everything).then_some(Self { entries })
    }

    pub fn of_text(text: &str) -> Self {
        Self {
            entries: vec![(u32::from(CF_UNICODETEXT.0), encode_clipboard_text(text))],
        }
    }

    pub fn restore(&self) {
        let clipboard_guard =
            ScopedClipboardGuard::try_open_with_attempts(None, CLIPBOARD_RESTORE_MAX_ATTEMPTS);
        let Some(clipboard_guard) = clipboard_guard else {
            return;
        };
        if clipboard_guard.empty().is_err() {
            return;
        }
        for (format, bytes) in &self.entries {
            place_bytes_on_open_clipboard(*format, bytes);
        }
    }
}

/// Built-in formats have no name and yield an empty string.
fn query_clipboard_format_name(format: u32) -> String {
    let mut buffer = [0u16; MAXIMUM_FORMAT_NAME_LENGTH];
    let copied_length = unsafe { GetClipboardFormatNameW(format, &mut buffer) };
    String::from_utf16_lossy(&buffer[..copied_length.max(0) as usize])
}

/// Requires the clipboard to be open.
fn read_open_clipboard_bytes(format: u32) -> Option<Vec<u8>> {
    let data_handle = unsafe { GetClipboardData(format) }.ok()?;
    let global_handle = HGLOBAL(data_handle.0);
    let byte_length = unsafe { GlobalSize(global_handle) };
    if byte_length == 0 {
        return None;
    }
    let locked_memory = ScopedGlobalLock::try_lock(global_handle)?;
    let bytes =
        unsafe { std::slice::from_raw_parts(locked_memory.pointer.cast::<u8>(), byte_length) };
    Some(bytes.to_vec())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditingShortcut {
    /// `Ctrl+C`
    Copy,
    /// `Ctrl+Insert`
    CopyWithoutInterrupt,
    /// `Ctrl+X`
    Cut,
    /// `Ctrl+V`
    Paste,
}

impl EditingShortcut {
    pub fn copy_for_window_class(class_name: &str) -> Self {
        if class_name.eq_ignore_ascii_case(CHROMIUM_WINDOW_CLASS) {
            Self::CopyWithoutInterrupt
        } else {
            Self::Copy
        }
    }

    fn key_and_flags(self) -> (VIRTUAL_KEY, KEYBD_EVENT_FLAGS) {
        match self {
            Self::Copy => (VIRTUAL_KEY_C, KEYBD_EVENT_FLAGS(0)),
            Self::Cut => (VIRTUAL_KEY_X, KEYBD_EVENT_FLAGS(0)),
            Self::Paste => (VIRTUAL_KEY_V, KEYBD_EVENT_FLAGS(0)),
            // Without the extended flag this would be numeric keypad 0.
            Self::CopyWithoutInterrupt => (VK_INSERT, KEYEVENTF_EXTENDEDKEY),
        }
    }
}

pub fn are_interfering_modifiers_pressed() -> bool {
    let interfering_keys = [VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN];
    interfering_keys.into_iter().any(|virtual_key| {
        let state = unsafe { GetAsyncKeyState(i32::from(virtual_key.0)) } as u16;
        (state & KEY_PRESSED_HIGH_BIT_MASK) != 0
    })
}

pub fn send_editing_shortcut(shortcut: EditingShortcut) -> bool {
    if are_interfering_modifiers_pressed() {
        thread::sleep(Duration::from_millis(INPUT_MODIFIER_SETTLE_DELAY_MS));
        if are_interfering_modifiers_pressed() {
            return false;
        }
    }

    let build_key_event = |(virtual_key, base_flags): (VIRTUAL_KEY, KEYBD_EVENT_FLAGS),
                           is_key_up: bool|
     -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: virtual_key,
                    wScan: 0,
                    dwFlags: if is_key_up {
                        base_flags | KEYEVENTF_KEYUP
                    } else {
                        base_flags
                    },
                    time: 0,
                    dwExtraInfo: OWN_INPUT_MARKER,
                },
            },
        }
    };

    let control_key = (VK_CONTROL, KEYBD_EVENT_FLAGS(0));
    let editing_key = shortcut.key_and_flags();
    let events = [
        build_key_event(control_key, false),
        build_key_event(editing_key, false),
        build_key_event(editing_key, true),
        build_key_event(control_key, true),
    ];

    let sent_count = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
    sent_count == events.len() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_images_and_files_are_backed_up() {
        for format in [CF_UNICODETEXT, CF_DIB, CF_DIBV5, CF_HDROP] {
            assert_eq!(
                backup_policy_for_format(u32::from(format.0), ""),
                FormatBackupPolicy::Restorable
            );
        }
        assert_eq!(backup_policy_for_format(0xC0A1, "HTML Format"), FormatBackupPolicy::Restorable);
        assert_eq!(backup_policy_for_format(0xC0A2, "PNG"), FormatBackupPolicy::Restorable);
    }

    #[test]
    fn contents_that_cannot_be_copied_block_the_clipboard_fallback() {
        assert_eq!(
            backup_policy_for_format(0xC0A3, "FileGroupDescriptorW"),
            FormatBackupPolicy::Irreplaceable
        );
        assert_eq!(
            backup_policy_for_format(u32::from(CF_OWNERDISPLAY.0), ""),
            FormatBackupPolicy::Irreplaceable
        );
    }

    #[test]
    fn gdi_handles_are_never_treated_as_plain_memory() {
        for format in [CF_BITMAP, CF_PALETTE, CF_METAFILEPICT, CF_ENHMETAFILE] {
            assert_eq!(
                backup_policy_for_format(u32::from(format.0), ""),
                FormatBackupPolicy::Redundant
            );
        }
        assert_eq!(backup_policy_for_format(0x0300, ""), FormatBackupPolicy::Redundant);
    }

    #[test]
    fn chromium_apps_receive_the_shortcut_that_cannot_interrupt_a_terminal() {
        assert_eq!(
            EditingShortcut::copy_for_window_class("Chrome_WidgetWin_1"),
            EditingShortcut::CopyWithoutInterrupt
        );
        assert_eq!(
            EditingShortcut::copy_for_window_class("Notepad"),
            EditingShortcut::Copy
        );
    }

    /// Overwrites the real clipboard, so it only runs on request:
    /// `cargo test -- --ignored`
    #[test]
    #[ignore = "uses the real system clipboard"]
    fn snapshot_restores_image_and_text_after_the_clipboard_is_overwritten() {
        let user_contents = ClipboardSnapshot::capture().expect("clipboard can be backed up");

        let sample = ClipboardSnapshot {
            entries: vec![
                (u32::from(CF_UNICODETEXT.0), b"o\0l\0d\0\0\0".to_vec()),
                (u32::from(CF_DIB.0), vec![40, 0, 0, 0, 1, 2, 3, 4]),
            ],
        };
        sample.restore();
        let before = ClipboardSnapshot::capture().expect("sample can be backed up");
        assert!(write_clipboard_unicode_text("captured selection"));
        before.restore();
        let after = ClipboardSnapshot::capture().expect("restored sample can be read");
        let restored_text = read_clipboard_unicode_text();
        user_contents.restore();

        assert_eq!(restored_text.as_deref(), Some("old"));
        let image = after.entries.iter().find(|(format, _)| *format == u32::from(CF_DIB.0));
        assert!(image.is_some_and(|(_, bytes)| bytes.starts_with(&[40, 0, 0, 0, 1, 2, 3, 4])));
    }
}