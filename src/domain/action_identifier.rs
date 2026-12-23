//! Names a button in the settings file and in the order chosen by the user.

use std::fmt;

const WEB_BUTTON_PREFIX: &str = "web_button_";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionIdentifier {
    BuiltIn(&'static str),
    /// A button the user has added, by its number.
    WebButton(u32),
}

impl fmt::Display for ActionIdentifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BuiltIn(name) => formatter.write_str(name),
            Self::WebButton(number) => write!(formatter, "{WEB_BUTTON_PREFIX}{number}"),
        }
    }
}
