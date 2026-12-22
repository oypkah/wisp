//! A low-level mouse or keyboard hook on a thread of its own.
//!
//! Windows delivers every event of the device through the hook. Slow work on the
//! UI thread (launching a browser, drawing) would otherwise make the cursor
//! stutter or typing lag in every application.

use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, HOOKPROC, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, WINDOWS_HOOK_ID, WM_QUIT,
};
use windows::core::{Error, Result};

pub struct LowLevelHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl LowLevelHook {
    pub fn install(hook_kind: WINDOWS_HOOK_ID, procedure: HOOKPROC) -> Result<Self> {
        let (startup_sender, startup_receiver) = mpsc::channel::<Result<u32>>();
        let thread = thread::spawn(move || run_hook_thread(hook_kind, procedure, &startup_sender));
        let thread_id = startup_receiver
            .recv()
            .unwrap_or_else(|_| Err(Error::from_thread()))?;
        Ok(Self {
            thread_id,
            thread: Some(thread),
        })
    }
}

impl Drop for LowLevelHook {
    fn drop(&mut self) {
        let quit_request =
            unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if quit_request.is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

/// Installs the hook, reports the outcome once, then pumps messages (which is
/// how Windows invokes the hook) until `WM_QUIT` arrives.
fn run_hook_thread(
    hook_kind: WINDOWS_HOOK_ID,
    procedure: HOOKPROC,
    startup_sender: &mpsc::Sender<Result<u32>>,
) {
    unsafe {
        let mut message = MSG::default();
        // Creates this thread's message queue, so a quit request cannot be lost.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);

        let hook_handle = match SetWindowsHookExW(hook_kind, procedure, None, 0) {
            Ok(hook_handle) => hook_handle,
            Err(error) => {
                let _ = startup_sender.send(Err(error));
                return;
            }
        };
        let _ = startup_sender.send(Ok(GetCurrentThreadId()));

        while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
        let _ = UnhookWindowsHookEx(hook_handle);
    }
}
