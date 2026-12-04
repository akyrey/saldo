//! Quick capture (Phase 15): reading a line such as `4.50 caffè satispay`
//! typed on the phone into an amount, a date and the remaining words.
//!
//! Which words are the account and which the payee is decided by the
//! caller, who knows the accounts. Today's date is a parameter.

use chrono::{Datelike, Days, NaiveDate};
use thiserror::Error;

/// What a capture line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureText {
    /// A decimal string with `.` as separator, such as `1234.56`.
    pub amount: String,
    /// `true` for money coming in (the amount had a leading `+`).
    pub income: bool,
    pub date: NaiveDate,
    /// The other words, in order (account and payee).
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CaptureError {
    #[error("no amount found: write one such as 4.50")]
    NoAmount,
    #[error("the amount must be more than zero")]
    ZeroAmount,
}

/// Reads a capture line. The first word that reads as an amount is the
/// amount; the first that reads as a date is the date (default `today`).
pub fn parse_capture(text: &str, today: NaiveDate) -> Result<CaptureText, CaptureError> {
    let mut amount = None;
    let mut date = None;
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        if is_currency_word(word) {
            continue;
        }
        if amount.is_none()
            && let Some(found) = parse_amount(word)
        {
            amount = Some(found);
            continue;
        }
        if date.is_none()
            && let Some(found) = parse_date(word, today)
        {
            date = Some(found);
            continue;
        }
        words.push(word.to_string());
    }
    let (amount, income) = amount.ok_or(CaptureError::NoAmount)?;
    if amount.chars().all(|c| c == '0' || c == '.') {
        return Err(CaptureError::ZeroAmount);
    }
    Ok(CaptureText {
        amount,
        income,
        date: date.unwrap_or(today),
        words,
    })
}

/// A currency written as its own word (`€ 4,50`, `4.50 EUR`).
fn is_currency_word(word: &str) -> bool {
    matches!(word, "€" | "EUR" | "eur" | "Eur")
}

/// An amount word: the normalised decimal string and whether it is income.
/// `None` when the word is not an amount (so it stays a word).
pub fn parse_amount(word: &str) -> Option<(String, bool)> {
    let (income, rest) = match word.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, word.strip_prefix('-').unwrap_or(word)),
    };
    let rest = strip_currency(rest);
    if rest.is_empty()
        || !rest.starts_with(|c: char| c.is_ascii_digit())
        || !rest.ends_with(|c: char| c.is_ascii_digit())
        || !rest
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return None;
    }
    let decimal = normalise(rest)?;
    Some((decimal, income))
}

fn strip_currency(word: &str) -> &str {
    let word = word.trim_start_matches('€').trim_end_matches('€');
    let word = word
        .strip_prefix("EUR")
        .or_else(|| word.strip_suffix("EUR"))
        .unwrap_or(word);
    word.trim_start_matches('€').trim_end_matches('€')
}

/// Digits with `.` and `,` to a decimal string with `.`.
fn normalise(text: &str) -> Option<String> {
    let last_separator = text.rfind(['.', ',']);
    let Some(position) = last_separator else {
        return Some(text.to_string());
    };
    let separator = text[position..].chars().next()?;
    let both = text.contains('.') && text.contains(',');
    let used = text.matches(separator).count();
    let after = text.len() - position - 1;
    let decimal_at = if both || (used == 1 && (1..=2).contains(&after)) {
        Some(position)
    } else if after == 3 {
        None
    } else {
        return None;
    };
    let mut out = String::with_capacity(text.len());
    for (index, c) in text.char_indices() {
        match c {
            '.' | ',' if Some(index) == decimal_at => out.push('.'),
            '.' | ',' => {}
            digit => out.push(digit),
        }
    }
    Some(out)
}

