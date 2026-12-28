//! Numbers for the charts of the statistics.

/// A new player has sung on one day only, and one column says nothing.
const DAYS_MIN: i64 = 7;
/// Up to this span every day has a column, then every month, then every year.
const DAYS_MAX: i64 = 31;
const MONTHS_MAX: i64 = 24;
/// Only the newest years find room.
const YEARS_MAX: usize = 24;
/// So many results of a singer make the line of the progress.
pub(super) const PROGRESS: usize = 40;
/// So many songs and singers stand in the overview.
pub(super) const TOP: usize = 5;

/// How many results there are, sung here and in UltraStar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    pub here: i64,
    pub ultrastar: i64,
}
impl Share {
    pub fn all(self) -> i64 {
        self.here + self.ultrastar
    }
    pub(super) fn add(&mut self, imported: bool, count: i64) {
        *if imported {
            &mut self.ultrastar
        } else {
            &mut self.here
        } += count;
    }
}
/// A day, a month without a day, or a year without a month.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i64,
    pub month: u8,
    pub day: u8,
}
impl Date {
    /// From the text `YYYY-MM-DD`.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        Some(Self { year, month, day })
    }
    /// Days since 1970-01-01, after Howard Hinnant's `days_from_civil`.
    fn number(self) -> i64 {
        let month = i64::from(self.month);
        let year = self.year - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let of_era = year.rem_euclid(400);
        let of_year = (153 * ((month + 9) % 12) + 2) / 5 + i64::from(self.day) - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }
    fn of_number(number: i64) -> Self {
        let number = number + 719_468;
        let era = number.div_euclid(146_097);
        let of_era = number.rem_euclid(146_097);
        let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let shifted = (5 * of_year + 2) / 153;
        let month = (shifted + 2) % 12 + 1;
        Self {
            year: year + era * 400 + i64::from(month <= 2),
            month: month as u8,
            day: (of_year - (153 * shifted + 2) / 5 + 1) as u8,
        }
    }
    fn months(self) -> i64 {
        self.year * 12 + i64::from(self.month) - 1
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Column {
    pub date: Date,
    pub results: Share,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Charts {
    /// Results per day, month or year without a gap, oldest first.
    pub activity: Vec<Column>,
    /// Results in every thousand of points, the last with 10,000.
    pub points: [Share; 10],
    /// The newest results of the chosen singer, oldest first.
    pub progress: Vec<(i64, i64)>,
    /// The largest number of the column "Played" over all pages of the table.
    pub most_played: i64,
}

/// One column for every day, month or year, whatever suits the time between the
/// first and the last day. `range` is the time that was asked for.
pub(super) fn activity(days: &[(Date, Share)], range: Option<(Date, Date)>) -> Vec<Column> {
    let found = days.first().zip(days.last());
    let Some((first, last)) = range.or(found.map(|(a, b)| (a.0, b.0))) else {
        return Vec::new();
    };
    if days.is_empty() {
        return Vec::new();
    }
    let (from, to) = (first.number(), last.number());
    let (columns, place): (Vec<Date>, fn(Date) -> Date) = if to - from <= DAYS_MAX {
        let from = from.min(to + 1 - DAYS_MIN);
        ((from..=to).map(Date::of_number).collect(), |day| day)
    } else if last.months() - first.months() < MONTHS_MAX {
        let month = |n: i64| Date {
            year: n.div_euclid(12),
            month: n.rem_euclid(12) as u8 + 1,
            day: 0,
        };
        let months = first.months()..=last.months();
        (months.map(month).collect(), |day| Date { day: 0, ..day })
    } else {
        let year = |year| Date {
            year,
            ..Default::default()
        };
        ((first.year..=last.year).map(year).collect(), |day| Date {
            year: day.year,
            ..Default::default()
        })
    };
    let columns = columns.into_iter().map(|date| Column {
        date,
        ..Default::default()
    });
    let mut columns: Vec<Column> = columns.collect();
    for (day, results) in days {
        if let Ok(i) = columns.binary_search_by_key(&place(*day), |column| column.date) {
            columns[i].results.here += results.here;
            columns[i].results.ultrastar += results.ultrastar;
        }
    }
    let old = columns.len().saturating_sub(YEARS_MAX);
    if columns[0].date.month == 0 {
        columns.drain(..old);
    }
    columns
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        Date::parse(text).unwrap()
    }
    fn sung(days: &[(&str, i64)]) -> Vec<(Date, Share)> {
        let share = |here| Share { here, ultrastar: 1 };
        days.iter().map(|(d, n)| (day(d), share(*n))).collect()
    }

    #[test]
    fn days_become_numbers_and_back() {
        for (text, number) in [
            ("1970-01-01", 0),
            ("2000-02-29", 11_016),
            ("2026-12-28", 20_815),
            ("1969-12-31", -1),
        ] {
            assert_eq!(day(text).number(), number, "{text}");
            assert_eq!(Date::of_number(number), day(text));
        }
        assert_eq!(Date::parse("soon"), None);
    }

    #[test]
    fn a_column_is_a_day_a_month_or_a_year() {
        let one = activity(&sung(&[("2026-03-02", 3)]), None);
        assert_eq!(one.len(), 7, "one column says nothing");
        assert_eq!(one[0].date, day("2026-02-24"));
        assert_eq!(one[6].results.all(), 4);

        let months = activity(&sung(&[("2025-11-30", 1), ("2026-02-01", 2)]), None);
        let all: Vec<_> = months.iter().map(|c| c.results.all()).collect();
        assert_eq!(all, [2, 0, 0, 3], "months without a song are there, too");
        assert_eq!((months[1].date.month, months[1].date.day), (12, 0));

        let years = sung(&[("2010-05-01", 1), ("2010-06-01", 1), ("2026-01-01", 2)]);
        let years = activity(&years, None);
        assert_eq!(years.len(), 17);
        assert_eq!(
            years[0].results,
            Share {
                here: 2,
                ultrastar: 2
            }
        );
        // A clock that was wrong once makes no room for a century.
        let old = activity(&sung(&[("1970-01-02", 1), ("2026-01-01", 2)]), None);
        assert_eq!((old.len(), old[23].date.year), (24, 2026));
    }

    #[test]
    fn the_time_that_was_asked_for_is_shown_whole() {
        let week = Some((day("2026-03-01"), day("2026-03-08")));
        let columns = activity(&sung(&[("2026-03-03", 1)]), week);
        assert_eq!((columns.len(), columns[2].results.all()), (8, 2));
        assert!(activity(&[], week).is_empty());
        assert!(activity(&[], None).is_empty());
    }
}
