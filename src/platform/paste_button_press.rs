//! A press of a mouse button that waits for the decision whether it pastes.
//!
//! Only an application can tell whether there is a text field at the mouse, and a
//! mouse hook must not wait for an answer. So the hook holds the press back, and
//! the application gets it a moment later unless Wisp keeps it.

use std::sync::atomic::{AtomicI32, AtomicU8, AtomicU32, Ordering};

use crate::constants::layout_metrics::MINIMUM_DRAG_DISTANCE_PHYSICAL_PX;
use crate::domain::geometry::PhysicalPoint;
use crate::domain::paste_button::PasteButton;
use crate::platform::display_environment::is_text_ibeam_cursor_active;
use crate::platform::keyboard_state::{held_modifiers, latest_input_time_ms};
use crate::platform::mouse_input::{ButtonEvent, send_button};

static CHOSEN_BUTTON: ButtonSlot = ButtonSlot::new();
static PRESSED_BUTTON: ButtonSlot = ButtonSlot::new();
static CURRENT_PRESS: PressState = PressState::new();
static PRESS_X_PX: AtomicI32 = AtomicI32::new(0);
static PRESS_Y_PX: AtomicI32 = AtomicI32::new(0);

static LATEST_MOUSE_EVENT_TIME_MS: AtomicU32 = AtomicU32::new(0);
/// Where the mouse was when a key was last pressed.
static TYPING_X_PX: AtomicI32 = AtomicI32::new(i32::MIN);
static TYPING_Y_PX: AtomicI32 = AtomicI32::new(i32::MIN);

pub struct PasteButtonPress;

impl PasteButtonPress {
    /// `None` when no button pastes.
    pub fn choose_button(button: Option<PasteButton>) {
        CHOSEN_BUTTON.store(button);
    }

    /// Called by the mouse hook before every event, while the latest input is still the
    /// one before it. If that was not the previous mouse event, it was a key.
    pub fn notice_typing(point: PhysicalPoint, event_time_ms: u32) {
        let previous_event_time_ms =
            LATEST_MOUSE_EVENT_TIME_MS.swap(event_time_ms, Ordering::AcqRel);
        if is_later(latest_input_time_ms(), previous_event_time_ms) {
            TYPING_X_PX.store(point.x, Ordering::Release);
            TYPING_Y_PX.store(point.y, Ordering::Release);
        }
    }

    /// Called by the mouse hook. Returns whether the press is held back, and only
    /// does so where the mouse cursor points to text. Many applications hide it while
    /// the user is typing, each in its own way, until the mouse has moved.
    /// Together with a key such as `Ctrl`, the button keeps its usual meaning.
    pub fn hold_back(button: PasteButton, point: PhysicalPoint) -> bool {
        let can_paste = CHOSEN_BUTTON.load() == Some(button)
            && held_modifiers() == Default::default()
            && (is_text_ibeam_cursor_active() || is_typing_position(point));
        if can_paste {
            PRESS_X_PX.store(point.x, Ordering::Release);
            PRESS_Y_PX.store(point.y, Ordering::Release);
            PRESSED_BUTTON.store(Some(button));
            CURRENT_PRESS.begin();
        }
        can_paste
    }

    /// Called by the mouse hook. Returns whether the release is held back too.
    pub fn hold_back_release(button: PasteButton) -> bool {
        PRESSED_BUTTON.load() == Some(button) && CURRENT_PRESS.release()
    }

    /// Where the button was pressed, or `None` if that has already been dealt with.
    pub fn undecided_point() -> Option<PhysicalPoint> {
        CURRENT_PRESS.is_undecided().then(|| {
            PhysicalPoint::new(
                PRESS_X_PX.load(Ordering::Acquire),
                PRESS_Y_PX.load(Ordering::Acquire),
            )
        })
    }

    /// The application never learns of the press.
    pub fn keep() {
        CURRENT_PRESS.keep();
    }

    pub fn pass_on() {
        if let Some(button) = PRESSED_BUTTON.load()
            && CURRENT_PRESS.is_undecided()
        {
            send_button(button, ButtonEvent::Press);
            if CURRENT_PRESS.pass_on() == PassedOnRelease::IsMissing {
                send_button(button, ButtonEvent::Release);
            }
        }
    }
}

fn is_typing_position(point: PhysicalPoint) -> bool {
    let distance_to = |coordinate: i32, typing_coordinate: &AtomicI32| {
        coordinate.abs_diff(typing_coordinate.load(Ordering::Acquire))
    };
    distance_to(point.x, &TYPING_X_PX).max(distance_to(point.y, &TYPING_Y_PX))
        <= MINIMUM_DRAG_DISTANCE_PHYSICAL_PX.unsigned_abs()
}

/// The clock of Windows starts again at zero after seven weeks.
const fn is_later(time_ms: u32, earlier_time_ms: u32) -> bool {
    time_ms.wrapping_sub(earlier_time_ms).cast_signed() > 0
}

