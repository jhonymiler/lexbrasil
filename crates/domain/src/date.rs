use std::fmt;

use serde::{Deserialize, Serialize};

/// Civil date `YYYY-MM-DD` (no time zone). Day numbers feed SMT/Lean integer constraints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Date {
    year: i32,
    month: u32,
    day: u32,
}

impl Date {
    pub fn parse(text: &str) -> Result<Self, String> {
        let invalid = || format!("invalid date `{text}`, expected YYYY-MM-DD");
        let bytes = text.as_bytes();

        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(invalid());
        }

        let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().map_err(|_| invalid());
        let (year, month, day) = (number(0..4)? as i32, number(5..7)?, number(8..10)?);

        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return Err(invalid());
        }

        Ok(Self { year, month, day })
    }

    /// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
    pub fn days_since_epoch(&self) -> i64 {
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year - era * 400;
        let month = i64::from(self.month);
        let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;

        era * 146_097 + day_of_era - 719_468
    }

    /// Turns an inclusive end date (as sources publish it) into the exclusive end of `[start, end)`.
    pub fn next_day(&self) -> Self {
        let (year, month, day) = match (self.day < days_in_month(self.year, self.month), self.month) {
            (true, _) => (self.year, self.month, self.day + 1),
            (false, 12) => (self.year + 1, 1, 1),
            (false, month) => (self.year, month + 1, 1),
        };

        Self { year, month, day }
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl TryFrom<String> for Date {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text)
    }
}

impl From<Date> for String {
    fn from(date: Date) -> Self {
        date.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_round_trips() {
        assert_eq!(Date::parse("1988-10-05").unwrap().to_string(), "1988-10-05");
        assert!(Date::parse("2023-02-29").is_err());
        assert!(Date::parse("2024-02-29").is_ok());
        assert!(Date::parse("1988-13-01").is_err());
        assert!(Date::parse("88-10-05").is_err());
    }

    #[test]
    fn next_day_rolls_over_months_and_years() {
        let next = |text: &str| Date::parse(text).unwrap().next_day().to_string();

        assert_eq!(next("2000-02-13"), "2000-02-14");
        assert_eq!(next("2024-02-28"), "2024-02-29");
        assert_eq!(next("2023-02-28"), "2023-03-01");
        assert_eq!(next("1999-12-31"), "2000-01-01");
    }

    #[test]
    fn counts_days_from_the_unix_epoch() {
        assert_eq!(Date::parse("1970-01-01").unwrap().days_since_epoch(), 0);
        assert_eq!(Date::parse("2000-03-01").unwrap().days_since_epoch(), 11_017);
        assert_eq!(Date::parse("1969-12-31").unwrap().days_since_epoch(), -1);
    }
}
