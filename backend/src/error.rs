use std::convert::Infallible;

use randevum_shared::ErrorBody;
use warp::Rejection;
use warp::http::StatusCode;
use warp::reply::{Reply, Response};

/// Every failure a handler can produce. It is both a `Reply` (handlers return
/// `Result<_, AppError>` directly) and a `Reject` (filters such as auth reject
/// with it and `handle_rejection` renders it).
#[derive(Debug, Clone)]
pub enum AppError {
	BadRequest(String),
	Unauthorized,
	Forbidden,
	NotFound,
	Conflict(String),
	/// Too many failed logins; the client may retry after this long.
	TooManyRequests(std::time::Duration),
	Internal(String),
}

impl AppError {
	pub fn internal(err: impl std::fmt::Display) -> Self {
		Self::Internal(err.to_string())
	}

	fn status(&self) -> StatusCode {
		match self {
			Self::BadRequest(_) => StatusCode::BAD_REQUEST,
			Self::Unauthorized => StatusCode::UNAUTHORIZED,
			Self::Forbidden => StatusCode::FORBIDDEN,
			Self::NotFound => StatusCode::NOT_FOUND,
			Self::Conflict(_) => StatusCode::CONFLICT,
			Self::TooManyRequests(_) => StatusCode::TOO_MANY_REQUESTS,
			Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
		}
	}

	fn message(&self) -> String {
		match self {
			Self::BadRequest(m) | Self::Conflict(m) => m.clone(),
			Self::Unauthorized => "Authentication required".into(),
			Self::Forbidden => "You do not have permission to do that".into(),
			Self::NotFound => "Not found".into(),
			Self::TooManyRequests(wait) => format!(
				"Too many failed sign-in attempts. Try again in {} minutes.",
				wait.as_secs().div_ceil(60).max(1)
			),
			// Never leak internals to the client; they are logged instead.
			Self::Internal(_) => "Internal server error".into(),
		}
	}
}

impl warp::reject::Reject for AppError {}

impl Reply for AppError {
	fn into_response(self) -> Response {
		if let Self::Internal(detail) = &self {
			tracing::error!("internal error: {detail}");
		}
		let mut resp = error_response(self.status(), self.message());
		if let Self::TooManyRequests(wait) = self {
			resp.headers_mut().insert(
				warp::http::header::RETRY_AFTER,
				wait.as_secs().max(1).into(),
			);
		}
		resp
	}
}

impl From<sqlx::Error> for AppError {
	fn from(err: sqlx::Error) -> Self {
		use sqlx::error::ErrorKind;

		match &err {
			sqlx::Error::RowNotFound => return Self::NotFound,
			sqlx::Error::Database(db) => {
				let constraint = db.constraint().unwrap_or_default();
				match db.kind() {
					ErrorKind::UniqueViolation => {
						return Self::Conflict(match constraint {
							"users_username_key" => "That username is already taken".into(),
							"patients_national_id_key" => {
								"A patient with that national ID already exists".into()
							}
							_ => "A record with those details already exists".into(),
						});
					}
					ErrorKind::CheckViolation => {
						return Self::BadRequest("The submitted values are not allowed".into());
					}
					_ => {}
				}
				// These have no ErrorKind of their own in sqlx.
				match db.code().as_deref() {
					// foreign_key_violation / restrict_violation (`ON DELETE RESTRICT`).
					// Handlers check references before inserting, so in practice
					// this is a delete of something that still has appointments.
					Some("23503" | "23001") => {
						return Self::Conflict(match constraint {
							"appointments_patient_id_fkey" => {
								"This patient has appointments and cannot be deleted".into()
							}
							"appointments_doctor_id_fkey" => {
								"This doctor has appointments and cannot be deleted; \
								 mark them inactive instead"
									.into()
							}
							_ => "The record is referenced by other records".into(),
						});
					}
					// exclusion_violation: `appointments_no_overlap`.
					Some("23P01") => {
						return Self::Conflict(
							"The doctor already has an appointment that overlaps this time".into(),
						);
					}
					_ => {}
				}
			}
			_ => {}
		}
		Self::internal(err)
	}
}

pub fn error_response(status: StatusCode, message: impl Into<String>) -> Response {
	let body = ErrorBody {
		error: message.into(),
	};
	warp::reply::with_status(warp::reply::json(&body), status).into_response()
}

/// Turns any rejection that escaped the route tree into a JSON error.
pub async fn handle_rejection(err: Rejection) -> Result<Response, Infallible> {
	if let Some(app) = err.find::<AppError>() {
		return Ok(app.clone().into_response());
	}
	if err.is_not_found() {
		return Ok(error_response(StatusCode::NOT_FOUND, "Not found"));
	}
	if let Some(e) = err.find::<warp::filters::body::BodyDeserializeError>() {
		return Ok(error_response(
			StatusCode::BAD_REQUEST,
			format!("Invalid request body: {e}"),
		));
	}
	if let Some(e) = err.find::<warp::reject::InvalidQuery>() {
		return Ok(error_response(StatusCode::BAD_REQUEST, e.to_string()));
	}
	if err.find::<warp::reject::PayloadTooLarge>().is_some() {
		return Ok(error_response(
			StatusCode::PAYLOAD_TOO_LARGE,
			"Request body too large",
		));
	}
	if err.find::<warp::reject::UnsupportedMediaType>().is_some() {
		return Ok(error_response(
			StatusCode::UNSUPPORTED_MEDIA_TYPE,
			"Expected a JSON body",
		));
	}
	if err.find::<warp::reject::MethodNotAllowed>().is_some() {
		return Ok(error_response(
			StatusCode::METHOD_NOT_ALLOWED,
			"Method not allowed",
		));
	}
	tracing::error!("unhandled rejection: {err:?}");
	Ok(error_response(
		StatusCode::INTERNAL_SERVER_ERROR,
		"Internal server error",
	))
}
