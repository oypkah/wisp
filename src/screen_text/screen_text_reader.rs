//! Recognizes the text of a framed region in the background.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::constants::window_identifiers::WM_APP_SCREEN_TEXT_READY;
use crate::domain::geometry::PhysicalPoint;
use crate::screen_text::region_selector::FramedRegion;
use crate::screen_text::text_recognizer::{RecognitionFailure, RecognitionImage, recognize_text};

pub struct RecognizedRegion {
    pub anchor_point: PhysicalPoint,
    pub text: Result<String, RecognitionFailure>,
}

pub struct ScreenTextReader {
    notified_window: HWND,
    result_sender: Sender<RecognizedRegion>,
    result_receiver: Receiver<RecognizedRegion>,
}

impl ScreenTextReader {
    pub fn new(notified_window: HWND) -> Self {
        let (result_sender, result_receiver) = mpsc::channel();
        Self {
            notified_window,
            result_sender,
            result_receiver,
        }
    }

    /// Posts `WM_APP_SCREEN_TEXT_READY` when done. The thread ends with the
    /// request, because this is used far less often than selecting text.
    pub fn request_recognition(&self, framed: &FramedRegion) {
        let image = RecognitionImage::from_region(&framed.screen_image, framed.region)
            .map_err(|_| RecognitionFailure::NoText);
        let anchor_point = framed.release_point;
        let notified_window_handle = self.notified_window.0 as isize;
        let result_sender = self.result_sender.clone();
        thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let text = image.and_then(|image| recognize_text(&image));
            CoUninitialize();
            let recognized = RecognizedRegion { anchor_point, text };
            if result_sender.send(recognized).is_ok() {
                let _ = PostMessageW(
                    Some(HWND(notified_window_handle as *mut _)),
                    WM_APP_SCREEN_TEXT_READY,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    pub fn take_latest_result(&self) -> Option<RecognizedRegion> {
        self.result_receiver.try_iter().last()
    }
}
