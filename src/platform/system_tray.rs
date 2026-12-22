//! System tray (notification area) icon and context menu with RAII cleanup.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HICON, PostMessageW, RegisterWindowMessageW, SetForegroundWindow,
    TPM_BOTTOMALIGN, WM_NULL,
};
use windows::core::Result;

use crate::constants::window_identifiers::{
    TASKBAR_CREATED_MESSAGE_NAME, TRAY_ICON_IDENTIFIER, WM_APP_TRAY_ICON_EVENT,
};
use crate::domain::geometry::PhysicalPoint;
use crate::domain::keyboard_shortcut::KeyboardShortcut;
use crate::localization::ui_text::{UiText, insert_version};
use crate::platform::application_icon::load_application_icon;
use crate::platform::popup_menu::{MenuEntry, show_popup_menu};
use crate::update::release::ReleaseVersion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayMenuCommand {
    InstallUpdate,
    ReadScreenText,
    OpenSettings,
    TogglePause,
    QuitApplication,
}
pub struct SystemTrayIcon {
    owner_window: HWND,
    icon_handle: HICON,
    taskbar_created_message: u32,
}

impl SystemTrayIcon {
    pub fn create(owner_window: HWND, text: &UiText) -> Result<Self> {
        unsafe {
            let tray_icon = Self {
                owner_window,
                icon_handle: load_application_icon(false)?,
                taskbar_created_message: RegisterWindowMessageW(TASKBAR_CREATED_MESSAGE_NAME),
            };
            tray_icon.add_to_taskbar(false, text);
            Ok(tray_icon)
        }
    }

    /// `true` for the broadcast Explorer sends after it restarts, at which
    /// point every tray icon is gone and has to be added again.
    pub fn is_taskbar_created_message(&self, message_id: u32) -> bool {
        self.taskbar_created_message != 0 && message_id == self.taskbar_created_message
    }

    pub fn add_to_taskbar(&self, is_paused: bool, text: &UiText) {
        let mut icon_data = Self::base_icon_data(self.owner_window);
        icon_data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        icon_data.uCallbackMessage = WM_APP_TRAY_ICON_EVENT;
        icon_data.hIcon = self.icon_handle;
        Self::write_tooltip(&mut icon_data.szTip, Self::tooltip_text(is_paused, text));
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &icon_data);
        }
    }

    const fn tooltip_text(is_paused: bool, text: &UiText) -> &'static str {
        if is_paused {
            text.tray_tooltip_paused
        } else {
            text.tray_tooltip_active
        }
    }

    pub fn update_tooltip(&self, is_paused: bool, text: &UiText) {
        let mut icon_data = Self::base_icon_data(self.owner_window);
        icon_data.uFlags = NIF_TIP;
        Self::write_tooltip(&mut icon_data.szTip, Self::tooltip_text(is_paused, text));
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &icon_data);
        }
    }

    pub fn show_context_menu(
        &self,
        is_paused: bool,
        screen_text_shortcut: KeyboardShortcut,
        available_update: Option<ReleaseVersion>,
        text: &UiText,
    ) -> Option<TrayMenuCommand> {
        // Menus align what follows a tab to the right.
        let read_label = format!("{}\t{screen_text_shortcut}", text.label_read_screen_text);
        let toggle_label = if is_paused {
            text.tray_menu_resume
        } else {
            text.tray_menu_pause
        };
        let update_label =
            available_update.map(|version| insert_version(text.tray_menu_update, version));
        let update_entries = update_label.iter().flat_map(|label| {
            [
                (MenuEntry::Item(label), Some(TrayMenuCommand::InstallUpdate)),
                (MenuEntry::Separator, None),
            ]
        });
        let fixed_entries = [
            (MenuEntry::Item(&read_label), Some(TrayMenuCommand::ReadScreenText)),
            (MenuEntry::Separator, None),
            (MenuEntry::Item(text.label_settings), Some(TrayMenuCommand::OpenSettings)),
            (MenuEntry::Item(toggle_label), Some(TrayMenuCommand::TogglePause)),
            (MenuEntry::Separator, None),
            (MenuEntry::Item(text.tray_menu_quit), Some(TrayMenuCommand::QuitApplication)),
        ];
        let (entries, commands): (Vec<MenuEntry>, Vec<Option<TrayMenuCommand>>) =
            update_entries.chain(fixed_entries).unzip();

        let mut cursor_point = POINT::default();
        let chosen = unsafe {
            let _ = GetCursorPos(&mut cursor_point);
            // Windows requires the owner window in the foreground, so that
            // clicking elsewhere closes the menu.
            let _ = SetForegroundWindow(self.owner_window);
            let position = PhysicalPoint::new(cursor_point.x, cursor_point.y);
            let chosen = show_popup_menu(self.owner_window, position, TPM_BOTTOMALIGN, &entries);
            let _ = PostMessageW(Some(self.owner_window), WM_NULL, WPARAM(0), LPARAM(0));
            chosen
        };
        commands[chosen?]
    }
    fn base_icon_data(owner_window: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: owner_window,
            uID: TRAY_ICON_IDENTIFIER,
            ..Default::default()
        }
    }

    fn write_tooltip(target_buffer: &mut [u16; 128], text: &str) {
        target_buffer.fill(0);
        let max_characters = target_buffer.len() - 1;
        for (slot, code_unit) in target_buffer
            .iter_mut()
            .take(max_characters)
            .zip(text.encode_utf16())
        {
            *slot = code_unit;
        }
    }
}

impl Drop for SystemTrayIcon {
    fn drop(&mut self) {
        let icon_data = Self::base_icon_data(self.owner_window);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data);
        }
    }
}
