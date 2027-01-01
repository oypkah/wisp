//! Text selected in a text field that "Copy when selecting" has not copied yet.
//!
//! People also select text to replace it, often with what is on the clipboard. So
//! Wisp waits until they do something else with it.

use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::platform::pending_copy_watcher::PendingCopyWatcher;
use crate::platform::system_clipboard::{
    current_clipboard_sequence_number, write_clipboard_unicode_text_unless_changed,
};

pub struct PendingCopy {
    text: String,
    /// Changes when something else is copied in the meantime, which is newer then.
    sequence_number: u32,
    /// Only known if the application does not tell where the text is.
    assumed_area: Option<PhysicalRect>,
}

/// Holds one copy at most, and tells the mouse hook whether there is one.
#[derive(Default)]
pub struct PendingCopySlot(Option<PendingCopy>);

impl PendingCopySlot {
    pub fn begin(&mut self, text: &str, assumed_area: Option<PhysicalRect>) {
        self.0 = Some(PendingCopy {
            text: text.to_string(),
            sequence_number: current_clipboard_sequence_number(),
            assumed_area,
        });
        PendingCopyWatcher::set_copy_pending(true);
    }

    /// The user has replaced the text or selected something else.
    pub fn forget(&mut self) {
        self.0 = None;
        PendingCopyWatcher::set_copy_pending(false);
    }

    /// Returns the text if it is on the clipboard now.
    pub fn carry_out(&mut self) -> Option<String> {
        let pending_copy = self.0.take();
        PendingCopyWatcher::set_copy_pending(false);
        pending_copy
            .filter(|copy| {
                write_clipboard_unicode_text_unless_changed(&copy.text, copy.sequence_number)
            })
            .map(|copy| copy.text)
    }

    /// Only for applications that do not tell where the text is.
    pub fn is_assumed_at(&self, point: PhysicalPoint) -> bool {
        self.0
            .as_ref()
            .and_then(|copy| copy.assumed_area)
            .is_some_and(|area| area.contains(point))
    }

    /// Whether the user has selected more or less of the same text. Otherwise the earlier
    /// text has to be copied, because the new one may be replaced with it.
    pub fn is_corrected_by(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|copy| {
            let (earlier, newer) = (copy.text.trim(), text.trim());
            earlier.contains(newer) || newer.contains(earlier)
        })
    }

    /// Whether there is a copy and nothing newer on the clipboard.
    pub fn is_current(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|copy| copy.sequence_number == current_clipboard_sequence_number())
    }

    /// Reading another selection can change the clipboard for a moment, which must not
    /// count as something newer.
    pub fn renew(&mut self) {
        if let Some(copy) = &mut self.0 {
            copy.sequence_number = current_clipboard_sequence_number();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::system_clipboard::{
        ClipboardSnapshot, read_clipboard_unicode_text, write_clipboard_unicode_text,
    };

    #[test]
    fn selecting_more_or_less_of_the_text_corrects_it() {
        let slot = PendingCopySlot(Some(PendingCopy {
            text: "two words ".to_string(),
            sequence_number: 0,
            assumed_area: None,
        }));
        assert!(slot.is_corrected_by("two words and more"));
        assert!(slot.is_corrected_by("words"));
        assert!(!slot.is_corrected_by("something else"));
        assert!(!PendingCopySlot::default().is_corrected_by("words"));
    }

    /// Overwrites the real clipboard, so it only runs on request:
    /// `cargo test -- --ignored`
    #[test]
    #[ignore = "uses the real system clipboard"]
    fn only_the_newest_text_is_copied() {
        let user_contents = ClipboardSnapshot::capture().expect("clipboard can be backed up");
        let mut slot = PendingCopySlot::default();
        assert!(write_clipboard_unicode_text("previous"));
        slot.begin("replaced", None);
        slot.forget();
        let was_forgotten = slot.carry_out().is_none();
        let text_after_replacing = read_clipboard_unicode_text();

        slot.begin("selected", None);
        let copied = slot.carry_out();
        let text_after_leaving = read_clipboard_unicode_text();

        slot.begin("older", None);
        assert!(write_clipboard_unicode_text("newer"));
        let was_outdated = slot.carry_out().is_none();
        let text_after_newer_copy = read_clipboard_unicode_text();
        user_contents.restore();

        assert!(was_forgotten && was_outdated);
        assert_eq!(text_after_replacing.as_deref(), Some("previous"));
        assert_eq!(copied.as_deref(), Some("selected"));
        assert_eq!(text_after_leaving.as_deref(), Some("selected"));
        assert_eq!(text_after_newer_copy.as_deref(), Some("newer"));
    }
}
