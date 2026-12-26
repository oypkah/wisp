//! What Wisp does about new versions of itself.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateMode {
    /// Wisp does not look for new versions.
    Off,
    /// The user decides when a new version is installed.
    Ask,
    #[default]
    Automatic,
}

impl UpdateMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::Ask, Self::Automatic];

    pub const fn storage_name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Ask => "ask",
            Self::Automatic => "automatic",
        }
    }

    pub fn from_storage_name(name: &str) -> Self {
        Self::ALL.into_iter().find(|mode| mode.storage_name() == name).unwrap_or_default()
    }

    /// For the welcome window, which has a switch instead of three choices.
    pub const fn with_automatic_installation(is_automatic: bool) -> Self {
        if is_automatic { Self::Automatic } else { Self::Ask }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_survives_a_round_trip() {
        for mode in UpdateMode::ALL {
            assert_eq!(UpdateMode::from_storage_name(mode.storage_name()), mode);
        }
    }
}
