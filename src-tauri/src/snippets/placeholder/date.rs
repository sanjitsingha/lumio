//! `{date}`, `{time}`, `{datetime}` and `{day}`: now, moved by `offset`
//! ("+1d", "-3d", "+2y +5M", "+3h +30m") and written by `format`, in the
//! Unicode (TR35) date pattern letters Raycast uses: "dd MMM yyyy",
//! "EEEE", "h:mm a". Words go in quotes: "d MMM 'at' h:mm a".
//!
//! Names are English for now; `locale` only chooses the English way of
//! writing a date (en-US "Dec 5, 2026", en-GB "5 Dec 2026" with a 24-hour
//! clock, en-IN and the rest "5 Dec 2026").

use time::{Date, Month, PlainDateTime, SignedDuration};

use super::Placeholder;

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Date,
    Time,
    DateTime,
    Day,
}

/// The largest number an offset may move by, so the clock cannot overflow.
const MAX_STEP: i64 = 1_000_000;

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

pub fn render(kind: Kind, now: PlainDateTime, p: &Placeholder) -> Result<String, String> {
    p.only(&["offset", "format", "locale"])?;
    let pattern = match (p.attr("format"), p.attr("locale")) {
        (Some(_), Some(_)) => return Err(format!("{{{}}} takes a format or a locale, not both.", p.name)),
        (Some(format), None) => format,
        (None, locale) => default_pattern(kind, locale)?,
    };
    let when = match p.attr("offset") {
        Some(offset) => shift(now, offset)?,
        None => now,
    };
    format(when, pattern)
}

fn default_pattern(kind: Kind, locale: Option<&str>) -> Result<&'static str, String> {
    let locale = locale.map(|l| l.trim().to_ascii_lowercase().replace('_', "-"));
    let (date, time) = match locale.as_deref() {
        None | Some("en") => ("d MMM yyyy", "h:mm a"),
        Some("en-us") => ("MMM d, yyyy", "h:mm a"),
        Some("en-gb") => ("d MMM yyyy", "HH:mm"),
        Some(l) if l.starts_with("en-") => ("d MMM yyyy", "h:mm a"),
        Some(l) => return Err(format!("Dates are written in English for now: the locale “{l}” is not there yet.")),
    };
    Ok(match kind {
        Kind::Date => date,
        Kind::Time => time,
        Kind::DateTime => match (date, time) {
            ("MMM d, yyyy", _) => "MMM d, yyyy, h:mm a",
            (_, "HH:mm") => "d MMM yyyy, HH:mm",
            _ => "d MMM yyyy, h:mm a",
        },
        Kind::Day => "EEEE",
    })
}

/// `when` moved by an offset: parts such as `+1d` or `-3M`, separated by
/// spaces, applied left to right. Units: `m` minutes, `h` hours, `d` days,
/// `M` months and `y` years; a month or year later on the 31st is the last
/// day of a shorter month.
pub fn shift(mut when: PlainDateTime, offset: &str) -> Result<PlainDateTime, String> {
    let bad = || format!("“{offset}” is not an offset: write it like +1d, -3d, +2y +5M or +3h +30m.");
    let mut parts = 0;
    for part in offset.split_whitespace() {
        let (sign, rest) = match part.as_bytes().first() {
            Some(b'+') => (1, &part[1..]),
            Some(b'-') => (-1, &part[1..]),
            _ => return Err(bad()),
        };
        let unit = rest.chars().last().ok_or_else(bad)?;
        let digits = &rest[..rest.len() - unit.len_utf8()];
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        let n = digits.parse::<i64>().ok().filter(|n| *n <= MAX_STEP).ok_or_else(|| format!("“{part}” is too far."))? * sign;
        let moved = match unit {
            'm' => when.checked_add(SignedDuration::minutes(n)),
            'h' => when.checked_add(SignedDuration::hours(n)),
            'd' => when.checked_add(SignedDuration::days(n)),
            'M' => add_months(when, n),
            'y' => add_months(when, n * 12),
            _ => return Err(bad()),
        };
        when = moved.ok_or_else(|| format!("“{offset}” goes past the dates Lummo can count."))?;
        parts += 1;
    }
    if parts == 0 {
        return Err(bad());
    }
    Ok(when)
}

