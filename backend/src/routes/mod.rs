//! HTTP routes. Handlers return [`ApiResult`]; each module's `routes` builds the
//! filters, and [`api`] stitches them together under `/api`.

mod appointments;
mod clinic;
mod auth;
mod dashboard;
mod doctors;
mod patients;
mod users;

use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use warp::filters::BoxedFilter;
use warp::http::StatusCode;
use warp::reply::{Reply, Response};
use warp::{Filter, Rejection};

use crate::error::AppError;
use crate::state::AppState;

pub type ApiResult = Result<Response, AppError>;

/// Every JSON request body in this API is small.
const MAX_BODY_BYTES: u64 = 64 * 1024;

pub fn api(state: AppState) -> BoxedFilter<(Response,)> {
	let routes = auth::routes(state.clone())
		.or(users::routes(state.clone()))
		.unify()
		.or(patients::routes(state.clone()))
		.unify()
		.or(doctors::routes(state.clone()))
		.unify()
		.or(appointments::routes(state.clone()))
		.unify()
		.or(clinic::routes(state.clone()))
        .unify()
        .or(dashboard::routes(state))
		.unify();
	crate::auth::require_csrf_header()
		.and(routes)
		.map(Reply::into_response)
		.boxed()
}

/// Static frontend files, falling back to `index.html` for client-side routes.
/// Paths under `/api` are never answered with the SPA shell.
pub fn frontend(dist: PathBuf) -> BoxedFilter<(Response,)> {
	let not_api = warp::path::full()
		.and_then(|path: warp::path::FullPath| async move {
			let p = path.as_str();
			if p == "/api" || p.starts_with("/api/") {
				Err(warp::reject::not_found())
			} else {
				Ok(())
			}
		})
		.untuple_one();
	let index = dist.join("index.html");
	let files = warp::fs::dir(dist).map(Reply::into_response);
	let spa = warp::get()
		.and(warp::fs::file(index))
		.map(Reply::into_response);
	not_api.and(files.or(spa).unify()).boxed()
}

pub fn json_body<T: DeserializeOwned + Send>()
-> impl Filter<Extract = (T,), Error = Rejection> + Clone {
	warp::body::content_length_limit(MAX_BODY_BYTES).and(warp::body::json())
}

pub fn ok<T: Serialize>(value: &T) -> ApiResult {
	Ok(warp::reply::json(value).into_response())
}

pub fn created<T: Serialize>(value: &T) -> ApiResult {
	Ok(warp::reply::with_status(warp::reply::json(value), StatusCode::CREATED).into_response())
}

pub fn no_content() -> ApiResult {
	Ok(StatusCode::NO_CONTENT.into_response())
}

/// Maps a shared-crate validation error to a 400.
pub fn validate(result: Result<(), String>) -> Result<(), AppError> {
	result.map_err(AppError::BadRequest)
}

/// Escapes `%`, `_` and `\` for use inside an `ILIKE` pattern.
pub fn like_pattern(query: &str) -> String {
	let mut out = String::with_capacity(query.len() + 2);
	out.push('%');
	for c in query.chars() {
		if matches!(c, '%' | '_' | '\\') {
			out.push('\\');
		}
		out.push(c);
	}
	out.push('%');
	out
}

/// Today's date in the server's local time zone, which is the clinic's.
pub fn today() -> chrono::NaiveDate {
	chrono::Local::now().date_naive()
}

#[cfg(test)]
mod tests {
	use super::like_pattern;

	#[test]
	fn like_pattern_escapes_wildcards() {
		assert_eq!(like_pattern("ali"), "%ali%");
		assert_eq!(like_pattern("50%_\\"), "%50\\%\\_\\\\%");
	}
}
