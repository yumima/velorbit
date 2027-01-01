//! This computer's time zone at any date (R425). A ride planned in February for April starts at
//! the hour the rider chose, although the clocks change in between; Godot knows only the
//! offset of today.
#![allow(unsafe_code)] // small OS boundary: C's calendar functions, given only owned structures

use std::time::{Duration, SystemTime};

/// A date and time as clocks here show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    /// The year, e.g. 2027.
    pub year: i32,
    /// The month, 1 to 12.
    pub month: u8,
    /// The day of the month, from 1.
    pub day: u8,
    /// The hour, 0 to 23.
    pub hour: u8,
    /// The minute, 0 to 59.
    pub minute: u8,
}

/// C's `struct tm`: nine numbers everywhere, and on Unix an offset and a name after them.
#[repr(C)]
#[derive(Default)]
struct Calendar {
    second: i32,
    minute: i32,
    hour: i32,
    day: i32,
    month: i32,
    year: i32,
    weekday: i32,
    day_of_year: i32,
    summer_time: i32,
    /// Room for what the platform adds, never read.
    rest: [usize; 4],
}

#[cfg(unix)]
unsafe extern "C" {
    fn mktime(calendar: *mut Calendar) -> std::ffi::c_long;
    fn localtime_r(time: *const std::ffi::c_long, calendar: *mut Calendar) -> *mut Calendar;
}
#[cfg(windows)]
unsafe extern "C" {
    fn _mktime64(calendar: *mut Calendar) -> i64;
    fn _localtime64_s(calendar: *mut Calendar, time: *const i64) -> i32;
}

fn calendar(at: i64) -> Option<Calendar> {
    let mut calendar = Calendar::default();
    #[cfg(unix)]
    let known = {
        let at = std::ffi::c_long::try_from(at).ok()?;
        // SAFETY: both pointers are to live locals, and `Calendar` is at least C's structure.
        !unsafe { localtime_r(&raw const at, &raw mut calendar) }.is_null()
    };
    #[cfg(windows)]
    // SAFETY: as above.
    let known = unsafe { _localtime64_s(&raw mut calendar, &raw const at) } == 0;
    known.then_some(calendar)
}

impl LocalTime {
    /// What clocks here show at `at`; `None` for a date the system cannot tell.
    #[must_use]
    pub fn at(at: SystemTime) -> Option<Self> {
        let seconds = at.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
        let calendar = calendar(i64::try_from(seconds).ok()?)?;
        Some(Self {
            year: calendar.year.checked_add(1900)?,
            month: u8::try_from(calendar.month + 1).ok()?,
            day: u8::try_from(calendar.day).ok()?,
            hour: u8::try_from(calendar.hour).ok()?,
            minute: u8::try_from(calendar.minute).ok()?,
        })
    }

    /// When clocks here show this; `None` if they never do, as on 30 February or in the hour
    /// skipped when summer time begins.
    #[must_use]
    pub fn time(self) -> Option<SystemTime> {
        let mut calendar = Calendar {
            minute: i32::from(self.minute),
            hour: i32::from(self.hour),
            day: i32::from(self.day),
            month: i32::from(self.month) - 1,
            year: self.year.checked_sub(1900)?,
            // The system finds out whether summer time applies.
            summer_time: -1,
            ..Calendar::default()
        };
        #[cfg(unix)]
        #[allow(clippy::useless_conversion)] // C's long has 32 bits on some systems
        // SAFETY: the pointer is to a live local, and `Calendar` is at least C's structure.
        let seconds = i64::from(unsafe { mktime(&raw mut calendar) });
        #[cfg(windows)]
        // SAFETY: as above.
        let seconds = unsafe { _mktime64(&raw mut calendar) };
        let at = SystemTime::UNIX_EPOCH
            .checked_add(Duration::from_secs(u64::try_from(seconds).ok()?))?;
        (Self::at(at) == Some(self)).then_some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(year: i32, month: u8, day: u8, hour: u8) -> LocalTime {
        LocalTime {
            year,
            month,
            day,
            hour,
            minute: 30,
        }
    }

    #[test]
    fn a_chosen_time_is_the_one_shown_and_impossible_dates_have_none() {
        for (month, day) in [(1, 15), (7, 15), (12, 31)] {
            let chosen = local(2027, month, day, 19);
            assert_eq!(LocalTime::at(chosen.time().unwrap()), Some(chosen));
        }
        assert_eq!(local(2027, 2, 30, 19).time(), None);
        assert_eq!(local(2027, 13, 1, 19).time(), None);
    }

    /// Runs in a process of its own: a time zone is the whole process's.
    #[cfg(unix)]
    #[test]
    fn a_ride_after_the_clocks_change_starts_at_the_hour_chosen() {
        const ZONE: &str = "CET-1CEST,M3.5.0,M10.5.0/3";
        if std::env::var("TZ").as_deref() != Ok(ZONE) {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "local_time::tests::a_ride_after_the_clocks_change_starts_at_the_hour_chosen",
                ])
                .env("TZ", ZONE)
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let unix = |time: LocalTime| {
            let since = time.time()?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
            Some(since.as_secs())
        };
        // 18:30 and 17:30 UTC on 27 and 28 March 2027, the day summer time begins.
        let winter = unix(local(2027, 3, 27, 19)).unwrap();
        assert_eq!(winter, 1_806_172_200);
        assert_eq!(unix(local(2027, 3, 28, 19)), Some(winter + 23 * 3600));
        assert_eq!(unix(local(2027, 3, 28, 2)), None, "the skipped hour");
    }
}
