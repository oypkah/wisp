//! Mouse clicks that Wisp sends itself.

use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
    MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

use crate::domain::geometry::PhysicalPoint;
use crate::domain::paste_button::PasteButton;
use crate::platform::display_environment::{query_cursor_position, query_virtual_screen_bounds};

/// Lets the hooks recognize events and keys from Wisp, which are not from the user.
/// Spells "Wisp".
pub const OWN_INPUT_MARKER: usize = 0x5769_7370;
/// Windows divides the screen into this many steps in each direction.
const ABSOLUTE_COORDINATE_RANGE: i64 = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonEvent {
    Press,
    Release,
}

pub fn double_click_time() -> Duration {
    Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }))
}

const LEFT: [MOUSE_EVENT_FLAGS; 2] = [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP];
const RIGHT: [MOUSE_EVENT_FLAGS; 2] = [MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP];

/// The press and the release of the main button and of the other one. Windows swaps
/// the buttons of these events too if the user has swapped them.
fn main_and_secondary_button() -> [[MOUSE_EVENT_FLAGS; 2]; 2] {
    let is_swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    if is_swapped { [RIGHT, LEFT] } else { [LEFT, RIGHT] }
}

pub fn send_button(button: PasteButton, event: ButtonEvent) {
    let [press, release] = match button {
        PasteButton::Middle => [MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP],
        PasteButton::Right => {
            let [_, secondary_button] = main_and_secondary_button();
            secondary_button
        }
    };
    send(&[button_event(match event {
        ButtonEvent::Press => press,
        ButtonEvent::Release => release,
    })]);
}

/// Clicks with the main button. The mouse may have moved on, so it goes back to
/// where it is now.
pub fn click_at(point: PhysicalPoint) -> bool {
    let [[press, release], _] = main_and_secondary_button();
    send(&[
        move_event(point),
        button_event(press),
        button_event(release),
        move_event(query_cursor_position()),
    ])
}

fn send(events: &[INPUT]) -> bool {
    let sent_count = unsafe { SendInput(events, size_of::<INPUT>() as i32) };
    sent_count == events.len() as u32
}

fn button_event(flags: MOUSE_EVENT_FLAGS) -> INPUT {
    mouse_event(0, 0, flags)
}

fn move_event(point: PhysicalPoint) -> INPUT {
    let screen = query_virtual_screen_bounds();
    mouse_event(
        to_absolute_coordinate(point.x - screen.left, screen.width()),
        to_absolute_coordinate(point.y - screen.top, screen.height()),
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
    )
}

/// Rounds up, because Windows rounds down when it converts the result back.
fn to_absolute_coordinate(offset_px: i32, screen_length_px: i32) -> i32 {
    let length = i64::from(screen_length_px.max(1));
    let scaled = i64::from(offset_px) * ABSOLUTE_COORDINATE_RANGE;
    ((scaled + length - 1) / length) as i32
}

fn mouse_event(x: i32, y: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x,
                dy: y,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_INPUT_MARKER,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_survives_the_conversion_of_windows() {
        for length in [1080, 1366, 1920, 2560, 3840, 5760, 7680] {
            for offset in 0..length {
                let absolute = i64::from(to_absolute_coordinate(offset, length));
                let pixel = absolute * i64::from(length) / ABSOLUTE_COORDINATE_RANGE;
                assert_eq!(pixel, i64::from(offset), "{length}");
            }
        }
    }
}
