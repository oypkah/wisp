#![cfg_attr(not(test), windows_subsystem = "windows")]

//! Wisp Composition Root and Win32 message pump.

mod actions;
mod application;
mod constants;
mod domain;
mod exchange_rates;
mod localization;
mod platform;
mod rendering;
mod screen_text;
mod selection;
mod settings;
mod update;
mod welcome;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MB_ICONERROR, MB_OK, MSG, MessageBoxW, TranslateMessage,
};
use windows::core::{HSTRING, Result};

use crate::actions::action_registry::ActionRegistry;
use crate::application::ApplicationController;
use crate::constants::window_identifiers::{
    OVERLAY_WINDOW_CLASS_NAME, OVERLAY_WINDOW_TITLE, SINGLE_INSTANCE_MUTEX_NAME,
};
use crate::platform::overlay_window::OverlayWindow;
use crate::platform::startup_registration::set_starts_with_windows;
use crate::platform::user_locale::resolve_ui_text;
use crate::selection::clipboard_fallback_reader::ClipboardFallbackReader;
use crate::selection::selection_reader::FallbackChainSelectionReader;
use crate::selection::ui_automation_reader::UiAutomationSelectionReader;
use crate::settings::settings_store::SettingsStore;
use crate::update::executable_replacement::{
    delete_previous_executable, wait_for_replaced_process,
};

struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    fn try_acquire() -> Option<Self> {
        unsafe {
            let mutex_handle = CreateMutexW(None, true, SINGLE_INSTANCE_MUTEX_NAME).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(mutex_handle);
                None
            } else {
                Some(Self(mutex_handle))
            }
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct ApartmentComGuard;

impl ApartmentComGuard {
    fn initialize() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        Self
    }
}

impl Drop for ApartmentComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    wait_for_replaced_process();
    let Some(_instance_guard) = SingleInstanceGuard::try_acquire() else {
        OverlayWindow::open_settings_of_running_instance();
        return;
    };
    delete_previous_executable();

    let _com_guard = ApartmentComGuard::initialize();

    let settings_store = SettingsStore::load_for_current_user();
    let text = resolve_ui_text(settings_store.current().language);
    let should_enable_startup = settings_store.claim_startup_default();

    if let Err(startup_error) = start_application(settings_store) {
        let failure_message = text.startup_failure_message;
        let message = HSTRING::from(format!("{failure_message}\n\n{startup_error}"));
        unsafe {
            MessageBoxW(None, &message, OVERLAY_WINDOW_TITLE, MB_OK | MB_ICONERROR);
        }
        return;
    }

    if should_enable_startup {
        set_starts_with_windows(true);
    }

    run_message_loop();
}

fn start_application(settings_store: SettingsStore) -> Result<()> {
    let overlay_window = OverlayWindow::create(OVERLAY_WINDOW_CLASS_NAME)?;

    let selection_reader = FallbackChainSelectionReader::new(vec![
        Box::new(UiAutomationSelectionReader::new()),
        Box::new(ClipboardFallbackReader::new()),
    ]);
    let action_registry = ActionRegistry::with_default_actions();

    let controller = ApplicationController::initialize(
        overlay_window.handle(),
        Box::new(selection_reader),
        action_registry,
        settings_store,
    )?;

    OverlayWindow::attach_message_handler(overlay_window.handle(), Box::new(controller));
    Ok(())
}

fn run_message_loop() {
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn compiled_resources_carry_the_package_version() {
        let version: Vec<u8> = concat!("ProductVersion\0", env!("CARGO_PKG_VERSION"), "\0")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let resources = include_bytes!("../assets/wisp.res");
        assert!(
            resources.windows(version.len()).any(|bytes| bytes == version),
            "set the version in assets/wisp.rc and recompile it"
        );
    }
}
