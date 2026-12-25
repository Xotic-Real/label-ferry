//! Calendar dates, which pages carry as "last updated" and feeds need in fixed forms.

/// A day in the proleptic Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Date {
    pub year: u32,
    pub month: u32,
    pub day: u32,
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

pub fn is_leap(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn digits(bytes: &[u8]) -> Option<u32> {
    let mut value: u32 = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] < b'0' || bytes[i] > b'9' {
            return None;
        }
        value = value * 10 + (bytes[i] - b'0') as u32;
        i += 1;
    }
    Some(value)
}

const SHORT_MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Whether a word is a month as short dates write it, such as `Dec`.
pub fn is_short_month(word: &str) -> bool {
    for name in &SHORT_MONTHS {
        if *name == word {
            return true;
        }
    }
    false
}

impl Date {
    /// Reads `YYYY-MM-DD`, and refuses a day that no calendar has.
    pub fn parse(text: &str) -> Option<Date> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let year = match digits(&bytes[0..4]) {
            Some(year) => year,
            None => return None,
        };
        let month = match digits(&bytes[5..7]) {
            Some(month) => month,
            None => return None,
        };
        let day = match digits(&bytes[8..10]) {
            Some(day) => day,
            None => return None,
        };
        if year < 1600 || month < 1 || month > 12 || day < 1 || day > days_in_month(year, month) {
            return None;
        }
        Some(Date { year, month, day })
    }

    /// `2026-12-23`
    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// `23 December 2026`, as Australians write a date.
    pub fn long(&self) -> String {
        format!("{} {} {}", self.day, MONTHS[(self.month - 1) as usize], self.year)
    }

    /// `December 2026`
    pub fn rfc3339(&self) -> String {
        format!("{}T00:00:00Z", self.iso())
    }

    /// Days since 1 January 1600, which was a Saturday.
    pub fn ordinal(&self) -> u32 {
        let years = self.year - 1600;
        let mut days = years * 365 + (years + 3) / 4 - (years + 99) / 100 + (years + 399) / 400;
        let mut month = 1;
        while month < self.month {
            days += days_in_month(self.year, month);
            month += 1;
        }
        days + self.day - 1
    }

    pub fn is_before(&self, other: &Date) -> bool {
        self.ordinal() < other.ordinal()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints() {
        let date = Date::parse("2026-12-23").unwrap();
        assert_eq!(date, Date { year: 2026, month: 12, day: 23 });
        assert_eq!(date.iso(), "2026-12-23");
        assert_eq!(date.long(), "23 December 2026");
        assert_eq!(date.rfc3339(), "2026-12-23T00:00:00Z");
        assert_eq!(Date::parse("2027-03-01").unwrap().long(), "1 March 2027");
    }

    #[test]
    fn refuses_what_no_calendar_has() {
        let bad = ["2026-02-29", "2026-13-01", "2026-00-10", "2026-04-31", "2026-1-01", "20261223", "2026-12-2x", "", "1599-01-01", "2026/12/23"];
        let mut i = 0;
        while i < bad.len() {
            assert!(Date::parse(bad[i]).is_none(), "{}", bad[i]);
            i += 1;
        }
        assert!(Date::parse("2028-02-29").is_some());
        assert!(Date::parse("2000-02-29").is_some());
        assert!(Date::parse("2100-02-29").is_none());
    }

    #[test]
    fn ordinals_step_by_one_across_every_boundary() {
        for (one, next) in [("1999-12-31", "2000-01-01"), ("2000-02-28", "2000-02-29"), ("2027-02-28", "2027-03-01"), ("2099-12-31", "2100-01-01"), ("2100-02-28", "2100-03-01")] {
            let (one, next) = (Date::parse(one).unwrap(), Date::parse(next).unwrap());
            assert_eq!(next.ordinal(), one.ordinal() + 1, "{}", next.iso());
            assert!(one.is_before(&next) && !next.is_before(&one));
        }
        assert_eq!(Date::parse("1600-01-01").unwrap().ordinal(), 0);
    }
}
