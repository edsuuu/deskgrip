//! Espera em passos curtos, para a parada caber no meio. O relógio vem de fora.

use std::time::Duration;

use crate::error::Error;

const STEP: Duration = Duration::from_millis(50);

pub fn pause(
    total: Duration,
    mut sleep: impl FnMut(Duration),
    mut check: impl FnMut() -> Result<(), Error>,
) -> Result<(), Error> {
    let mut left = total;
    while !left.is_zero() {
        check()?;
        let step = left.min(STEP);
        sleep(step);
        left -= step;
    }
    check()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Code;

    #[test]
    fn waits_the_whole_time_and_stops_in_the_middle() {
        let mut slept = Duration::ZERO;
        pause(Duration::from_millis(120), |step| slept += step, || Ok(())).unwrap();
        assert_eq!(slept, Duration::from_millis(120));

        let mut turns = 0;
        let stopped = pause(
            Duration::from_secs(60),
            |_| {},
            || {
                turns += 1;
                if turns == 3 {
                    return Err(Error::new(Code::Stopped, "parado"));
                }
                Ok(())
            },
        );
        assert_eq!(stopped.unwrap_err().code, Code::Stopped);
        assert_eq!(turns, 3);
    }
}
