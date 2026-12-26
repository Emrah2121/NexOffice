//! Serial dates. Day 1 is 1 January 1900, and like Excel the year 1900 wrongly has a
//! 29 February (serial 60). Workbooks may instead count from 1904.

pub const SHIFT_1904: f64 = 1462.0;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Unix day of serial 0 (30 December 1899).
const EPOCH: i64 = -25_569;

/// Serial of a date. Month and day may be out of range, as in `DATE(2026,14,0)`.
pub fn serial(year: i64, month: i64, day: i64) -> f64 {
    let months = year * 12 + month - 1;
    let days = days_from_civil(months.div_euclid(12), months.rem_euclid(12) + 1, 1) + day - 1;
    let serial = days - EPOCH;
    (if serial < 61 { serial - 1 } else { serial }) as f64
}

/// Year, month and day of a serial.
pub fn civil(serial: f64) -> (i64, u32, u32) {
    let day = serial.floor() as i64;
    match day {
        60 => (1900, 2, 29),
        0 => (1900, 1, 0),
        d if d < 60 => civil_from_days(d + 1 + EPOCH),
        d => civil_from_days(d + EPOCH),
    }
}

/// 0 for Sunday to 6 for Saturday.
pub fn weekday(serial: f64) -> u32 {
    (serial.floor() as i64 + 6).rem_euclid(7) as u32
}

pub fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn add_months(serial_value: f64, months: i64) -> f64 {
    let (y, m, d) = civil(serial_value);
    let total = y * 12 + i64::from(m) - 1 + months;
    let (year, month) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let day = d.min(days_in_month(year, month as u32));
    serial(year, month, i64::from(day))
}

/// The current local time as a serial, from the seconds since 1970 plus the zone offset.
static LOCAL_OFFSET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Tells `NOW` and `TODAY` how many seconds local time is ahead of UTC.
pub fn set_local_offset(seconds: i32) {
    LOCAL_OFFSET.store(seconds, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn local_offset() -> f64 {
    f64::from(LOCAL_OFFSET.load(std::sync::atomic::Ordering::Relaxed))
}

pub fn from_unix(seconds: f64) -> f64 {
    seconds / 86_400.0 - EPOCH as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_serials() {
        for (date, value) in [
            ((1900, 1, 1), 1.0),
            ((1900, 2, 28), 59.0),
            ((1900, 3, 1), 61.0),
            ((2000, 1, 1), 36526.0),
            ((2026, 12, 26), 46382.0),
        ] {
            assert_eq!(serial(date.0, date.1, date.2), value);
            assert_eq!(civil(value), (date.0, date.1 as u32, date.2 as u32));
        }
        assert_eq!(civil(60.0), (1900, 2, 29));
        assert_eq!(serial(2026, 14, 0), serial(2027, 1, 31));
        assert_eq!(weekday(serial(2026, 12, 26)), 6);
        assert_eq!(add_months(serial(2026, 1, 31), 1), serial(2026, 2, 28));
    }
}
