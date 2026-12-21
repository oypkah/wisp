//! Background thread that talks to other applications: it reads selections and
//! edits them. Requests run one at a time because both share the clipboard.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW};

use crate::constants::layout_metrics::PASTE_SETTLE_DELAY_MS;
use crate::constants::window_identifiers::WM_APP_SELECTION_READY;
use crate::domain::geometry::PhysicalPoint;
use crate::domain::selection_context::{SelectionContext, SelectionEditability};
use crate::platform::display_environment::resolve_copy_shortcut_target_class;
use crate::platform::system_clipboard::{
    ClipboardSnapshot, EditingShortcut, current_clipboard_sequence_number, send_editing_shortcut,
    write_clipboard_unicode_text,
};
use crate::selection::selection_reader::SelectionReader;

pub struct ExtractionRequest {
    pub source_window_handle: isize,
    pub cursor_point: PhysicalPoint,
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
    result_receiver: Receiver<ExtractedSelection>,
}

impl SelectionWorker {
    /// Posts `WM_APP_SELECTION_READY` to `notified_window` after each extraction.
    pub fn start(notified_window: HWND, selection_reader: Box<dyn SelectionReader>) -> Self {
        let (request_sender, request_receiver) = mpsc::channel();
        let (result_sender, result_receiver) = mpsc::channel();
        let notified_window_handle = notified_window.0 as isize;
        thread::spawn(move || {
            run_worker(
                notified_window_handle,
                selection_reader.as_ref(),
                &request_receiver,
                &result_sender,
            );
        });
        Self {
            request_sender,
            result_receiver,
        }
    }

    pub fn request_extraction(&self, request: ExtractionRequest) {
        let _ = self.request_sender.send(WorkerRequest::Extract(request));
    }

    pub fn request_edit(&self, edit: SelectionEdit, target_window_handle: isize) {
        let _ = self.request_sender.send(WorkerRequest::Edit {
            edit,
            target_window_handle,
        });
    }

    pub fn take_latest_result(&self) -> Option<ExtractedSelection> {
        self.result_receiver.try_iter().last()
    }
}

fn run_worker(
    notified_window_handle: isize,
    selection_reader: &dyn SelectionReader,
    request_receiver: &Receiver<WorkerRequest>,
    result_sender: &Sender<ExtractedSelection>,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    while let Ok(first_request) = request_receiver.recv() {
        let mut pending: Vec<WorkerRequest> = vec![first_request];
        pending.extend(request_receiver.try_iter());
        discard_superseded_extractions(&mut pending);

        for request in pending {
            match request {
                WorkerRequest::Extract(request) => {
                    if let Some(selection) = extract_selection(selection_reader, &request)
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
                } => apply_edit(edit, target_window_handle),
            }
        }
    }

    unsafe {
        CoUninitialize();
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
    request: &ExtractionRequest,
) -> Option<ExtractedSelection> {
    let source_window = HWND(request.source_window_handle as *mut _);
    let target_window_handle = foreground_window_handle();
    let captured = selection_reader.read_selection(source_window, request.cursor_point)?;

    // Terminals and Explorer never receive editing shortcuts.
    let editability = if resolve_copy_shortcut_target_class(source_window).is_some() {
        captured.editability
    } else {
        SelectionEditability::ReadOnly
    };
    let context = SelectionContext::try_new(captured.text, request.cursor_point)?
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
            is_target_active,
        ),
    }
}

/// If any step fails, the text is still on the clipboard for a manual paste.
fn replace_selection(text: &str, restores_clipboard: bool, is_target_active: bool) {
    let previous_contents = ClipboardSnapshot::capture();
    if !write_clipboard_unicode_text(text) || !is_target_active {
        return;
    }
    let own_sequence_number = current_clipboard_sequence_number();
    if !send_editing_shortcut(EditingShortcut::Paste) || !restores_clipboard {
        return;
    }

    thread::sleep(Duration::from_millis(PASTE_SETTLE_DELAY_MS));
    // A changed number means the user copied something new in the meantime.
    if current_clipboard_sequence_number() == own_sequence_number
        && let Some(previous_contents) = previous_contents
    {
        previous_contents.restore();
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

    fn extraction(x: i32) -> WorkerRequest {
        WorkerRequest::Extract(ExtractionRequest {
            source_window_handle: 0,
            cursor_point: PhysicalPoint::new(x, 0),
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
        assert!(matches!(&pending[1], WorkerRequest::Extract(request) if request.cursor_point.x == 2));
    }

    #[test]
    fn line_endings_become_windows_style_without_doubling() {
        assert_eq!(normalize_line_endings("a\rb\nc\r\nd"), "a\r\nb\r\nc\r\nd");
    }
}