//! Finds out which application owns a window and which ones are running.

use std::collections::BTreeMap;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR};

const MAXIMUM_PATH_UTF16_LENGTH: usize = 1024;
/// Hosts the frame of Microsoft Store apps, whose content runs in another process.
const STORE_APP_FRAME_HOST: &str = "ApplicationFrameHost.exe";

/// Executable names of the application under the window. A window embedded in
/// another application yields both.
pub fn executable_names_for_window(window: HWND) -> Vec<String> {
    let root_window = unsafe { GetAncestor(window, GA_ROOT) };
    let mut names: Vec<String> = [window, root_window]
        .into_iter()
        .filter_map(|window| executable_name_of_process(process_id_of_window(window)))
        .collect();
    names.dedup();
    names
}

pub fn is_own_window(window: HWND) -> bool {
    process_id_of_window(window) == unsafe { GetCurrentProcessId() }
}

/// Applications with a visible window, sorted by name without duplicates.
pub fn list_running_applications() -> Vec<String> {
    let mut windows: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_window), LPARAM(&raw mut windows as isize));
    }
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for window in windows {
        if is_application_window(window)
            && !is_own_window(window)
            && let Some(name) = application_name_of_top_level_window(window)
        {
            names.entry(name.to_lowercase()).or_insert(name);
        }
    }
    names.into_values().collect()
}

fn application_name_of_top_level_window(window: HWND) -> Option<String> {
    let name = executable_name_of_process(process_id_of_window(window))?;
    if name != STORE_APP_FRAME_HOST {
        return Some(name);
    }
    let mut children: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumChildWindows(
            Some(window),
            Some(collect_window),
            LPARAM(&raw mut children as isize),
        );
    }
    children
        .into_iter()
        .filter_map(|child| executable_name_of_process(process_id_of_window(child)))
        .find(|child_name| child_name != STORE_APP_FRAME_HOST)
}

fn is_application_window(window: HWND) -> bool {
    unsafe {
        let extended_style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        // Windows keeps suspended Store apps "visible" but cloaked.
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        IsWindowVisible(window).as_bool()
            && GetWindowTextLengthW(window) > 0
            && extended_style & WS_EX_TOOLWINDOW.0 == 0
            && cloaked == 0
    }
}

fn process_id_of_window(window: HWND) -> u32 {
    let mut process_id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    process_id
}

fn executable_name_of_process(process_id: u32) -> Option<String> {
    if process_id == 0 {
        return None;
    }
    let mut buffer = [0u16; MAXIMUM_PATH_UTF16_LENGTH];
    let mut length = buffer.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let query_result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        query_result.ok()?;
    }
    let full_path = String::from_utf16_lossy(&buffer[..length as usize]);
    let file_name = Path::new(&full_path).file_name()?;
    Some(file_name.to_string_lossy().into_owned())
}

unsafe extern "system" fn collect_window(window: HWND, lparam: LPARAM) -> BOOL {
    let windows = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    windows.push(window);
    BOOL(1)
}
