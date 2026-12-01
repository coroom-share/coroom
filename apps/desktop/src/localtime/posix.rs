#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Day {
    Julian(u16),
    Zero(u16),
    Month(u8, u8, u8),
}

pub(crate) type Change = (Day, i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PosixTz {
    std: i64,
    dst: Option<(i64, Change, Change)>,
}

pub(crate) fn name(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_prefix('<') {
        let end = rest.find('>')?;
        return Some(&rest[end + 1..]);
    }
    let end = text
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(text.len());
    (end >= 3).then(|| &text[end..])
}

pub(crate) fn duration(text: &str) -> Option<(i64, &str)> {
    let (sign, text) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || c == ':'))
        .unwrap_or(text.len());
    let mut total = 0i64;
    let mut parts = text[..end].split(':');
    for unit in [3600, 60, 1] {
        match parts.next() {
            Some(part) if !part.is_empty() => total += part.parse::<i64>().ok()? * unit,
            Some(_) => return None,
            None => break,
        }
    }
    if total == 0 && !text[..end].starts_with('0') {
        return None;
    }
    Some((sign * total, &text[end..]))
}

pub(crate) fn rule(text: &str) -> Option<Change> {
    let (day, time) = match text.split_once('/') {
        Some((day, time)) => (day, duration(time).filter(|(_, rest)| rest.is_empty())?.0),
        None => (text, 2 * 3600),
    };
    let day = if let Some(n) = day.strip_prefix('J') {
        Day::Julian(n.parse().ok().filter(|n| (1..=365).contains(n))?)
    } else if let Some(m) = day.strip_prefix('M') {
        let mut parts = m.split('.').map(|part| part.parse::<u8>().ok());
        let (m, w, d) = (parts.next()??, parts.next()??, parts.next()??);
        ((1..=12).contains(&m) && (1..=5).contains(&w) && d <= 6).then_some(Day::Month(m, w, d))?
    } else {
        Day::Zero(day.parse().ok().filter(|n| *n <= 365)?)
    };
    Some((day, time))
}

pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn year_of(days: i64) -> i64 {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    yoe + era * 400 + i64::from(month <= 2)
}

pub(crate) fn leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub(crate) fn local_seconds(year: i64, (day, time): Change) -> i64 {
    let jan1 = days_from_civil(year, 1, 1);
    let days = match day {
        Day::Julian(n) => {
            let n = i64::from(n) - 1;
            jan1 + n + i64::from(leap(year) && n >= 59)
        }
        Day::Zero(n) => jan1 + i64::from(n),
        Day::Month(m, w, d) => {
            let first = days_from_civil(year, i64::from(m), 1);
            let weekday = (first + 4).rem_euclid(7);
            let mut day = 1 + (i64::from(d) - weekday).rem_euclid(7) + 7 * (i64::from(w) - 1);
            let next = if m == 12 {
                days_from_civil(year + 1, 1, 1)
            } else {
                days_from_civil(year, i64::from(m) + 1, 1)
            };
            while day > next - first {
                day -= 7;
            }
            first + day - 1
        }
    };
    days * 86_400 + time
}

impl PosixTz {
    pub fn parse(text: &str) -> Option<PosixTz> {
        let rest = name(text)?;
        let (std, rest) = duration(rest)?;
        let std = -std;
        if rest.is_empty() {
            return Some(PosixTz { std, dst: None });
        }
        let rest = name(rest)?;
        let (dst, rest) = match rest.as_bytes().first() {
            Some(b',') | None => (std + 3600, rest),
            Some(_) => {
                let (dst, rest) = duration(rest)?;
                (-dst, rest)
            }
        };
        let rules = rest.strip_prefix(',').unwrap_or("M3.2.0,M11.1.0");
        let (start, end) = rules.split_once(',')?;
        Some(PosixTz {
            std,
            dst: Some((dst, rule(start)?, rule(end)?)),
        })
    }

    pub fn offset(&self, unix_s: i64) -> i64 {
        let Some((dst, start, end)) = self.dst else {
            return self.std;
        };
        let year = year_of((unix_s + self.std).div_euclid(86_400));
        let starts = local_seconds(year, start) - self.std;
        let ends = local_seconds(year, end) - dst;
        let summer = if starts < ends {
            (starts..ends).contains(&unix_s)
        } else {
            unix_s >= starts || unix_s < ends
        };
        if summer { dst } else { self.std }
    }
}
