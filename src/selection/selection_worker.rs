//! Background thread that talks to other applications: it reads selections and
//! edits them. Requests run one at a time because both share the clipboard.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW};

use crate::constants::window_identifiers::WM_APP_SELECTION_READY;
use crate::domain::selection_context::{SelectionContext, SelectionEditability};
use crate::platform::deferred_clipboard_text::DeferredClipboardText;
use crate::platform::display_environment::{
    query_keyboard_anchor, resolve_copy_shortcut_target_class,
};
use crate::platform::keyboard_selection_detector::KeyboardSelectionDetector;
use crate::platform::system_clipboard::{
    ClipboardSnapshot, EditingShortcut, send_editing_shortcut, write_clipboard_unicode_text,
};
use crate::platform::wake_signal::WakeSignal;
use crate::selection::selection_reader::{SelectionGesture, SelectionReader};
use crate::selection::stale_selection_filter::StaleSelectionFilter;

pub struct ExtractionRequest {
    pub source_window_handle: isize,
    pub gesture: SelectionGesture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionEdit {
    Cut,
    Paste,
    Replace {
        text: String,
        /// Off when the application may ignore the paste: the result then stays
        /// on the clipboard so it is not lost.
        restores_clipboard: bool,
    },
}

enum WorkerRequest {
    Extract(ExtractionRequest),
    Edit {
        edit: SelectionEdit,
        target_window_handle: isize,
    },
}

pub struct ExtractedSelection {
    pub context: SelectionContext,
    /// The window that was active while the text was read; edits go only there.
    pub target_window_handle: isize,
}

pub struct SelectionWorker {
    request_sender: Sender<WorkerRequest>,
    /// Set after each request, for a worker that still waits for an application.
    request_signal: WakeSignal,
    result_receiver: Receiver<ExtractedSelection>,
}

impl SelectionWorker {
    /// Posts `WM_APP_SELECTION_READY` to `notified_window` after each extraction.
    pub fn start(notified_window: HWND, selection_reader: Box<dyn SelectionReader>) -> Self {
        let (request_sender, request_receiver) = mpsc::channel();
        let (result_sender, result_receiver) = mpsc::channel();
        let request_signal = WakeSignal::new();
        let notified_window_handle = notified_window.0 as isize;
        thread::spawn(move || {
            run_worker(
                notified_window_handle,
                selection_reader.as_ref(),
                &request_receiver,
                request_signal,
                &result_sender,
            );
        });
        Self {
            request_sender,
            request_signal,
            result_receiver,
        }
    }

    pub fn request_extraction(&self, request: ExtractionRequest) {
        self.send(WorkerRequest::Extract(request));
    }

    pub fn request_edit(&self, edit: SelectionEdit, target_window_handle: isize) {
        self.send(WorkerRequest::Edit {
            edit,
            target_window_handle,
        });
    }

    fn send(&self, request: WorkerRequest) {
        let _ = self.request_sender.send(request);
        self.request_signal.set();
    }

