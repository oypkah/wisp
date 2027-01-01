//! Background thread that talks to other applications: it reads selections and
//! edits them. Requests run one at a time because both share the clipboard.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW};

use crate::constants::layout_metrics::{
    CLICK_CLOCK_STEP_MS, MINIMUM_DRAG_DISTANCE_PHYSICAL_PX, SELECTION_RETRY_DELAYS_MS,
    SELECTION_SETTLE_DELAY_MS, SELECTION_SETTLE_MAX_ATTEMPTS, WINDOW_ACTIVATION_MAX_ATTEMPTS,
    WINDOW_ACTIVATION_POLL_INTERVAL_MS,
};
use crate::constants::window_identifiers::WM_APP_SELECTION_READY;
use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::domain::selection_context::{SelectionContext, SelectionEditability};
use crate::platform::deferred_clipboard_text::DeferredClipboardText;
use crate::platform::display_environment::{
    accepts_editing_shortcuts, has_text_cursor, query_keyboard_anchor,
    resolve_copy_shortcut_target_class, window_at,
};
use crate::platform::keyboard_selection_detector::KeyboardSelectionDetector;
use crate::platform::mouse_input::{click_at, double_click_time};
use crate::platform::mouse_selection_detector::MouseSelectionDetector;
use crate::platform::paste_button_press::PasteButtonPress;
use crate::platform::system_clipboard::{
    ClipboardSnapshot, EditingShortcut, send_editing_shortcut, write_clipboard_unicode_text,
};
use crate::platform::wake_signal::WakeSignal;
use crate::selection::pending_copy::PendingCopySlot;
use crate::selection::selection_reader::{CapturedSelection, SelectionGesture, SelectionReader};
use crate::selection::stale_selection_filter::StaleSelectionFilter;
use crate::selection::ui_automation_reader::UiAutomationSelectionReader;

pub struct ExtractionRequest {
    pub source_window_handle: isize,
    pub gesture: SelectionGesture,
    /// Whether the text goes to the clipboard as soon as it has been read.
    pub copies_text: bool,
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
    /// Decides about the press that `PasteButtonPress` holds back.
    PasteAtMouse,
    DecidePendingCopy {
        is_copy_wanted: bool,
    },
}

pub struct ExtractedSelection {
    pub context: SelectionContext,
    /// The window that was active while the text was read; edits go only there.
    pub target_window_handle: isize,
    /// Where the text is, if it is copied only when it is clear that the user does not
    /// replace it.
    pub pending_copy_areas: Option<Vec<PhysicalRect>>,
}

pub struct SelectionWorker {
    request_sender: Sender<WorkerRequest>,
    /// Set after each request, for a worker that still waits for an application.
    request_signal: WakeSignal,
    is_busy: Arc<AtomicBool>,
    result_receiver: Receiver<ExtractedSelection>,
}

