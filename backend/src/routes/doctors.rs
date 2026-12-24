use randevum_shared::{Doctor, DoctorInput};
use warp::Filter;
use warp::filters::BoxedFilter;

use super::{ApiResult, created, json_body, no_content, ok, validate};
use crate::auth::{AuthUser, with_admin, with_front_desk};
use crate::error::AppError;
use crate::state::{AppState, with_state};

pub fn routes(state: AppState) -> BoxedFilter<(ApiResult,)> {
	let list = warp::path!("api" / "doctors")
		.and(warp::get())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(list);
	let create = warp::path!("api" / "doctors")
		.and(warp::post())
		.and(json_body())
		.and(with_admin(state.clone()))
		.and(with_state(state.clone()))
		.then(create);
	let update = warp::path!("api" / "doctors" / i64)
		.and(warp::put())
		.and(json_body())
		.and(with_admin(state.clone()))
		.and(with_state(state.clone()))
		.then(update);
	let delete = warp::path!("api" / "doctors" / i64)
		.and(warp::delete())
		.and(with_admin(state.clone()))
		.and(with_state(state))
		.then(delete);
	list.or(create)
		.unify()
		.or(update)
		.unify()
		.or(delete)
		.unify()
		.boxed()
}

async fn list(_: AuthUser, s: AppState) -> ApiResult {
	let doctors = sqlx::query_as::<_, Doctor>(concat!(
		"SELECT ",
		doctor_columns!(),
		" FROM doctors ORDER BY active DESC, full_name"
	))
	.fetch_all(&s.db)
	.await?;
	ok(&doctors)
}

async fn create(input: DoctorInput, _: AuthUser, s: AppState) -> ApiResult {
	let input = input.normalized();
	validate(input.validate())?;
	let doctor = sqlx::query_as::<_, Doctor>(concat!(
		"INSERT INTO doctors (full_name, specialty, phone, email, active) \
		 VALUES ($1, $2, $3, $4, $5) RETURNING ",
		doctor_columns!()
	))
	.bind(&input.full_name)
	.bind(&input.specialty)
	.bind(&input.phone)
	.bind(&input.email)
	.bind(input.active)
	.fetch_one(&s.db)
	.await?;
	created(&doctor)
}

async fn update(id: i64, input: DoctorInput, _: AuthUser, s: AppState) -> ApiResult {
	let input = input.normalized();
	validate(input.validate())?;
	let doctor = sqlx::query_as::<_, Doctor>(concat!(
		"UPDATE doctors SET full_name = $2, specialty = $3, phone = $4, email = $5, active = $6 \
		 WHERE id = $1 RETURNING ",
		doctor_columns!()
	))
	.bind(id)
	.bind(&input.full_name)
	.bind(&input.specialty)
	.bind(&input.phone)
	.bind(&input.email)
	.bind(input.active)
	.fetch_one(&s.db)
	.await?;
	ok(&doctor)
}

async fn delete(id: i64, _: AuthUser, s: AppState) -> ApiResult {
	let deleted = sqlx::query("DELETE FROM doctors WHERE id = $1")
		.bind(id)
		.execute(&s.db)
		.await?;
	if deleted.rows_affected() == 0 {
		return Err(AppError::NotFound);
	}
	no_content()
}
