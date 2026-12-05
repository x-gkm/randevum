#[macro_use]
mod sql;

mod auth;
mod config;
mod error;
mod routes;
mod state;
mod throttle;

#[cfg(test)]
mod tests;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;
use warp::Filter;

use crate::config::Config;
use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	tracing_subscriber::fmt()
		.with_env_filter(
			EnvFilter::try_from_default_env()
				.unwrap_or_else(|_| EnvFilter::new("randevum=info,warp=info")),
		)
		.init();

	let config = Config::from_env()?;

	let db = PgPoolOptions::new()
		.max_connections(10)
		.connect(&config.database_url)
		.await
		.context("could not connect to the database")?;
	sqlx::migrate!("./migrations")
		.run(&db)
		.await
		.context("database migration failed")?;
	auth::bootstrap_admin(&db, config.admin_password.clone()).await?;

	let state = AppState {
		cookie_secure: config.cookie_secure,
		behind_proxy: config.behind_proxy,
		..AppState::new(db, chrono::Duration::hours(config.session_ttl_hours))
	};
	if !state.cookie_secure {
		tracing::warn!("COOKIE_SECURE is off: session cookies will be sent over plain HTTP");
	}

	let api = routes::api(state);
	let app = if config.frontend_dist.join("index.html").is_file() {
		tracing::info!("serving frontend from {}", config.frontend_dist.display());
		api.or(routes::frontend(config.frontend_dist))
			.unify()
			.boxed()
	} else {
		tracing::warn!(
			"{} has no index.html; serving the API only (run `trunk build` in frontend/)",
			config.frontend_dist.display()
		);
		api
	};
	let app = app
		.recover(error::handle_rejection)
		.with(warp::trace::request());

	tracing::info!("listening on http://{}", config.bind_addr);
	warp::serve(app)
		.bind(config.bind_addr)
		.await
		.graceful(async {
			tokio::signal::ctrl_c().await.ok();
			tracing::info!("shutting down");
		})
		.run()
		.await;
	Ok(())
}
