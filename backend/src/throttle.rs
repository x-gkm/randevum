//! In-memory brute-force protection for the login endpoint.
//!
//! Failures are counted in fixed windows under two keys:
//! - client IP + username: a guesser gets a few tries at one account, while
//!   other people (or the real user from another address) are unaffected;
//! - client IP alone: caps password spraying across many usernames.
//!
//! State is per process, which is fine for a single clinic server.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Entries are pruned once the map grows past this many keys.
const PRUNE_THRESHOLD: usize = 10_000;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
	pub per_account: u32,
	pub per_ip: u32,
	pub window: Duration,
}

impl Default for Limits {
	fn default() -> Self {
		Self {
			per_account: 5,
			per_ip: 20,
			window: Duration::from_secs(15 * 60),
		}
	}
}

#[derive(Debug, Clone, Copy)]
struct Window {
	failures: u32,
	started: Instant,
}

pub struct LoginThrottle {
	limits: Limits,
	windows: Mutex<HashMap<String, Window>>,
}

impl LoginThrottle {
	pub fn new(limits: Limits) -> Self {
		Self {
			limits,
			windows: Mutex::new(HashMap::new()),
		}
	}

	fn keys(ip: Option<IpAddr>, username: &str) -> (String, String) {
		let ip = ip.map_or_else(|| "unknown".to_owned(), |ip| ip.to_string());
		let account = format!("acct:{ip}:{}", username.trim().to_lowercase());
		(account, format!("ip:{ip}"))
	}

	/// `Err(retry_after)` if this client must wait before trying again.
	pub fn check(&self, ip: Option<IpAddr>, username: &str) -> Result<(), Duration> {
		self.check_at(ip, username, Instant::now())
	}

	pub fn record_failure(&self, ip: Option<IpAddr>, username: &str) {
		self.record_failure_at(ip, username, Instant::now());
	}

	/// A successful login clears that account's counter (not the IP's).
	pub fn record_success(&self, ip: Option<IpAddr>, username: &str) {
		let (account, _) = Self::keys(ip, username);
		self.windows.lock().unwrap().remove(&account);
	}

	fn check_at(&self, ip: Option<IpAddr>, username: &str, now: Instant) -> Result<(), Duration> {
		let (account, ip_key) = Self::keys(ip, username);
		let windows = self.windows.lock().unwrap();
		let blocked = |key: &str, limit: u32| {
			windows.get(key).and_then(|w| {
				let elapsed = now.duration_since(w.started);
				(elapsed < self.limits.window && w.failures >= limit)
					.then(|| self.limits.window - elapsed)
			})
		};
		match (
			blocked(&account, self.limits.per_account),
			blocked(&ip_key, self.limits.per_ip),
		) {
			(None, None) => Ok(()),
			(a, b) => Err(a.into_iter().chain(b).max().unwrap_or_default()),
		}
	}

	fn record_failure_at(&self, ip: Option<IpAddr>, username: &str, now: Instant) {
		let (account, ip_key) = Self::keys(ip, username);
		let window = self.limits.window;
		let mut windows = self.windows.lock().unwrap();
		if windows.len() > PRUNE_THRESHOLD {
			windows.retain(|_, w| now.duration_since(w.started) < window);
		}
		for key in [account, ip_key] {
			let w = windows.entry(key).or_insert(Window {
				failures: 0,
				started: now,
			});
			if now.duration_since(w.started) >= window {
				*w = Window {
					failures: 0,
					started: now,
				};
			}
			w.failures += 1;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn throttle() -> LoginThrottle {
		LoginThrottle::new(Limits {
			per_account: 3,
			per_ip: 5,
			window: Duration::from_secs(60),
		})
	}

	const IP: Option<IpAddr> = Some(IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, 1)));
	const OTHER_IP: Option<IpAddr> = Some(IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, 2)));

	#[test]
	fn blocks_an_account_after_repeated_failures() {
		let t = throttle();
		let now = Instant::now();
		for _ in 0..3 {
			assert!(t.check_at(IP, "admin", now).is_ok());
			t.record_failure_at(IP, "admin", now);
		}
		let wait = t.check_at(IP, "Admin ", now).unwrap_err();
		assert_eq!(wait, Duration::from_secs(60));
		// Same account from another address, and another account here, still work.
		assert!(t.check_at(OTHER_IP, "admin", now).is_ok());
		assert!(t.check_at(IP, "reception", now).is_ok());
	}

	#[test]
	fn window_expires() {
		let t = throttle();
		let now = Instant::now();
		for _ in 0..3 {
			t.record_failure_at(IP, "admin", now);
		}
		let later = now + Duration::from_secs(61);
		assert!(t.check_at(IP, "admin", later).is_ok());
		// A failure after expiry starts a fresh window.
		t.record_failure_at(IP, "admin", later);
		assert!(t.check_at(IP, "admin", later).is_ok());
	}

	#[test]
	fn caps_spraying_from_one_ip() {
		let t = throttle();
		let now = Instant::now();
		for i in 0..5 {
			t.record_failure_at(IP, &format!("user{i}"), now);
		}
		assert!(t.check_at(IP, "someone-new", now).is_err());
		assert!(t.check_at(OTHER_IP, "someone-new", now).is_ok());
	}

	#[test]
	fn success_clears_the_account_counter() {
		let t = throttle();
		let now = Instant::now();
		for _ in 0..2 {
			t.record_failure_at(IP, "admin", now);
		}
		t.record_success(IP, "admin");
		for _ in 0..2 {
			t.record_failure_at(IP, "admin", now);
		}
		assert!(t.check_at(IP, "admin", now).is_ok());
	}
}
