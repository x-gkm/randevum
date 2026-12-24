use std::net::{IpAddr, SocketAddr};
use std::sync::LazyLock;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use randevum_shared::{Role, User};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use warp::http::Method;
use warp::{Filter, Rejection};

use crate::error::AppError;
use crate::state::AppState;

/// The authenticated caller of a request.
#[derive(Debug, Clone)]
pub struct AuthUser {
	pub user: User,
	/// Hash of the session token used, so logout can delete exactly this session.
	pub token_hash: Vec<u8>,
}

/// Name of the HttpOnly cookie that carries the session token.
pub const SESSION_COOKIE: &str = "randevum_session";

/// Header every state-changing request must carry (see [`require_csrf_header`]).
pub const CSRF_HEADER: &str = "x-requested-with";

pub fn new_token() -> String {
	hex::encode(rand::random::<[u8; 32]>())
}

pub fn hash_token(token: &str) -> Vec<u8> {
	Sha256::digest(token.as_bytes()).to_vec()
}

/// Argon2id hash in PHC string format. Runs on the blocking pool: hashing is
/// deliberately slow and would otherwise stall the async runtime.
pub async fn hash_password(password: String) -> Result<String, AppError> {
	tokio::task::spawn_blocking(move || {
		Argon2::default()
			.hash_password(password.as_bytes())
			.map(|h| h.to_string())
	})
	.await
	.map_err(AppError::internal)?
	.map_err(AppError::internal)
}

/// A real hash to verify against when the username does not exist, so a failed
/// login takes the same time whether or not the account exists.
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
	Argon2::default()
		.hash_password(b"randevum-dummy-password")
		.expect("hashing a constant cannot fail")
		.to_string()
});

pub async fn verify_password(password: String, hash: Option<String>) -> Result<bool, AppError> {
	tokio::task::spawn_blocking(move || {
		let (hash, exists) = match hash {
			Some(h) => (h, true),
			None => (DUMMY_HASH.clone(), false),
		};
		let parsed = PasswordHash::new(&hash).map_err(AppError::internal)?;
		let ok = Argon2::default()
			.verify_password(password.as_bytes(), &parsed)
			.is_ok();
		Ok(ok && exists)
	})
	.await
	.map_err(AppError::internal)?
}

/// Requires a valid session cookie.
pub fn with_auth(state: AppState) -> impl Filter<Extract = (AuthUser,), Error = Rejection> + Clone {
	warp::cookie::optional::<String>(SESSION_COOKIE).and_then(move |token: Option<String>| {
		let db = state.db.clone();
		async move { authenticate(&db, token).await.map_err(warp::reject::custom) }
	})
}

/// Like [`with_auth`] but additionally requires the admin role.
pub fn with_admin(
	state: AppState,
) -> impl Filter<Extract = (AuthUser,), Error = Rejection> + Clone {
	with_auth(state).and_then(|auth: AuthUser| async move {
		if auth.user.role == Role::Admin {
			Ok(auth)
		} else {
			Err(warp::reject::custom(AppError::Forbidden))
		}
	})
}

/// Legacy clinic operations are limited to front-desk roles.
pub fn with_front_desk(state: AppState) -> impl Filter<Extract = (AuthUser,), Error = Rejection> + Clone {
    with_auth(state).and_then(|auth: AuthUser| async move {
        if auth.user.role.front_desk() { Ok(auth) }
        else { Err(warp::reject::custom(AppError::Forbidden)) }
    })
}

async fn authenticate(db: &PgPool, token: Option<String>) -> Result<AuthUser, AppError> {
	let token = token
		.as_deref()
		.map(str::trim)
		.filter(|t| !t.is_empty())
		.ok_or(AppError::Unauthorized)?;
	let token_hash = hash_token(token);
	let user = sqlx::query_as::<_, User>(concat!(
		"SELECT ",
		user_columns!(),
		" FROM sessions s JOIN users u ON u.id = s.user_id \
		 WHERE s.token_hash = $1 AND s.expires_at > now()"
	))
	.bind(&token_hash)
	.fetch_optional(db)
	.await?
	.ok_or(AppError::Unauthorized)?;
	Ok(AuthUser { user, token_hash })
}

/// Creates the first admin account when the database has no users yet.
pub async fn bootstrap_admin(db: &PgPool, password: Option<String>) -> anyhow::Result<()> {
	let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM users")
		.fetch_one(db)
		.await?;
	if count > 0 {
		return Ok(());
	}
	let generated = password.is_none();
	let password = password.unwrap_or_else(|| new_token()[..16].to_owned());
	let hash = hash_password(password.clone())
		.await
		.map_err(|e| anyhow::anyhow!("{e:?}"))?;
	sqlx::query(
		"INSERT INTO users (username, full_name, password_hash, role) \
		 VALUES ('admin', 'Administrator', $1, 'admin')",
	)
	.bind(hash)
	.execute(db)
	.await?;
	if generated {
		tracing::warn!(
			"created initial user 'admin' with password '{password}' — log in and change it"
		);
	} else {
		tracing::info!("created initial user 'admin' from RANDEVUM_ADMIN_PASSWORD");
	}
	Ok(())
}

/// `Set-Cookie` value that stores `token` for the session lifetime.
///
/// `HttpOnly` keeps the token away from page scripts, `SameSite=Strict` keeps
/// other sites from sending it, and `Path=/api` keeps it off static files.
pub fn session_cookie(token: &str, state: &AppState) -> String {
	let secure = if state.cookie_secure { "; Secure" } else { "" };
	format!(
		"{SESSION_COOKIE}={token}; Path=/api; HttpOnly; SameSite=Strict; Max-Age={}{secure}",
		state.session_ttl.num_seconds()
	)
}

/// `Set-Cookie` value that removes the session cookie.
pub fn clear_session_cookie(state: &AppState) -> String {
	let secure = if state.cookie_secure { "; Secure" } else { "" };
	format!("{SESSION_COOKIE}=; Path=/api; HttpOnly; SameSite=Strict; Max-Age=0{secure}")
}

/// The client's IP: the TCP peer, or with `BEHIND_PROXY` the address the
/// proxy appended last to `X-Forwarded-For` (earlier entries are client-supplied
/// and can be forged).
pub fn client_ip(
	state: AppState,
) -> impl Filter<Extract = (Option<IpAddr>,), Error = Rejection> + Clone {
	warp::addr::remote()
		.and(warp::header::optional::<String>("x-forwarded-for"))
		.map(move |peer: Option<SocketAddr>, forwarded: Option<String>| {
			let from_proxy = forwarded
				.as_deref()
				.and_then(|f| f.rsplit(',').next())
				.and_then(|ip| ip.trim().parse().ok());
			if state.behind_proxy {
				from_proxy.or(peer.map(|p| p.ip()))
			} else {
				peer.map(|p| p.ip())
			}
		})
}

/// CSRF defence for cookie authentication: every request except GET/HEAD must
/// carry `X-Requested-With`. Browsers only let another origin add a custom
/// header after a CORS preflight, which this server never approves.
pub fn require_csrf_header() -> impl Filter<Extract = (), Error = Rejection> + Clone {
	warp::method()
		.and(warp::header::optional::<String>(CSRF_HEADER))
		.and_then(|method: Method, header: Option<String>| async move {
			if method == Method::GET || method == Method::HEAD || header.is_some() {
				Ok(())
			} else {
				Err(warp::reject::custom(AppError::Forbidden))
			}
		})
		.untuple_one()
}
