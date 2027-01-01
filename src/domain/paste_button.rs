//! The mouse button that pastes into the text field under the mouse.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteButton {
    Middle,
    /// Opens the menu of the application only together with a key such as `Ctrl`.
    Right,
}

const NO_BUTTON_NAME: &str = "off";

impl PasteButton {
    pub const ALL: [Self; 2] = [Self::Middle, Self::Right];
    /// Everything the user can choose from. By default, no button pastes.
    pub const CHOICES: [Option<Self>; 3] = [None, Some(Self::Middle), Some(Self::Right)];

    const fn name(self) -> &'static str {
        match self {
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }

    pub fn storage_name(choice: Option<Self>) -> &'static str {
        choice.map_or(NO_BUTTON_NAME, Self::name)
    }

    pub fn from_storage_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|button| button.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_survives_a_round_trip() {
        for choice in PasteButton::CHOICES {
            let name = PasteButton::storage_name(choice);
            assert_eq!(PasteButton::from_storage_name(name), choice);
        }
    }
}
