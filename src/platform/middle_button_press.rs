//! A press of the middle button that waits for the decision whether it pastes.
//!
//! Only an application can tell whether there is a text field at the mouse, and a
//! mouse hook must not wait for an answer. So the hook holds the press back, and
//! the application gets it a moment later unless Wisp keeps it.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, Ordering};

use crate::domain::geometry::PhysicalPoint;
use crate::platform::display_environment::is_text_ibeam_cursor_active;
use crate::platform::keyboard_state::held_modifiers;
use crate::platform::mouse_input::{ButtonEvent, send_middle_button};

static IS_PASTING_ENABLED: AtomicBool = AtomicBool::new(false);
static CURRENT_PRESS: PressState = PressState::new();
static PRESS_X_PX: AtomicI32 = AtomicI32::new(0);
static PRESS_Y_PX: AtomicI32 = AtomicI32::new(0);

pub struct MiddleButtonPress;

impl MiddleButtonPress {
    pub fn set_pasting_enabled(is_enabled: bool) {
        IS_PASTING_ENABLED.store(is_enabled, Ordering::Release);
    }

    /// Called by the mouse hook. Returns whether the press is held back, and only
    /// does so where the mouse cursor already points to text.
    pub fn hold_back(point: PhysicalPoint) -> bool {
        let can_paste = IS_PASTING_ENABLED.load(Ordering::Acquire)
            && held_modifiers() == Default::default()
            && is_text_ibeam_cursor_active();
        if can_paste {
            PRESS_X_PX.store(point.x, Ordering::Release);
            PRESS_Y_PX.store(point.y, Ordering::Release);
            CURRENT_PRESS.begin();
        }
        can_paste
    }

    /// Called by the mouse hook. Returns whether the release is held back too.
    pub fn hold_back_release() -> bool {
        CURRENT_PRESS.release()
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
        if CURRENT_PRESS.is_undecided() {
            send_middle_button(ButtonEvent::Press);
            if CURRENT_PRESS.pass_on() == PassedOnRelease::IsMissing {
                send_middle_button(ButtonEvent::Release);
            }
        }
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