/// A button, or none, that the hook and other threads share.
struct ButtonSlot(AtomicU8);

const NO_BUTTON: u8 = 0;

impl ButtonSlot {
    const fn new() -> Self {
        Self(AtomicU8::new(NO_BUTTON))
    }

    const fn code_of(button: PasteButton) -> u8 {
        NO_BUTTON + 1 + button as u8
    }

    fn store(&self, button: Option<PasteButton>) {
        self.0.store(button.map_or(NO_BUTTON, Self::code_of), Ordering::Release);
    }

    fn load(&self) -> Option<PasteButton> {
        let code = self.0.load(Ordering::Acquire);
        PasteButton::ALL.into_iter().find(|button| Self::code_of(*button) == code)
    }
}

const NOT_PRESSED: u8 = 0;
const HELD_UNDECIDED: u8 = 1;
const RELEASED_UNDECIDED: u8 = 2;
const HELD_KEPT: u8 = 3;
const HELD_PASSED_ON: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PassedOnRelease {
    /// The user still holds the button.
    WillFollow,
    /// The release was held back as well.
    IsMissing,
}

/// The hook and the decision come from different threads.
struct PressState(AtomicU8);

impl PressState {
    const fn new() -> Self {
        Self(AtomicU8::new(NOT_PRESSED))
    }

    fn begin(&self) {
        self.0.store(HELD_UNDECIDED, Ordering::Release);
    }

    fn is_undecided(&self) -> bool {
        [HELD_UNDECIDED, RELEASED_UNDECIDED].contains(&self.0.load(Ordering::Acquire))
    }

    /// Returns whether the application must not get the release.
    fn release(&self) -> bool {
        let next = |state| match state {
            HELD_UNDECIDED | RELEASED_UNDECIDED => RELEASED_UNDECIDED,
            _ => NOT_PRESSED,
        };
        [HELD_UNDECIDED, HELD_KEPT].contains(&self.change(next))
    }

    fn keep(&self) {
        self.change(|state| if state == HELD_UNDECIDED { HELD_KEPT } else { NOT_PRESSED });
    }

    fn pass_on(&self) -> PassedOnRelease {
        let previous = self
            .change(|state| if state == HELD_UNDECIDED { HELD_PASSED_ON } else { NOT_PRESSED });
        if previous == HELD_UNDECIDED {
            PassedOnRelease::WillFollow
        } else {
            PassedOnRelease::IsMissing
        }
    }

    /// Returns the state before the change.
    fn change(&self, next: impl Fn(u8) -> u8) -> u8 {
        let mut current = self.0.load(Ordering::Acquire);
        while let Err(actual) = self.0.compare_exchange(
            current,
            next(current),
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            current = actual;
        }
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_compared_across_the_restart_of_the_clock() {
        assert!(is_later(20, 10));
        assert!(!is_later(10, 10));
        assert!(!is_later(10, 20));
        assert!(is_later(5, u32::MAX - 5));
        assert!(!is_later(u32::MAX - 5, 5));
    }

    #[test]
    fn every_choice_of_a_button_is_kept() {
        let slot = ButtonSlot::new();
        assert_eq!(slot.load(), None);
        for choice in PasteButton::CHOICES {
            slot.store(choice);
            assert_eq!(slot.load(), choice);
        }
    }

    #[test]
    fn a_kept_click_never_reaches_the_application() {
        for is_released_first in [true, false] {
            let press = PressState::new();
            press.begin();
            if is_released_first {
                assert!(press.release());
                press.keep();
            } else {
                press.keep();
                assert!(press.release());
            }
            assert!(!press.is_undecided());
            // Belongs to a press that nobody has held back.
            assert!(!press.release());
        }
    }

    #[test]
    fn a_click_that_is_passed_on_is_complete() {
        let quick = PressState::new();
        quick.begin();
        assert!(quick.release());
        assert_eq!(quick.pass_on(), PassedOnRelease::IsMissing);
        assert!(!quick.release());

        let slow = PressState::new();
        slow.begin();
        assert_eq!(slow.pass_on(), PassedOnRelease::WillFollow);
        assert!(!slow.release());
        assert!(!slow.is_undecided());
    }

    /// The mouse has left the text before the decision about the first click.
    #[test]
    fn a_click_elsewhere_keeps_its_release() {
        let press = PressState::new();
        press.begin();
        assert!(press.release());
        assert!(!press.release());
        assert_eq!(press.pass_on(), PassedOnRelease::IsMissing);
    }

    #[test]
    fn a_second_press_waits_for_its_own_decision() {
        let press = PressState::new();
        press.begin();
        press.release();
        press.begin();
        assert!(press.is_undecided());
        press.keep();
        assert!(!press.is_undecided());
        assert!(press.release());
    }
}
