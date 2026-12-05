use std::convert::Infallible;
use std::sync::Arc;

use sqlx::PgPool;
use warp::Filter;

use crate::throttle::{Limits, LoginThrottle};

#[derive(Clone)]
pub struct AppState {
	pub db: PgPool,
	pub session_ttl: chrono::Duration,
	/// Adds `Secure` to the session cookie. Browsers accept secure cookies on
	/// `http://localhost`, so this stays on except for plain-HTTP deployments.
	pub cookie_secure: bool,
	/// Take the client IP from the last `X-Forwarded-For` entry (set by a
	/// reverse proxy) instead of the TCP peer address.
	pub behind_proxy: bool,
	pub login_throttle: Arc<LoginThrottle>,
}

impl AppState {
	pub fn new(db: PgPool, session_ttl: chrono::Duration) -> Self {
		Self {
			db,
			session_ttl,
			cookie_secure: true,
			behind_proxy: false,
			login_throttle: Arc::new(LoginThrottle::new(Limits::default())),
		}
	}
}

pub fn with_state(
	state: AppState,
) -> impl Filter<Extract = (AppState,), Error = Infallible> + Clone {
	warp::any().map(move || state.clone())
}
