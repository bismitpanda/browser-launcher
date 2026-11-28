use std::ffi::OsString;
use std::time::{SystemTime, UNIX_EPOCH};

pub const SOURCE_DATE_EPOCH: &str = "SOURCE_DATE_EPOCH";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ClockError {
    #[error("{SOURCE_DATE_EPOCH} is {0:?}, not a whole number of seconds since 1970")]
    NotSeconds(String),
    #[error("the clock reads a time before 1970 or after 2106, which a package cannot record")]
    OutOfRange,
}

pub fn build_time_from(epoch: Option<OsString>, now: SystemTime) -> Result<u32, ClockError> {
    epoch.map_or_else(
        || {
            now.duration_since(UNIX_EPOCH)
                .ok()
                .and_then(|since| u32::try_from(since.as_secs()).ok())
                .ok_or(ClockError::OutOfRange)
        },
        |value| {
            let text = value.to_string_lossy();
            text.parse::<u32>()
                .map_err(|_| ClockError::NotSeconds(text.into_owned()))
        },
    )
}

pub fn build_time() -> Result<u32, ClockError> {
    build_time_from(std::env::var_os(SOURCE_DATE_EPOCH), SystemTime::now())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_source_date_epoch_is_taken_over_the_clock() {
        assert_eq!(
            build_time_from(Some("1767225600".into()), SystemTime::now()),
            Ok(1_767_225_600)
        );
    }

    #[test]
    fn without_a_source_date_epoch_the_clock_is_read() {
        assert_eq!(
            build_time_from(None, UNIX_EPOCH + Duration::from_secs(1_795_835_853)),
            Ok(1_795_835_853)
        );
    }

    #[test]
    fn a_source_date_epoch_that_is_not_seconds_is_refused() {
        assert_eq!(
            build_time_from(Some("yesterday".into()), SystemTime::now()),
            Err(ClockError::NotSeconds("yesterday".to_owned()))
        );
    }

    #[test]
    fn a_clock_before_1970_is_refused() {
        assert_eq!(
            build_time_from(None, UNIX_EPOCH - Duration::from_secs(1)),
            Err(ClockError::OutOfRange)
        );
    }
}