/// A date word: `today`, `yesterday` (English or Italian), `YYYY-MM-DD`,
/// `DD/MM` (the last such day up to today) or `DD/MM/YYYY`.
fn parse_date(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    match word.to_lowercase().as_str() {
        "today" | "oggi" => return Some(today),
        "yesterday" | "ieri" => return today.checked_sub_days(Days::new(1)),
        _ => {}
    }
    if let Ok(date) = NaiveDate::parse_from_str(word, "%Y-%m-%d") {
        return Some(date);
    }
    let parts: Vec<&str> = word.split('/').collect();
    let number = |text: &str| text.parse::<u32>().ok();
    match parts.as_slice() {
        [day, month] => {
            let (day, month) = (number(day)?, number(month)?);
            let this_year = NaiveDate::from_ymd_opt(today.year(), month, day)?;
            if this_year <= today {
                Some(this_year)
            } else {
                NaiveDate::from_ymd_opt(today.year() - 1, month, day)
            }
        }
        [day, month, year] if year.len() == 4 => {
            NaiveDate::from_ymd_opt(year.parse().ok()?, number(month)?, number(day)?)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn today() -> NaiveDate {
        day(2026, 12, 4)
    }

    fn amount(word: &str) -> Option<String> {
        parse_amount(word).map(|(a, _)| a)
    }

    #[test]
    fn reads_amounts_in_italian_and_english_forms() {
        for (word, expected) in [
            ("4.50", "4.50"),
            ("4,50", "4.50"),
            ("€4,50", "4.50"),
            ("4,50€", "4.50"),
            ("EUR4.50", "4.50"),
            ("12", "12"),
            ("4,5", "4.5"),
            ("1.234,56", "1234.56"),
            ("1,234.56", "1234.56"),
            ("1.234", "1234"),
            ("1.234.567", "1234567"),
            ("-3.20", "3.20"),
        ] {
            assert_eq!(amount(word).as_deref(), Some(expected), "{word}");
        }
    }

    #[test]
    fn other_words_are_not_amounts() {
        for word in [
            "caffè", "4.5678", "1.2.3", "4.", ".50", "4a", "", "+", "€", "2000x",
        ] {
            assert_eq!(amount(word), None, "{word}");
        }
    }

    #[test]
    fn a_plus_means_income() {
        assert_eq!(parse_amount("+1200"), Some(("1200".to_string(), true)));
        assert_eq!(parse_amount("4.50"), Some(("4.50".to_string(), false)));
    }

    #[test]
    fn splits_a_line_into_amount_date_and_words() {
        let parsed = parse_capture("4.50 caffè satispay", today()).unwrap();
        assert_eq!(
            parsed,
            CaptureText {
                amount: "4.50".into(),
                income: false,
                date: today(),
                words: vec!["caffè".into(), "satispay".into()],
            }
        );
        let later = parse_capture("Bar 2000 € 3,20 ieri", today()).unwrap();
        assert_eq!(later.amount, "2000", "the first amount wins");
        assert_eq!(later.words, ["Bar", "3,20"]);
        assert_eq!(later.date, day(2026, 12, 3));
    }

    #[test]
    fn reads_dates() {
        let date = |text: &str| parse_capture(&format!("5 x {text}"), today()).unwrap().date;
        assert_eq!(date("oggi"), today());
        assert_eq!(date("Yesterday"), day(2026, 12, 3));
        assert_eq!(date("2026-11-30"), day(2026, 11, 30));
        assert_eq!(date("30/11"), day(2026, 11, 30));
        assert_eq!(date("25/12"), day(2025, 12, 25), "not in the future");
        assert_eq!(date("01/02/2025"), day(2025, 2, 1));
        let odd = parse_capture("5 x 31/02", today()).unwrap();
        assert_eq!(odd.words, ["x", "31/02"], "an impossible date stays a word");
    }

    #[test]
    fn needs_a_positive_amount() {
        assert_eq!(parse_capture("caffè", today()), Err(CaptureError::NoAmount));
        assert_eq!(
            parse_capture("0,00 x", today()),
            Err(CaptureError::ZeroAmount)
        );
    }
}
