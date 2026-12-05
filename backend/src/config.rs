use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, Result};

pub struct Config {
	pub database_url: String,
	pub bind_addr: SocketAddr,
	/// Directory with the built frontend (`trunk build` output). Served with an
	/// SPA fallback to `index.html`; skipped if it does not exist.
	pub frontend_dist: PathBuf,
	pub session_ttl_hours: i64,
	/// Password for the initial `admin` account, used only when the users table
	/// is empty. If unset, a random one is generated and logged once.
	pub admin_password: Option<String>,
	pub cookie_secure: bool,
	pub behind_proxy: bool,
}

impl Config {
	pub fn from_env() -> Result<Self> {
		Ok(Self {
			database_url: std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?,
			bind_addr: env_or("BIND_ADDR", "127.0.0.1:3000")
				.parse()
				.context("BIND_ADDR must be a socket address like 127.0.0.1:3000")?,
			frontend_dist: env_or("FRONTEND_DIST", "frontend/dist").into(),
			session_ttl_hours: env_or("SESSION_TTL_HOURS", "12")
				.parse()
				.context("SESSION_TTL_HOURS must be an integer")?,
			admin_password: std::env::var("RANDEVUM_ADMIN_PASSWORD")
				.ok()
				.filter(|s| !s.is_empty()),
			cookie_secure: env_bool("COOKIE_SECURE", true)?,
			behind_proxy: env_bool("BEHIND_PROXY", false)?,
		})
	}
}

fn env_or(key: &str, default: &str) -> String {
	std::env::var(key).unwrap_or_else(|_| default.to_owned())
}

fn env_bool(key: &str, default: bool) -> Result<bool> {
	match std::env::var(key) {
		Err(_) => Ok(default),
		Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
			"1" | "true" | "yes" | "on" => Ok(true),
			"0" | "false" | "no" | "off" => Ok(false),
			_ => anyhow::bail!("{key} must be true or false"),
		},
	}
}
