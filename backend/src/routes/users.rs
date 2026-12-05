use randevum_shared::{NewUser, User};
use warp::Filter;
use warp::filters::BoxedFilter;

use super::{ApiResult, created, json_body, no_content, ok, validate};
use crate::auth::{self, AuthUser, with_admin};
use crate::error::AppError;
use crate::state::{AppState, with_state};

pub fn routes(state: AppState) -> BoxedFilter<(ApiResult,)> {
	let list = warp::path!("api" / "users")
		.and(warp::get())
		.and(with_admin(state.clone()))
		.and(with_state(state.clone()))
		.then(list);
	let create = warp::path!("api" / "users")
		.and(warp::post())
		.and(json_body())
		.and(with_admin(state.clone()))
		.and(with_state(state.clone()))
		.then(create);
	let delete = warp::path!("api" / "users" / i64)
		.and(warp::delete())
		.and(with_admin(state.clone()))
		.and(with_state(state))
		.then(delete);
	list.or(create).unify().or(delete).unify().boxed()
}

async fn list(_: AuthUser, s: AppState) -> ApiResult {
	let users = sqlx::query_as::<_, User>(concat!(
		"SELECT ",
		user_columns!(),
		" FROM users u ORDER BY u.username"
	))
	.fetch_all(&s.db)
	.await?;
	ok(&users)
}

async fn create(input: NewUser, _: AuthUser, s: AppState) -> ApiResult {
	validate(input.validate())?;
	let hash = auth::hash_password(input.password).await?;
	let user = sqlx::query_as::<_, User>(concat!(
		"INSERT INTO users AS u (username, full_name, password_hash, role) \
		 VALUES ($1, $2, $3, $4) RETURNING ",
		user_columns!()
	))
	.bind(input.username.trim())
	.bind(input.full_name.trim())
	.bind(hash)
	.bind(input.role)
	.fetch_one(&s.db)
	.await?;
	created(&user)
}

async fn delete(id: i64, auth: AuthUser, s: AppState) -> ApiResult {
	if id == auth.user.id {
		return Err(AppError::BadRequest(
			"You cannot delete your own account".into(),
		));
	}
	let deleted = sqlx::query("DELETE FROM users WHERE id = $1")
		.bind(id)
		.execute(&s.db)
		.await?;
	if deleted.rows_affected() == 0 {
		return Err(AppError::NotFound);
	}
	no_content()
}
