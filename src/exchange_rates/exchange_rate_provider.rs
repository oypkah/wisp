//! Keeps the exchange rates of the day. They are downloaded only when the user
//! selects an amount of money in another currency, and at most once a day.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::constants::currency_constants::{
    EXCHANGE_RATES_FILE_NAME, EXCHANGE_RATES_RETRY_DELAY, EXCHANGE_RATES_URL,
    MAXIMUM_EXCHANGE_RATES_LENGTH, MAXIMUM_RATE_AGE_DAYS, MAXIMUM_UNDATED_RATE_AGE_DAYS,
};
use crate::constants::window_identifiers::WM_APP_EXCHANGE_RATES_READY;
use crate::domain::calendar_date::CalendarDate;
use crate::domain::currency::ExchangeRates;
use crate::platform::https_client::download;
use crate::platform::local_time::local_time_at;
use crate::platform::user_data::{user_data_file, write_atomically};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum RateAvailability {
    /// Have to be downloaded first.
    #[default]
    Missing,
    Available {
        rates: Rc<ExchangeRates>,
        /// Could not be renewed for several days.
        is_outdated: bool,
    },
    Unavailable,
}

struct KnownRates {
    rates: Rc<ExchangeRates>,
    downloaded_on: CalendarDate,
}

pub struct ExchangeRateProvider {
    notified_window: HWND,
    /// Keeps the rates for the rest of the day and for days without internet.
    file_path: Option<PathBuf>,
    /// Contains `None` after a failed download.
    result_sender: Sender<Option<String>>,
    result_receiver: Receiver<Option<String>>,
    known_rates: RefCell<Option<KnownRates>>,
    is_downloading: Cell<bool>,
    last_failure: Cell<Option<Instant>>,
}

impl ExchangeRateProvider {
    pub fn new(notified_window: HWND) -> Self {
        Self::with_file(notified_window, user_data_file(EXCHANGE_RATES_FILE_NAME))
    }

    fn with_file(notified_window: HWND, file_path: Option<PathBuf>) -> Self {
        let (result_sender, result_receiver) = mpsc::channel();
        let known_rates = file_path.as_ref().and_then(read_rates);
        Self {
            notified_window,
            file_path,
            result_sender,
            result_receiver,
            known_rates: RefCell::new(known_rates),
            is_downloading: Cell::new(false),
            last_failure: Cell::new(None),
        }
    }

    pub fn availability(&self, today: CalendarDate) -> RateAvailability {
        self.take_results(today);
        let known_rates = self.known_rates.borrow();
        let is_current = known_rates.as_ref().is_some_and(|known| known.downloaded_on == today);
        let has_just_failed = self
            .last_failure
            .get()
            .is_some_and(|failure| failure.elapsed() < EXCHANGE_RATES_RETRY_DELAY);
        if !is_current && !has_just_failed {
            return RateAvailability::Missing;
        }
        match known_rates.as_ref() {
            Some(known) => {
                let age = today.days() - known.rates.date.days();
                // The bank publishes nothing on weekends and holidays, so rates
                // downloaded today are the latest ones, however old they are.
                if !is_current && age > MAXIMUM_RATE_AGE_DAYS {
                    return RateAvailability::Unavailable;
                }
                RateAvailability::Available {
                    rates: Rc::clone(&known.rates),
                    is_outdated: !is_current && age > MAXIMUM_UNDATED_RATE_AGE_DAYS,
                }
            }
            None => RateAvailability::Unavailable,
        }
    }

    /// Posts `WM_APP_EXCHANGE_RATES_READY` when it has ended.
    pub fn start_download(&self) {
        if self.is_downloading.replace(true) {
            return;
        }
        let notified_window_handle = self.notified_window.0 as isize;
        let result_sender = self.result_sender.clone();
        thread::spawn(move || {
            let description = download(EXCHANGE_RATES_URL, MAXIMUM_EXCHANGE_RATES_LENGTH)
                .ok()
                .and_then(|contents| String::from_utf8(contents).ok());
            if result_sender.send(description).is_ok() {
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(notified_window_handle as *mut _)),
                        WM_APP_EXCHANGE_RATES_READY,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        });
    }

