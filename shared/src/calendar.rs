//! Days, counted from the first of January 1970.

/// The month and the day start at one. Returns nothing for years before 1970.
pub fn day_number(year: u64, month: u64, day: u64) -> Option<u64> {
    if year < 1970 || !(1..=12).contains(&month) || day == 0 {
        return None;
    }
    // Counting years from March puts the leap day at the end of each.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let leap_days = year / 4 - year / 100 + year / 400;
    let days = year * 365 + leap_days + (month * 153 + 2) / 5 + day - 1;
    // The first of January 1970, counted in the same way.
    days.checked_sub(719_468)
}

/// The year, month and day.
pub fn date_of(days: u64) -> (u64, u64, u64) {
    // The calendar repeats after 400 years, which have 146097 days.
    let shifted = days + 719_468;
    let (era, day) = (shifted / 146_097, shifted % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (year * 365 + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let is_next_year = month >= 10;
    (
        era * 400 + year + u64::from(is_next_year),
        if is_next_year { month - 9 } else { month + 3 },
        day - (153 * month + 2) / 5 + 1,
    )
}
