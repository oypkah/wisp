//! Where the result of a calculation is written when the user clicks it.

use crate::constants::action_constants::{
    CONTINUED_CALCULATION_EXAMPLE, REPLACED_CALCULATION_EXAMPLE,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultPlacement {
    /// Instead of the calculation.
    #[default]
    Replace,
    /// Behind the calculation and an equals sign.
    Append,
}

impl ResultPlacement {
    pub const ALL: [Self; 2] = [Self::Replace, Self::Append];

    /// Shown below the choice.
    pub const fn example(self) -> &'static str {
        match self {
            Self::Replace => REPLACED_CALCULATION_EXAMPLE,
            Self::Append => CONTINUED_CALCULATION_EXAMPLE,
        }
    }

    pub const fn storage_name(self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Append => "append",
        }
    }

    pub fn from_storage_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|placement| placement.storage_name() == name)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_placement_survives_a_round_trip() {
        for placement in ResultPlacement::ALL {
            let name = placement.storage_name();
            assert_eq!(ResultPlacement::from_storage_name(name), placement);
        }
    }
}
