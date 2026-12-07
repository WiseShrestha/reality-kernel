//! `rk run --max-runtime`: when the daemon stops an agent.

use std::time::{Duration, Instant};

use anyhow::{bail, Result};

/// The deadline of one agent run. The waiter in `server.rs` checks it on
/// every pass of its loop and, once it has passed, kills the agent's whole
/// cgroup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunLimit {
    limit: Duration,
    /// `None` when `start + limit` cannot be represented: never reached.
    deadline: Option<Instant>,
}

impl RunLimit {
    /// The limit `max_runtime_ms` from a `Run` request, counted from
    /// `start`. `None` means no limit; zero is refused, since an agent
    /// stopped before its first instruction would only look like a launch
    /// failure.
    pub fn from_request(max_runtime_ms: Option<u64>, start: Instant) -> Result<Option<Self>> {
        match max_runtime_ms {
            None => Ok(None),
            Some(0) => bail!("max runtime must be positive"),
            Some(ms) => {
                let limit = Duration::from_millis(ms);
                Ok(Some(Self {
                    limit,
                    deadline: start.checked_add(limit),
                }))
            }
        }
    }

    /// Whether the agent has run for its whole limit at `now`.
    pub fn expired(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|d| now >= d)
    }

    pub fn limit(&self) -> Duration {
        self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_limit_and_zero() {
        let now = Instant::now();
        assert_eq!(RunLimit::from_request(None, now).unwrap(), None);
        assert!(RunLimit::from_request(Some(0), now).is_err());
    }

    #[test]
    fn expires_at_the_deadline_not_before() {
        let start = Instant::now();
        let l = RunLimit::from_request(Some(2_000), start).unwrap().unwrap();
        assert_eq!(l.limit(), Duration::from_secs(2));
        assert!(!l.expired(start));
        assert!(!l.expired(start + Duration::from_millis(1_999)));
        assert!(l.expired(start + Duration::from_millis(2_000)));
        assert!(l.expired(start + Duration::from_secs(60)));
    }

    #[test]
    fn a_limit_past_the_clock_range_never_expires() {
        let start = Instant::now();
        let l = RunLimit::from_request(Some(u64::MAX), start)
            .unwrap()
            .unwrap();
        assert!(!l.expired(start + Duration::from_secs(10 * 365 * 86_400)));
    }
}
