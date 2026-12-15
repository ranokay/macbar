//! Local wall-clock time for quiet hours.

use std::time::SystemTime;

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::settings::TimeOfDay;

/// The local hour and minute at `time`, from the system time zone rules.
/// Falls back to UTC when the system zone cannot be resolved.
pub fn local_time(time: SystemTime) -> TimeOfDay {
    let zone = TimeZone::try_system().unwrap_or(TimeZone::UTC);
    local_time_in(&zone, time)
}

fn local_time_in(zone: &TimeZone, time: SystemTime) -> TimeOfDay {
    let Ok(timestamp) = Timestamp::try_from(time) else {
        return TimeOfDay::MIDNIGHT;
    };
    let zoned = timestamp.to_zoned_datetime(zone.clone());
    let hour = u8::try_from(zoned.hour()).unwrap_or(0);
    let minute = u8::try_from(zoned.minute()).unwrap_or(0);
    TimeOfDay::new(hour, minute).unwrap_or(TimeOfDay::MIDNIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn uses_the_given_zones_offset() {
        let epoch = SystemTime::UNIX_EPOCH;
        assert_eq!(local_time_in(&TimeZone::UTC, epoch), TimeOfDay::MIDNIGHT);
        let west = TimeZone::fixed(jiff::tz::offset(-4));
        assert_eq!(
            local_time_in(&west, epoch),
            TimeOfDay::new(20, 0).expect("20:00")
        );
    }

    #[test]
    fn keeps_the_local_time_of_a_later_instant() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert!(TimeOfDay::new(0, 0).is_some());
        let local = local_time(time);
        assert!(local.minutes() < 24 * 60);
        assert_eq!(
            local_time_in(&TimeZone::UTC, time),
            TimeOfDay::new(22, 13).expect("22:13")
        );
    }
}