    pub fn take_latest_result(&self) -> Option<ExtractedSelection> {
        self.result_receiver.try_iter().last()
    }
}

fn run_worker(
    notified_window_handle: isize,
    selection_reader: &dyn SelectionReader,
    request_receiver: &Receiver<WorkerRequest>,
    request_signal: WakeSignal,
    result_sender: &Sender<ExtractedSelection>,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let mut stale_selection_filter = StaleSelectionFilter::default();
    while let Some(first_request) =
        wait_for_request(selection_reader, request_receiver, request_signal)
    {
        let mut pending: Vec<WorkerRequest> = vec![first_request];
        pending.extend(request_receiver.try_iter());
        discard_superseded_extractions(&mut pending);

        for request in pending {
            match request {
                WorkerRequest::Extract(request) => {
                    let selection =
                        extract_selection(selection_reader, &mut stale_selection_filter, &request);
                    if let Some(selection) = selection
                        && result_sender.send(selection).is_ok()
                    {
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(notified_window_handle as *mut _)),
                                WM_APP_SELECTION_READY,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
                WorkerRequest::Edit {
                    edit,
                    target_window_handle,
                } => {
                    selection_reader.stop_waiting_for_late_answer();
                    apply_edit(edit, target_window_handle);
                }
            }
        }
    }

    unsafe {
        CoUninitialize();
    }
}

/// Returns `None` when Wisp ends.
fn wait_for_request(
    selection_reader: &dyn SelectionReader,
    request_receiver: &Receiver<WorkerRequest>,
    request_signal: WakeSignal,
) -> Option<WorkerRequest> {
    loop {
        match request_receiver.try_recv() {
            Ok(request) => return Some(request),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        // The signal can also belong to a request that has already been handled.
        if !selection_reader.wait_for_late_answer(request_signal) {
            return request_receiver.recv().ok();
        }
    }
}

/// Only the newest gesture matters, but an edit the user clicked must never be dropped.
fn discard_superseded_extractions(pending: &mut Vec<WorkerRequest>) {
    let is_extraction = |request: &WorkerRequest| matches!(request, WorkerRequest::Extract(_));
    let newest_extraction = pending.iter().rposition(is_extraction);
    let mut index = 0;
    pending.retain(|request| {
        let is_kept = !is_extraction(request) || Some(index) == newest_extraction;
        index += 1;
        is_kept
    });
}

fn extract_selection(
    selection_reader: &dyn SelectionReader,
    stale_selection_filter: &mut StaleSelectionFilter,
    request: &ExtractionRequest,
) -> Option<ExtractedSelection> {
    let source_window = HWND(request.source_window_handle as *mut _);
    let target_window_handle = foreground_window_handle();
    let captured = selection_reader.read_selection(source_window, request.gesture)?;
    if request.gesture == SelectionGesture::SelectionKeys
        && !KeyboardSelectionDetector::is_selection_current()
    {
        return None;
    }
    let anchor_point = match request.gesture {
        SelectionGesture::Mouse { start_point, cursor_point } => {
            let gesture_points = [start_point, cursor_point];
            if stale_selection_filter.is_stale(target_window_handle, &captured, gesture_points) {
                return None;
            }
            cursor_point
        }
        SelectionGesture::Shortcut | SelectionGesture::SelectionKeys => {
            stale_selection_filter.remember(target_window_handle, &captured);
            query_keyboard_anchor(source_window, captured.visible_areas.as_deref())
        }
    };

    // Terminals and Explorer never receive editing shortcuts.
    let editability = if resolve_copy_shortcut_target_class(source_window).is_some() {
        captured.editability
    } else {
        SelectionEditability::ReadOnly
    };
    let context = SelectionContext::try_new(captured.text, anchor_point)?
        .with_editability(editability);
    Some(ExtractedSelection {
        context,
        target_window_handle,
    })
}

fn foreground_window_handle() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

fn apply_edit(edit: SelectionEdit, target_window_handle: isize) {
    let is_target_active = foreground_window_handle() == target_window_handle;
    match edit {
        SelectionEdit::Cut if is_target_active => {
            send_editing_shortcut(EditingShortcut::Cut);
        }
        SelectionEdit::Paste if is_target_active => {
            send_editing_shortcut(EditingShortcut::Paste);
        }
        SelectionEdit::Cut | SelectionEdit::Paste => {}
        SelectionEdit::Replace {
            text,
            restores_clipboard,
        } => replace_selection(
            &normalize_line_endings(&text),
            restores_clipboard,
            is_target_active.then_some(HWND(target_window_handle as *mut _)),
        ),
    }
}

/// `active_target` is `None` when the user has switched to another window. Unless
/// the paste succeeds, the text stays on the clipboard for a manual paste.
fn replace_selection(text: &str, restores_clipboard: bool, active_target: Option<HWND>) {
    let previous_contents = restores_clipboard.then(ClipboardSnapshot::capture).flatten();
    if let Some(target_window) = active_target
        && let Some(previous_contents) = previous_contents
    {
        if let Some(lent_text) = DeferredClipboardText::lend(text, target_window)
            && send_editing_shortcut(EditingShortcut::Paste)
            && lent_text.wait_until_pasted()
        {
            previous_contents.restore();
        }
    } else if write_clipboard_unicode_text(text) && active_target.is_some() {
        send_editing_shortcut(EditingShortcut::Paste);
    }
}

/// UI Automation reports line breaks as `\r` or `\n`; Windows applications paste `\r\n`.
fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;

    fn gesture_at(x: i32) -> SelectionGesture {
        let point = PhysicalPoint::new(x, 0);
        SelectionGesture::Mouse { start_point: point, cursor_point: point }
    }

    fn extraction(x: i32) -> WorkerRequest {
        WorkerRequest::Extract(ExtractionRequest {
            source_window_handle: 0,
            gesture: gesture_at(x),
        })
    }

    #[test]
    fn newer_gestures_replace_older_ones_but_edits_always_run() {
        let mut pending = vec![
            extraction(1),
            WorkerRequest::Edit {
                edit: SelectionEdit::Cut,
                target_window_handle: 0,
            },
            extraction(2),
        ];
        discard_superseded_extractions(&mut pending);
        assert_eq!(pending.len(), 2);
        assert!(matches!(pending[0], WorkerRequest::Edit { .. }));
        assert!(matches!(&pending[1], WorkerRequest::Extract(request) if request.gesture == gesture_at(2)));
    }

    #[test]
    fn line_endings_become_windows_style_without_doubling() {
        assert_eq!(normalize_line_endings("a\rb\nc\r\nd"), "a\r\nb\r\nc\r\nd");
    }
}