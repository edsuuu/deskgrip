//! Espera em passos curtos, para a parada caber no meio. O relógio vem de fora.

use std::time::Duration;

use crate::error::{Code, Error};

const STEP: Duration = Duration::from_millis(50);
/// De quanto em quanto tempo `wait` olha de novo.
const POLL: Duration = Duration::from_millis(100);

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

/// Olha até `probe` dizer que sim e devolve quanto passou. A última olhada é no
/// fim do prazo; a parada é conferida por `probe`.
pub fn until(
    limit: Duration,
    now: impl Fn() -> Duration,
    mut sleep: impl FnMut(Duration),
    mut probe: impl FnMut() -> Result<bool, Error>,
) -> Result<Duration, Error> {
    loop {
        let started = now();
        if probe()? {
            return Ok(now());
        }
        if started >= limit {
            return Err(Error::new(
                Code::Timeout,
                format!("o prazo de {} ms acabou", limit.as_millis()),
            ));
        }
        sleep(POLL.min(limit.saturating_sub(now())));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Espera por algo que acontece em `ready`, com cada olhada demorando `cost`.
    fn wait(limit: u64, ready: u64, cost: u64) -> (Result<Duration, Error>, u64) {
        let clock = Cell::new(Duration::ZERO);
        let pass = |time: Duration| clock.set(clock.get() + time);
        let result = until(
            Duration::from_millis(limit),
            || clock.get(),
            pass,
            || {
                let seen = clock.get() >= Duration::from_millis(ready);
                pass(Duration::from_millis(cost));
                Ok(seen)
            },
        );
        (result, clock.get().as_millis() as u64)
    }

    #[test]
    fn returns_after_the_event_and_never_before() {
        for (ready, cost) in [(0, 0), (1000, 0), (1030, 0), (1000, 70), (4990, 0)] {
            let took = wait(5000, ready, cost).0.unwrap().as_millis() as u64;
            assert!(
                (ready..=ready + 100 + 2 * cost).contains(&took),
                "{ready}: {took}"
            );
        }
    }

    #[test]
    fn gives_up_at_the_deadline() {
        for cost in [0, 30] {
            let (result, clock) = wait(1000, 9000, cost);
            assert_eq!(result.unwrap_err().code, Code::Timeout);
            assert!((1000..=1000 + 2 * cost).contains(&clock), "{clock}");
        }
        assert!(wait(0, 0, 0).0.is_ok(), "com prazo zero ainda olha uma vez");
    }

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