/// The same day `n` months on, or the month's last day when it is shorter.
fn add_months(when: PlainDateTime, n: i64) -> Option<PlainDateTime> {
    let date = when.date();
    let months = i64::from(date.year()) * 12 + i64::from(u8::from(date.month())) - 1 + n;
    let year = i32::try_from(months.div_euclid(12)).ok()?;
    let month = Month::try_from(u8::try_from(months.rem_euclid(12) + 1).ok()?).ok()?;
    let day = date.day().min(month.length(year));
    Some(Date::from_calendar_date(year, month, day).ok()?.with_time(when.time()))
}

/// Writes `when` by a TR35 pattern.
pub fn format(when: PlainDateTime, pattern: &str) -> Result<String, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            // '' is a quote; 'text' is text
            if chars.get(i + 1) == Some(&'\'') {
                out.push('\'');
                i += 2;
                continue;
            }
            i += 1;
            loop {
                match chars.get(i) {
                    None => return Err("A quote in the format is not closed: put words in quotes, like 'at'.".into()),
                    Some('\'') if chars.get(i + 1) == Some(&'\'') => {
                        out.push('\'');
                        i += 2;
                    }
                    Some('\'') => {
                        i += 1;
                        break;
                    }
                    Some(&ch) => {
                        out.push(ch);
                        i += 1;
                    }
                }
            }
        } else if c.is_ascii_alphabetic() {
            let mut n = 1;
            while chars.get(i + n) == Some(&c) {
                n += 1;
            }
            out.push_str(&field(when, c, n)?);
            i += n;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

/// One pattern field: `c` written `n` times.
fn field(when: PlainDateTime, c: char, n: usize) -> Result<String, String> {
    let (date, time) = (when.date(), when.time());
    let month = MONTHS[usize::from(u8::from(date.month())) - 1];
    let day = DAYS[usize::from(date.weekday().number_days_from_monday())];
    let hour12 = match time.hour() % 12 {
        0 => 12,
        h => h,
    };
    let number = |value: u8| if n == 1 { value.to_string() } else { format!("{value:02}") };
    Ok(match (c, n) {
        ('y', 2) => format!("{:02}", date.year().rem_euclid(100)),
        ('y', 1..=4) => format!("{:0n$}", date.year()),
        ('M' | 'L', 1 | 2) => number(u8::from(date.month())),
        ('M' | 'L', 3) => month[..3].to_string(),
        ('M' | 'L', 4) => month.to_string(),
        ('M' | 'L', 5) => month[..1].to_string(),
        ('d', 1 | 2) => number(date.day()),
        ('E', 1..=3) => day[..3].to_string(),
        ('E', 4) => day.to_string(),
        ('E', 5) => day[..1].to_string(),
        ('H', 1 | 2) => number(time.hour()),
        ('h', 1 | 2) => number(hour12),
        ('m', 1 | 2) => number(time.minute()),
        ('s', 1 | 2) => number(time.second()),
        ('a', 1..=3) => (if time.hour() < 12 { "AM" } else { "PM" }).to_string(),
        _ => {
            return Err(format!(
                "“{}” is not a date or time in a format: use yyyy, MMM, dd, EEEE, HH, h, mm, ss or a, and put words in quotes ('at').",
                c.to_string().repeat(n)
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::render::tests::morning;
    use super::super::{parse, Segment};
    use super::*;

    fn at(y: i32, m: Month, d: u8, h: u8, min: u8) -> PlainDateTime {
        Date::from_calendar_date(y, m, d).unwrap().with_hms(h, min, 0).unwrap()
    }

    fn written(source: &str, now: PlainDateTime) -> Result<String, String> {
        let segments = parse(source);
        let [Segment::Placeholder(p)] = segments.as_slice() else { panic!("{source}") };
        let kind = match p.name.as_str() {
            "date" => Kind::Date,
            "time" => Kind::Time,
            "datetime" => Kind::DateTime,
            _ => Kind::Day,
        };
        render(kind, now, p)
    }

    #[test]
    fn moves_by_offsets() {
        let now = at(2026, Month::December, 5, 9, 5);
        let moved = |offset: &str| shift(now, offset).unwrap();
        assert_eq!(moved("+1d"), at(2026, Month::December, 6, 9, 5));
        assert_eq!(moved("-3d"), at(2026, Month::December, 2, 9, 5));
        assert_eq!(moved("+2y +5M"), at(2029, Month::May, 5, 9, 5));
        assert_eq!(moved("+3h +30m"), at(2026, Month::December, 5, 12, 35));
        assert_eq!(moved("+1M"), at(2027, Month::January, 5, 9, 5));
        assert_eq!(moved("-12M"), at(2025, Month::December, 5, 9, 5));
        assert_eq!(moved(" +20h  -1d "), at(2026, Month::December, 5, 5, 5));
        for bad in ["", "1d", "+d", "+ 1d", "+1x", "+1D", "+1.5d", "+1d,", "++1d", "+99999999999d"] {
            assert!(shift(now, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_month_on_from_the_31st_is_the_month_end() {
        let jan31 = at(2026, Month::January, 31, 8, 0);
        assert_eq!(shift(jan31, "+1M").unwrap(), at(2026, Month::February, 28, 8, 0));
        assert_eq!(shift(at(2028, Month::January, 31, 8, 0), "+1M").unwrap(), at(2028, Month::February, 29, 8, 0));
        assert_eq!(shift(at(2028, Month::February, 29, 8, 0), "+1y").unwrap(), at(2029, Month::February, 28, 8, 0));
        assert_eq!(shift(at(2026, Month::March, 31, 8, 0), "-1M").unwrap(), at(2026, Month::February, 28, 8, 0));
        assert_eq!(shift(at(2026, Month::May, 31, 8, 0), "+1M").unwrap(), at(2026, Month::June, 30, 8, 0));
    }

    #[test]
    fn writes_every_pattern_letter() {
        let now = morning(); // Saturday 5 December 2026, 09:05:07
        let cases = [
            ("yyyy", "2026"),
            ("yy", "26"),
            ("y", "2026"),
            ("MMMM", "December"),
            ("MMM", "Dec"),
            ("MM", "12"),
            ("M", "12"),
            ("MMMMM", "D"),
            ("LLL", "Dec"),
            ("dd", "05"),
            ("d", "5"),
            ("EEEE", "Saturday"),
            ("EEE", "Sat"),
            ("E", "Sat"),
            ("EEEEE", "S"),
            ("HH", "09"),
            ("H", "9"),
            ("hh", "09"),
            ("h", "9"),
            ("mm", "05"),
            ("m", "5"),
            ("ss", "07"),
            ("s", "7"),
            ("a", "AM"),
            ("dd MMM yyyy", "05 Dec 2026"),
            ("dd-MM-yyyy", "05-12-2026"),
            ("EEEE, d MMMM 'at' h:mm a", "Saturday, 5 December at 9:05 AM"),
            ("'o''clock' ''", "o'clock '"),
            ("HH:mm:ss.", "09:05:07."),
        ];
        for (pattern, expected) in cases {
            assert_eq!(format(now, pattern).unwrap(), expected, "{pattern}");
        }
        let evening = at(2026, Month::December, 5, 0, 30);
        assert_eq!(format(evening, "h:mm a hh").unwrap(), "12:30 AM 12");
        assert_eq!(format(at(2026, Month::December, 5, 13, 0), "h a HH").unwrap(), "1 PM 13");
        for bad in ["Q", "ddd", "yyyyy", "'open", "hhh", "x"] {
            assert!(format(now, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn writes_each_kind_by_default_and_by_locale() {
        let now = morning();
        assert_eq!(written("{date}", now).unwrap(), "5 Dec 2026");
        assert_eq!(written("{time}", now).unwrap(), "9:05 AM");
        assert_eq!(written("{datetime}", now).unwrap(), "5 Dec 2026, 9:05 AM");
        assert_eq!(written("{day}", now).unwrap(), "Saturday");
        assert_eq!(written("{day offset=+1d}", now).unwrap(), "Sunday");
        assert_eq!(written("{date locale=en-US}", now).unwrap(), "Dec 5, 2026");
        assert_eq!(written("{datetime locale=\"en_GB\"}", now).unwrap(), "5 Dec 2026, 09:05");
        assert_eq!(written("{date locale=en-IN offset=-5d}", now).unwrap(), "30 Nov 2026");
        assert_eq!(written("{date format=\"dd MMM yyyy\" offset=\"+1M\"}", now).unwrap(), "05 Jan 2027");
        assert!(written("{date format=\"d\" locale=en-IN}", now).unwrap_err().contains("not both"));
        assert!(written("{date locale=hi-IN}", now).unwrap_err().contains("English"));
        assert!(written("{time offset=soon}", now).unwrap_err().contains("not an offset"));
    }
}
