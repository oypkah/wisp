//! How people in the user's region write numbers, dates, and measurements.

use crate::domain::calendar_date::DateOrder;
use crate::domain::currency::Currency;
use crate::domain::measurement::MeasurementSystem;
use crate::domain::written_number::NumberSeparators;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionalFormat {
    pub separators: NumberSeparators,
    pub measurement_system: MeasurementSystem,
    pub date_order: DateOrder,
    pub currency: Currency,
}

impl Default for RegionalFormat {
    fn default() -> Self {
        Self {
            separators: NumberSeparators::default(),
            measurement_system: MeasurementSystem::default(),
            date_order: DateOrder::default(),
            currency: Currency::EURO,
        }
    }
}