impl SelectionWorker {
    /// Posts `WM_APP_SELECTION_READY` to `notified_window` after each extraction.
    pub fn start(notified_window: HWND, selection_reader: Box<dyn SelectionReader>) -> Self {
        let (request_sender, request_receiver) = mpsc::channel();
        let (result_sender, result_receiver) = mpsc::channel();
        let request_signal = WakeSignal::new();
        let is_busy = Arc::new(AtomicBool::new(false));
        let is_worker_busy = Arc::clone(&is_busy);
        let notified_window_handle = notified_window.0 as isize;
        thread::spawn(move || {
            run_worker(
                notified_window_handle,
                selection_reader.as_ref(),
                &request_receiver,
                request_signal,
                &is_worker_busy,
                &result_sender,
            );
        });
        Self {
            request_sender,
            request_signal,
            is_busy,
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

    pub fn request_paste_at_mouse(&self) {
        self.send(WorkerRequest::PasteAtMouse);
    }

    /// Does nothing if no copy is pending.
    pub fn decide_pending_copy(&self, is_copy_wanted: bool) {
        self.send(WorkerRequest::DecidePendingCopy { is_copy_wanted });
    }

    /// Whether Wisp must not end now, because the worker may have changed the
    /// clipboard for a moment.
    pub fn is_busy(&self) -> bool {
        self.is_busy.load(Ordering::Acquire)
    }

    fn send(&self, request: WorkerRequest) {
        self.is_busy.store(true, Ordering::Release);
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
    is_busy: &AtomicBool,
    result_sender: &Sender<ExtractedSelection>,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let mut stale_selection_filter = StaleSelectionFilter::default();
    let mut pending_copy = PendingCopySlot::default();
    let mut pending: VecDeque<WorkerRequest> = VecDeque::new();
    while let Some(first_request) =
        wait_for_request(selection_reader, request_receiver, request_signal, is_busy)
    {
        pending.push_back(first_request);
        pending.extend(request_receiver.try_iter());
        discard_superseded_extractions(&mut pending);

        while let Some(request) = pending.pop_front() {
            match request {
                WorkerRequest::Extract(request) => {
                    let mut has_newer_request = || {
                        pending.extend(request_receiver.try_iter());
                        pending
                            .iter()
                            .any(|request| !matches!(request, WorkerRequest::DecidePendingCopy { .. }))
                    };
                    let selection = extract_selection(
                        selection_reader,
                        &mut stale_selection_filter,
                        &mut pending_copy,
                        &request,
                        &mut has_newer_request,
                    );
                    discard_superseded_extractions(&mut pending);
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
                    pending_copy.forget();
                    selection_reader.stop_waiting_for_late_answer();
                    apply_edit(edit, target_window_handle);
                }
                WorkerRequest::PasteAtMouse => {
                    selection_reader.stop_waiting_for_late_answer();
                    paste_at_mouse(&mut pending_copy);
                }
                WorkerRequest::DecidePendingCopy { is_copy_wanted: true } => {
                    carry_out_pending_copy(selection_reader, &mut pending_copy);
                }
                WorkerRequest::DecidePendingCopy { is_copy_wanted: false } => pending_copy.forget(),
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
    is_busy: &AtomicBool,
) -> Option<WorkerRequest> {
    loop {
        match request_receiver.try_recv() {
            Ok(request) => return Some(request),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        // The signal can also belong to a request that has already been handled.
        if !selection_reader.wait_for_late_answer(request_signal) {
            is_busy.store(false, Ordering::Release);
            let request = request_receiver.recv().ok();
            is_busy.store(true, Ordering::Release);
            return request;
        }
    }
}

/// Only the newest gesture matters, but an edit the user clicked must never be dropped.
fn discard_superseded_extractions(pending: &mut VecDeque<WorkerRequest>) {
    let is_extraction = |request: &WorkerRequest| matches!(request, WorkerRequest::Extract(_));
    let newest_extraction = pending.iter().rposition(is_extraction);
    let mut index = 0;
    pending.retain(|request| {
        let is_kept = !is_extraction(request) || Some(index) == newest_extraction;
        index += 1;
        is_kept
    });
}

/// A late answer could still replace the text with the contents from before.
fn carry_out_pending_copy(selection_reader: &dyn SelectionReader, pending_copy: &mut PendingCopySlot) {
    if let Some(text) = pending_copy.carry_out() {
        selection_reader.protect_copied_text(&text);
    }
}

/// An earlier selection is copied if there is no new one and none to come.
fn extract_selection(
    selection_reader: &dyn SelectionReader,
    stale_selection_filter: &mut StaleSelectionFilter,
    pending_copy: &mut PendingCopySlot,
    request: &ExtractionRequest,
    has_newer_request: &mut dyn FnMut() -> bool,
) -> Option<ExtractedSelection> {
    let is_earlier_copy_wanted = pending_copy.is_current();
    let selection =
        read_selection(selection_reader, stale_selection_filter, request, has_newer_request);
    if is_earlier_copy_wanted {
        pending_copy.renew();
    }
    let Some((context, visible_areas, target_window_handle)) = selection else {
        if !has_newer_request() {
            carry_out_pending_copy(selection_reader, pending_copy);
        }
        return None;
    };
    let assumed_area = request.gesture.touched_area().filter(|_| visible_areas.is_none());
    let text_areas = visible_areas.unwrap_or_else(|| assumed_area.into_iter().collect());
    let is_copy_pending = request.copies_text
        && context.editability() == SelectionEditability::Editable
        && !selection_reader.is_waiting_for_late_answer();
    // Here instead of on the UI thread, which could come between a simulated copy
    // and the restored clipboard of the next selection.
    let is_copied = if is_copy_pending {
        if !pending_copy.is_corrected_by(context.raw_text()) {
            carry_out_pending_copy(selection_reader, pending_copy);
        }
        pending_copy.begin(context.raw_text(), assumed_area);
        true
    } else if request.copies_text {
        pending_copy.forget();
        write_clipboard_unicode_text(context.raw_text())
    } else {
        false
    };
    if is_copied && !is_copy_pending {
        selection_reader.protect_copied_text(context.raw_text());
    }
    Some(ExtractedSelection {
        context: context.with_copied_state(is_copied),
        target_window_handle,
        pending_copy_areas: is_copy_pending.then_some(text_areas),
    })
}

/// Returns where the text is, if the application tells, and the window that was active as well.
fn read_selection(
    selection_reader: &dyn SelectionReader,
    stale_selection_filter: &mut StaleSelectionFilter,
    request: &ExtractionRequest,
    has_newer_request: &mut dyn FnMut() -> bool,
) -> Option<(SelectionContext, Option<Vec<PhysicalRect>>, isize)> {
    let source_window = HWND(request.source_window_handle as *mut _);
    let target_window_handle = foreground_window_handle();
    let (captured, anchor_point) = match request.gesture {
        SelectionGesture::Mouse { start_point, cursor_point, is_on_text } => {
            let gesture_points = [start_point, cursor_point];
            let read_new_selection = |can_simulate_copy| {
                let gesture = SelectionGesture::Mouse {
                    start_point,
                    cursor_point,
                    is_on_text: can_simulate_copy,
                };
                selection_reader.read_selection(source_window, gesture).filter(|captured| {
                    !stale_selection_filter.is_stale(target_window_handle, captured, gesture_points)
                })
            };
            let captured = read_until_new(is_on_text, read_new_selection, || {
                has_newer_request() || foreground_window_handle() != target_window_handle
            })?;
            (captured, cursor_point)
        }
        SelectionGesture::Shortcut | SelectionGesture::SelectionKeys => {
            let captured = selection_reader.read_selection(source_window, request.gesture)?;
            if request.gesture == SelectionGesture::SelectionKeys
                && !KeyboardSelectionDetector::is_selection_current()
            {
                return None;
            }
            stale_selection_filter.remember(target_window_handle, &captured);
            let anchor_point =
                query_keyboard_anchor(source_window, captured.visible_areas.as_deref());
            (captured, anchor_point)
        }
    };

    let editability = resolve_editability(captured.editability, source_window, request.gesture);
    let context = SelectionContext::try_new(captured.text, anchor_point)?;
    Some((context.with_editability(editability), captured.visible_areas, target_window_handle))
}

/// The reader of the text does not always learn whether it can be edited.
fn resolve_editability(
    reported: SelectionEditability,
    source_window: HWND,
    gesture: SelectionGesture,
) -> SelectionEditability {
    // Terminals and Explorer never receive editing shortcuts.
    if resolve_copy_shortcut_target_class(source_window).is_none() {
        return SelectionEditability::ReadOnly;
    }
    let editability = match reported {
        SelectionEditability::Unknown => {
            UiAutomationSelectionReader::query_selection_editability(gesture)
        }
        SelectionEditability::Editable | SelectionEditability::ReadOnly => reported,
    };
    if has_text_cursor(source_window) { editability } else { editability.without_text_cursor() }
}

/// Asks again after a moment if there is no selection or only the previous one, and
/// then until the selection no longer changes.
/// Applications are asked to copy only the first time, since those that can do so
/// carry it out after the selection.
fn read_until_new(
    can_simulate_copy: bool,
    mut read_new_selection: impl FnMut(bool) -> Option<CapturedSelection>,
    mut is_given_up: impl FnMut() -> bool,
) -> Option<CapturedSelection> {
    let mut captured = read_new_selection(can_simulate_copy);
    for delay_ms in SELECTION_RETRY_DELAYS_MS {
        if captured.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(delay_ms));
        if is_given_up() {
            return None;
        }
        captured = read_new_selection(false);
    }

    let mut captured = captured?;
    for _ in 0..SELECTION_SETTLE_MAX_ATTEMPTS {
        thread::sleep(Duration::from_millis(SELECTION_SETTLE_DELAY_MS));
        match read_new_selection(false) {
            Some(newer) if newer.text != captured.text => captured = newer,
            _ => break,
        }
    }
    Some(captured)
}

/// Replaces the selected text if the mouse points to it. Otherwise moves the text
/// cursor to the mouse and pastes there. Everywhere except in text fields, the
/// application gets the press after all.
fn paste_at_mouse(pending_copy: &mut PendingCopySlot) {
    let Some(point) = PasteButtonPress::undecided_point() else {
        return;
    };
    let window = window_at(point);
    if !accepts_editing_shortcuts(window) || !UiAutomationSelectionReader::is_text_field_at(point) {
        pending_copy.carry_out();
        PasteButtonPress::pass_on();
        return;
    }
    PasteButtonPress::keep();
    let is_selection_replaced = foreground_window_handle() == window.0 as isize
        && (UiAutomationSelectionReader::is_selection_at(point)
            || pending_copy.is_assumed_at(point));
    if is_selection_replaced {
        pending_copy.forget();
    } else {
        pending_copy.carry_out();
        // A click would also remove the selection.
        wait_until_click_stands_alone(point);
        if !click_at(point) || !wait_until_active(window) {
            return;
        }
    }
    send_editing_shortcut(EditingShortcut::Paste);
}

/// Together with an earlier click, this one would select a word, which the pasted
/// text would replace. The clock of Windows advances in steps, so it is asked again
/// after each wait. A click exactly at the end of the time still counts as the second.
fn wait_until_click_stands_alone(point: PhysicalPoint) {
    let previous_press = MouseSelectionDetector::latest_press();
    if point.max_axis_distance_to(previous_press.point) > MINIMUM_DRAG_DISTANCE_PHYSICAL_PX {
        return;
    }
    while let Some(remaining) = double_click_time().checked_sub(previous_press.elapsed()) {
        thread::sleep(remaining.max(Duration::from_millis(CLICK_CLOCK_STEP_MS)));
    }
}

fn wait_until_active(window: HWND) -> bool {
    let is_active = || foreground_window_handle() == window.0 as isize;
    for _ in 0..WINDOW_ACTIVATION_MAX_ATTEMPTS {
        if is_active() {
            return true;
        }
        thread::sleep(Duration::from_millis(WINDOW_ACTIVATION_POLL_INTERVAL_MS));
    }
    is_active()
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

    fn gesture_at(x: i32) -> SelectionGesture {
        let point = PhysicalPoint::new(x, 0);
        SelectionGesture::Mouse { start_point: point, cursor_point: point, is_on_text: true }
    }

    fn extraction(x: i32) -> WorkerRequest {
        WorkerRequest::Extract(ExtractionRequest {
            source_window_handle: 0,
            gesture: gesture_at(x),
            copies_text: false,
        })
    }

    #[test]
    fn newer_gestures_replace_older_ones_but_edits_always_run() {
        let mut pending = VecDeque::from([
            extraction(1),
            WorkerRequest::Edit {
                edit: SelectionEdit::Cut,
                target_window_handle: 0,
            },
            extraction(2),
        ]);
        discard_superseded_extractions(&mut pending);
        assert_eq!(pending.len(), 2);
        assert!(matches!(pending[0], WorkerRequest::Edit { .. }));
        assert!(matches!(&pending[1], WorkerRequest::Extract(request) if request.gesture == gesture_at(2)));
    }

    fn captured(text: &str) -> CapturedSelection {
        CapturedSelection {
            text: text.to_string(),
            editability: SelectionEditability::Unknown,
            visible_areas: None,
        }
    }

    #[test]
    fn a_selection_that_is_reported_late_is_read_again_without_another_copy() {
        let mut simulated_copies = Vec::new();
        let read_new_selection = |can_simulate_copy| {
            simulated_copies.push(can_simulate_copy);
            (simulated_copies.len() >= 3).then(|| captured("late"))
        };
        let selection = read_until_new(true, read_new_selection, || false);
        assert_eq!(selection, Some(captured("late")));
        assert_eq!(simulated_copies, [true, false, false, false]);
    }

    #[test]
    fn a_selection_is_read_until_it_is_complete() {
        let mut answers = ["delta33", "delta3333", "delta3333"].into_iter();
        let selection = read_until_new(true, |_| answers.next().map(captured), || false);
        assert_eq!(selection, Some(captured("delta3333")));
    }

    #[test]
    fn text_that_only_a_simulated_copy_can_read_is_kept() {
        let read_new_selection = |can_simulate_copy: bool| {
            can_simulate_copy.then(|| captured("copied"))
        };
        let selection = read_until_new(true, read_new_selection, || false);
        assert_eq!(selection, Some(captured("copied")));
    }

    #[test]
    fn a_newer_request_ends_the_wait_for_a_selection() {
        let mut attempts = 0;
        let read_new_selection = |_| {
            attempts += 1;
            None
        };
        assert_eq!(read_until_new(true, read_new_selection, || true), None);
        assert_eq!(attempts, 1);
    }

    #[test]
    fn line_endings_become_windows_style_without_doubling() {
        assert_eq!(normalize_line_endings("a\rb\nc\r\nd"), "a\r\nb\r\nc\r\nd");
    }
}