    fn take_results(&self, today: CalendarDate) {
        while let Ok(description) = self.result_receiver.try_recv() {
            self.is_downloading.set(false);
            let downloaded = description
                .and_then(|description| Some((ExchangeRates::parse(&description)?, description)));
            let Some((rates, description)) = downloaded else {
                self.last_failure.set(Some(Instant::now()));
                continue;
            };
            self.last_failure.set(None);
            if let Some(file_path) = &self.file_path {
                // Without the file, the rates are downloaded again after a restart.
                let _ = write_atomically(file_path, &description);
            }
            let known = KnownRates { rates: Rc::new(rates), downloaded_on: today };
            self.known_rates.replace(Some(known));
        }
    }
}

/// The file is as old as the last download.
fn read_rates(file_path: &PathBuf) -> Option<KnownRates> {
    let changed_at = fs::metadata(file_path).and_then(|metadata| metadata.modified()).ok()?;
    Some(KnownRates {
        rates: Rc::new(ExchangeRates::parse(&fs::read_to_string(file_path).ok()?)?),
        downloaded_on: local_time_at(changed_at)?.date,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::currency::tests::DESCRIPTION;
    use crate::platform::local_time::today;

    const RATE_DATE: CalendarDate = CalendarDate { year: 2026, month: 12, day: 22 };

    fn provider() -> ExchangeRateProvider {
        ExchangeRateProvider::with_file(HWND::default(), None)
    }

    fn days_later(days: i64) -> CalendarDate {
        CalendarDate::from_days(RATE_DATE.days() + days)
    }

    fn receive(provider: &ExchangeRateProvider, description: Option<&str>) {
        provider.result_sender.send(description.map(str::to_string)).expect("a receiver");
    }

    fn is_available(availability: RateAvailability, expects_outdated: bool) -> bool {
        matches!(availability, RateAvailability::Available { is_outdated, .. }
            if is_outdated == expects_outdated)
    }

    #[test]
    fn rates_are_renewed_once_a_day() {
        let provider = provider();
        assert_eq!(provider.availability(RATE_DATE), RateAvailability::Missing);
        receive(&provider, Some(DESCRIPTION));
        assert!(is_available(provider.availability(RATE_DATE), false));
        assert_eq!(provider.availability(days_later(1)), RateAvailability::Missing);
    }

    #[test]
    fn rates_from_today_are_current_even_after_a_long_holiday() {
        let provider = provider();
        receive(&provider, Some(DESCRIPTION));
        assert!(is_available(provider.availability(days_later(6)), false));
    }

    #[test]
    fn older_rates_are_used_for_a_while_when_they_cannot_be_renewed() {
        let provider = provider();
        receive(&provider, Some(DESCRIPTION));
        assert!(is_available(provider.availability(RATE_DATE), false));
        for unreadable in [None, Some("<html>Sign in to the network</html>")] {
            receive(&provider, unreadable);
            assert!(is_available(provider.availability(days_later(3)), false));
            assert!(is_available(provider.availability(days_later(4)), true));
            assert!(is_available(provider.availability(days_later(31)), true));
            assert_eq!(provider.availability(days_later(32)), RateAvailability::Unavailable);
        }
    }

    #[test]
    fn without_any_rates_a_failure_is_reported() {
        let provider = provider();
        receive(&provider, None);
        assert_eq!(provider.availability(RATE_DATE), RateAvailability::Unavailable);
    }

    #[test]
    fn rates_are_kept_in_a_file() {
        let folder = std::env::temp_dir().join(format!("wisp-rates-test-{}", std::process::id()));
        let file_path = folder.join(EXCHANGE_RATES_FILE_NAME);
        let first = ExchangeRateProvider::with_file(HWND::default(), Some(file_path.clone()));
        receive(&first, Some(DESCRIPTION));
        let _ = first.availability(today());
        let second = ExchangeRateProvider::with_file(HWND::default(), Some(file_path));
        let availability = second.availability(today());
        let _ = fs::remove_dir_all(&folder);
        assert!(is_available(availability, false));
    }

    #[test]
    #[ignore = "downloads the rates of the European Central Bank"]
    fn the_published_rates_can_be_read() {
        let contents =
            download(EXCHANGE_RATES_URL, MAXIMUM_EXCHANGE_RATES_LENGTH).expect("an answer");
        let rates = ExchangeRates::parse(&String::from_utf8_lossy(&contents)).expect("rates");
        assert!(today().days() - rates.date.days() < 14);
        for currency in crate::domain::currency::Currency::all() {
            let amount = crate::domain::currency::MoneyAmount { value: 1.0, currency };
            let euro = crate::domain::currency::Currency::EURO;
            assert!(rates.convert(amount, euro).is_some(), "{currency}");
        }
    }
}
