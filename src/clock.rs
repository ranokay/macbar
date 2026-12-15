//! Local wall-clock time for quiet hours.

use std::time::SystemTime;

use crate::settings::TimeOfDay;

/// The local hour and minute at `time`, from the system time zone rules.
pub fn local_time(time: SystemTime) -> TimeOfDay {
    let seconds = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => libc::time_t::try_from(duration.as_secs()).unwrap_or(libc::time_t::MAX),
        Err(err) => libc::time_t::try_from(err.duration().as_secs())
            .map_or(libc::time_t::MIN, |seconds| -seconds),
    };
    // SAFETY: localtime_r writes only the caller's `tm` and is thread-safe; zeroing it is valid.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `seconds` and `&mut tm` are valid for the call.
    if unsafe { libc::localtime_r(&seconds, &mut tm) }.is_null() {
        return TimeOfDay::MIDNIGHT;
    }
    let hour = u8::try_from(tm.tm_hour.clamp(0, 23)).unwrap_or(0);
    let minute = u8::try_from(tm.tm_min.clamp(0, 59)).unwrap_or(0);
    TimeOfDay::new(hour, minute).unwrap_or(TimeOfDay::MIDNIGHT)
}
