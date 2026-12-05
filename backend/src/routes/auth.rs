use std::net::IpAddr;

use chrono::Utc;
use randevum_shared::{
	ChangePasswordRequest, LoginRequest, LoginResponse, User, validate_password,
};
use warp::Filter;
use warp::filters::BoxedFilter;
use warp::http::header::SET_COOKIE;
use warp::reply::Reply;

use super::{ApiResult, json_body, ok, validate};
use crate::auth::{self, AuthUser, client_ip, with_auth};
use crate::error::AppError;
use crate::state::{AppState, with_state};

pub fn routes(state: AppState) -> BoxedFilter<(ApiResult,)> {
	let login = warp::path!("api" / "auth" / "login")
		.and(warp::post())
		.and(json_body())
		.and(client_ip(state.clone()))
		.and(with_state(state.clone()))
		.then(login);
	let logout = warp::path!("api" / "auth" / "logout")
		.and(warp::post())
		.and(with_auth(state.clone()))
		.and(with_state(state.clone()))
		.then(logout);
	let me = warp::path!("api" / "auth" / "me")
		.and(warp::get())
		.and(with_auth(state.clone()))
		.then(me);
	let password = warp::path!("api" / "auth" / "password")
		.and(warp::post())
		.and(json_body())
		.and(with_auth(state.clone()))
		.and(with_state(state))
		.then(change_password);
	login
		.or(logout)
		.unify()
		.or(me)
		.unify()
		.or(password)
		.unify()
		.boxed()
}

#[derive(sqlx::FromRow)]
struct UserWithHash {
	#[sqlx(flatten)]
	user: User,
	password_hash: String,
}

async fn login(req: LoginRequest, ip: Option<IpAddr>, s: AppState) -> ApiResult {
	let username = req.username.trim().to_owned();
	// Checked before hashing so a blocked client cannot burn CPU either.
	if let Err(retry_after) = s.login_throttle.check(ip, &username) {
		tracing::warn!(user = %username, ?ip, "login throttled");
		return Err(AppError::TooManyRequests(retry_after));
	}

	let found = sqlx::query_as::<_, UserWithHash>(concat!(
		"SELECT ",
		user_columns!(),
		", u.password_hash FROM users u WHERE u.username = $1"
	))
	.bind(&username)
	.fetch_optional(&s.db)
	.await?;

	let (user, hash) = match found {
		Some(f) => (Some(f.user), Some(f.password_hash)),
		None => (None, None),
	};
	let user = match (auth::verify_password(req.password, hash).await?, user) {
		(true, Some(user)) => user,
		_ => {
			s.login_throttle.record_failure(ip, &username);
			tracing::info!(user = %username, ?ip, "failed login");
			return Err(AppError::BadRequest("Invalid username or password".into()));
		}
	};
	s.login_throttle.record_success(ip, &username);

	let token = auth::new_token();
	let mut tx = s.db.begin().await?;
	sqlx::query("DELETE FROM sessions WHERE expires_at <= now()")
		.execute(&mut *tx)
		.await?;
	sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES ($1, $2, $3)")
		.bind(auth::hash_token(&token))
		.bind(user.id)
		.bind(Utc::now() + s.session_ttl)
		.execute(&mut *tx)
		.await?;
	tx.commit().await?;

	tracing::info!(user = %user.username, "login");
	let mut resp = ok(&LoginResponse { user })?;
	resp.headers_mut().insert(
		SET_COOKIE,
		auth::session_cookie(&token, &s)
			.parse()
			.map_err(AppError::internal)?,
	);
	Ok(resp)
}

async fn logout(auth: AuthUser, s: AppState) -> ApiResult {
	sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
		.bind(&auth.token_hash)
		.execute(&s.db)
		.await?;
	let mut resp = warp::http::StatusCode::NO_CONTENT.into_response();
	resp.headers_mut().insert(
		SET_COOKIE,
		auth::clear_session_cookie(&s)
			.parse()
			.map_err(AppError::internal)?,
	);
	Ok(resp)
}

async fn me(auth: AuthUser) -> ApiResult {
	ok(&auth.user)
}

async fn change_password(req: ChangePasswordRequest, auth: AuthUser, s: AppState) -> ApiResult {
	validate(validate_password(&req.new_password))?;
	let (current_hash,): (String,) =
		sqlx::query_as("SELECT password_hash FROM users WHERE id = $1")
			.bind(auth.user.id)
			.fetch_one(&s.db)
			.await?;
	if !auth::verify_password(req.current_password, Some(current_hash)).await? {
		return Err(AppError::BadRequest("Current password is incorrect".into()));
	}
	let new_hash = auth::hash_password(req.new_password).await?;

	// Changing the password signs out every other session of this user.
	let mut tx = s.db.begin().await?;
	sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
		.bind(new_hash)
		.bind(auth.user.id)
		.execute(&mut *tx)
		.await?;
	sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND token_hash <> $2")
		.bind(auth.user.id)
		.bind(&auth.token_hash)
		.execute(&mut *tx)
		.await?;
	tx.commit().await?;
	super::no_content()
}
