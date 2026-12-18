//! A small in-memory rate limiter for the public analytics endpoints.
//!
//! The analytics ingestion endpoint is unauthenticated by design (it carries
//! only a pseudonymous installation id), so it is the one place an anonymous
//! client can write to the database. A sliding-window limiter per installation
//! id bounds how much a single client can write without pulling in a full
//! middleware stack or storing the client's IP address.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use crate::error::ApiError;

/// Event requests allowed per window and installation.
pub const EVENT_LIMIT: usize = 120;

/// Length of the rate-limit window.
pub const EVENT_WINDOW_MS: i64 = 60_000;

/// Above this many tracked keys the limiter drops idle ones, so the map stays
/// bounded even if a misbehaving client rotates installation ids.
const MAX_TRACKED_KEYS: usize = 10_000;

/// A sliding-window rate limiter keyed by an arbitrary string.
pub struct RateLimiter {
    /// Requests allowed inside one window.
    limit: usize,
    /// Window length in milliseconds.
    window_ms: i64,
    /// Recent request timestamps per key.
    hits: Mutex<HashMap<String, VecDeque<i64>>>,
}

impl RateLimiter {
    /// Create a limiter that allows `limit` requests per `window_ms`.
    pub fn new(limit: usize, window_ms: i64) -> Self {
        Self {
            limit,
            window_ms,
            hits: Mutex::new(HashMap::new()),
        }
    }

    /// Record one request for `key` at `now_ms`.
    ///
    /// Returns `Ok(())` while the request fits the budget, and
    /// [`ApiError::RateLimited`] once the budget for the current window is
    /// exhausted.
    pub fn check(&self, key: &str, now_ms: i64) -> Result<(), ApiError> {
        let cutoff = now_ms - self.window_ms;
        let mut hits = self
            .hits
            .lock()
            .expect("rate limiter mutex is never held across a panic");

        if hits.len() >= MAX_TRACKED_KEYS {
            hits.retain(|_, timestamps| timestamps.back().is_some_and(|t| *t > cutoff));
        }

        let window = hits.entry(key.to_string()).or_default();
        while window.front().is_some_and(|t| *t <= cutoff) {
            window.pop_front();
        }
        if window.len() >= self.limit {
            return Err(ApiError::RateLimited(
                "too many analytics requests; retry shortly".into(),
            ));
        }
        window.push_back(now_ms);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_up_to_the_limit_then_rejects() {
        let limiter = RateLimiter::new(3, 1_000);
        assert!(limiter.check("a", 0).is_ok());
        assert!(limiter.check("a", 1).is_ok());
        assert!(limiter.check("a", 2).is_ok());
        assert!(limiter.check("a", 3).is_err());
        // A different key has its own budget.
        assert!(limiter.check("b", 3).is_ok());
    }

    #[test]
    fn window_slides() {
        let limiter = RateLimiter::new(1, 1_000);
        assert!(limiter.check("a", 0).is_ok());
        assert!(limiter.check("a", 500).is_err());
        // Once the first hit falls out of the window a new one fits.
        assert!(limiter.check("a", 1_000).is_ok());
    }
}
