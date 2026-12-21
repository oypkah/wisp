//! Native popup menu that returns the chosen entry.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, MF_CHECKED, MF_SEPARATOR, MF_STRING, TPM_LEFTALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TRACK_POPUP_MENU_FLAGS, TrackPopupMenu,
};
use windows::core::{HSTRING, PCWSTR};

use crate::domain::geometry::PhysicalPoint;

pub enum MenuEntry<'a> {
    Item(&'a str),
    /// One of several alternatives; the current one gets a check mark.
    Choice { text: &'a str, is_selected: bool },
    Separator,
}

/// Blocks until the menu closes and returns the index of the chosen entry.
pub fn show_popup_menu(
    owner_window: HWND,
    position: PhysicalPoint,
    vertical_alignment: TRACK_POPUP_MENU_FLAGS,
    entries: &[MenuEntry],
) -> Option<usize> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (index, entry) in entries.iter().enumerate() {
            let (text, flags) = match entry {
                MenuEntry::Item(text) | MenuEntry::Choice { text, is_selected: false } => {
                    (text, MF_STRING)
                }
                MenuEntry::Choice { text, is_selected: true } => (text, MF_STRING | MF_CHECKED),
                MenuEntry::Separator => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    continue;
                }
            };
            // A single ampersand would underline the next letter instead.
            let label = HSTRING::from(text.replace('&', "&&"));
            let _ = AppendMenuW(menu, flags, index + 1, &label);
        }
        let chosen = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | vertical_alignment | TPM_RETURNCMD | TPM_NONOTIFY,
            position.x,
            position.y,
            None,
            owner_window,
            None,
        );
        let _ = DestroyMenu(menu);
        usize::try_from(chosen.0).ok()?.checked_sub(1)
    }
}
