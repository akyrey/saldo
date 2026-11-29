//! Dates written in a bank line's description, such as "Pagamento Circuito
//! Internazionale - Data 20/11/25 Ora 14.47": the day the card was used,
//! which the bank books days later. The ledger usually holds that day, so
//! the matcher tries it as one of the line's other dates.

use chrono::{Datelike, Days, NaiveDate};

/// A card payment is booked at most this many days after it was made; a
/// date further back is something else (an invoice, a contract).
pub const MAX_BOOKING_DELAY_DAYS: u64 = 30;

/// The distinct dates written in `text` as `DD/MM/YY`, `DD/MM/YYYY` or
/// `DD/MM`, that fall on or up to [`MAX_BOOKING_DELAY_DAYS`] before
/// `booked`, in the order they appear. `DD/MM` takes the year that puts it
/// on or before `booked`.
pub fn written_dates(text: &str, booked: NaiveDate) -> Vec<NaiveDate> {
    let earliest = booked
        .checked_sub_days(Days::new(MAX_BOOKING_DELAY_DAYS))
        .unwrap_or(NaiveDate::MIN);
    let mut dates: Vec<NaiveDate> = Vec::new();
    for word in text.split(|c: char| !(c.is_ascii_digit() || c == '/')) {
        let Some(date) = parse(word, booked) else {
            continue;
        };
        if date >= earliest && date <= booked && !dates.contains(&date) {
            dates.push(date);
        }
    }
    dates
}

/// One word as a date, or `None` when it is not one.
fn parse(word: &str, booked: NaiveDate) -> Option<NaiveDate> {
    let parts: Vec<&str> = word.split('/').collect();
    let number = |part: &str, lengths: &[usize]| -> Option<u32> {
        if !lengths.contains(&part.len()) {
            return None;
        }
        part.parse().ok()
    };
    match parts.as_slice() {
        [day, month, year] => {
            let (day, month) = (number(day, &[1, 2])?, number(month, &[1, 2])?);
            let year = number(year, &[2, 4])?;
            // Two-digit years are this century's: "25" is 2025.
            let year = if year < 100 { 2000 + year } else { year };
            NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, day)
        }
        [day, month] => {
            let (day, month) = (number(day, &[1, 2])?, number(month, &[1, 2])?);
            let this_year = NaiveDate::from_ymd_opt(booked.year(), month, day);
            match this_year {
                Some(date) if date <= booked => Some(date),
                _ => NaiveDate::from_ymd_opt(booked.year() - 1, month, day),
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn reads_the_card_date_of_a_payment_booked_later() {
        let text = "Pagamento Circuito Internazionale - Data 20/11/25 Ora 14.47 \
                    Loc.milano Esercente: Glovo Imp.in Div.orig 17,90 N.carta: ******93";
        assert_eq!(
            written_dates(text, ymd(2025, 11, 24)),
            vec![ymd(2025, 11, 20)]
        );
    }

    #[test]
    fn reads_four_digit_years_and_single_digits() {
        assert_eq!(
            written_dates("Data 3/1/2026,", ymd(2026, 1, 5)),
            vec![ymd(2026, 1, 3)]
        );
    }

    #[test]
    fn a_date_without_a_year_takes_the_year_before_booking() {
        assert_eq!(
            written_dates("PAGAMENTO POS 12/11 Caffè", ymd(2025, 11, 14)),
            vec![ymd(2025, 11, 12)]
        );
        // Booked on 2 January for a payment of 30 December.
        assert_eq!(
            written_dates("POS 30/12", ymd(2026, 1, 2)),
            vec![ymd(2025, 12, 30)]
        );
    }

    #[test]
    fn dates_after_booking_or_too_long_before_are_ignored() {
        let booked = ymd(2025, 11, 24);
        assert!(written_dates("Data 25/11/25", booked).is_empty());
        assert!(written_dates("Fattura del 01/10/25", booked).is_empty());
        assert_eq!(
            written_dates("Data 25/10/25", booked),
            vec![ymd(2025, 10, 25)]
        );
    }

    #[test]
    fn things_that_are_not_dates_are_ignored() {
        let booked = ymd(2025, 11, 24);
        for text in [
            "Ora 14.47",
            "Rata 31/02/25",
            "Rata 1/123",
            "N.carta: ******93",
            "Div.orig 17,90",
            "Ref 20/11/25/1",
            "",
        ] {
            assert!(written_dates(text, booked).is_empty(), "{text}");
        }
    }

    #[test]
    fn repeated_dates_are_listed_once_in_order() {
        assert_eq!(
            written_dates(
                "Data 20/11/25 (20/11/2025) acquisto 18/11",
                ymd(2025, 11, 24)
            ),
            vec![ymd(2025, 11, 20), ymd(2025, 11, 18)]
        );
    }

    #[test]
    fn the_earliest_possible_booking_date_does_not_panic() {
        assert!(written_dates("01/01/25", NaiveDate::MIN).is_empty());
    }
}
