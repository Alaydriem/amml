// UTC time text from the system clock or a Unix time in milliseconds.
pub struct IsoTime;

impl IsoTime {
    pub fn now_millis() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0)
    }

    pub fn now() -> String {
        Self::from_unix_millis(Self::now_millis())
    }

    // RFC 3339 with milliseconds: YYYY-MM-DDTHH:MM:SS.mmmZ
    pub fn from_unix_millis(ms: u64) -> String {
        let seconds = ms / 1_000;
        let (year, month, day) = Self::civil(seconds / 86_400);
        let in_day = seconds % 86_400;
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
            in_day / 3_600,
            in_day % 3_600 / 60,
            in_day % 60,
            ms % 1_000
        )
    }

    // YYYY-MM-DD
    pub fn date_from_unix_millis(ms: u64) -> String {
        let (year, month, day) = Self::civil(ms / 86_400_000);
        format!("{year:04}-{month:02}-{day:02}")
    }

    // days since 1970-01-01 to a (year, month, day) in the proleptic Gregorian calendar
    fn civil(days: u64) -> (i64, u32, u32) {
        let shifted = days as i64 + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_index = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
        let month = (if month_index < 10 { month_index + 3 } else { month_index - 9 }) as u32;
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        (year, month, day)
    }
}
