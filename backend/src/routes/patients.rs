use randevum_shared::{Patient, PatientInput};
use serde::Deserialize;
use warp::Filter;
use warp::filters::BoxedFilter;

use super::{ApiResult, created, json_body, like_pattern, no_content, ok, today, validate};
use crate::auth::{AuthUser, with_admin, with_front_desk};
use crate::error::AppError;
use crate::state::{AppState, with_state};

/// Upper bound on a search result; the UI asks the user to refine past this.
const LIST_LIMIT: i64 = 200;

#[derive(Debug, Deserialize)]
struct Search {
	q: Option<String>,
}

pub fn routes(state: AppState) -> BoxedFilter<(ApiResult,)> {
	let list = warp::path!("api" / "patients")
		.and(warp::get())
		.and(warp::query::<Search>())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(list);
	let get = warp::path!("api" / "patients" / i64)
		.and(warp::get())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(get);
	let create = warp::path!("api" / "patients")
		.and(warp::post())
		.and(json_body())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(create);
	let update = warp::path!("api" / "patients" / i64)
		.and(warp::put())
		.and(json_body())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(update);
	let delete = warp::path!("api" / "patients" / i64)
		.and(warp::delete())
		.and(with_admin(state.clone()))
		.and(with_state(state))
		.then(delete);
	list.or(get)
		.unify()
		.or(create)
		.unify()
		.or(update)
		.unify()
		.or(delete)
		.unify()
		.boxed()
}

async fn list(search: Search, _: AuthUser, s: AppState) -> ApiResult {
	let pattern = search
		.q
		.map(|q| q.trim().to_owned())
		.filter(|q| !q.is_empty())
		.map(|q| like_pattern(&q));
	let patients = sqlx::query_as::<_, Patient>(concat!(
		"SELECT ",
		patient_columns!(),
		" FROM patients \
		 WHERE $1::text IS NULL \
		    OR first_name || ' ' || last_name ILIKE $1 \
		    OR national_id ILIKE $1 \
		    OR phone ILIKE $1 \
		 ORDER BY last_name, first_name \
		 LIMIT $2"
	))
	.bind(pattern)
	.bind(LIST_LIMIT)
	.fetch_all(&s.db)
	.await?;
	ok(&patients)
}

async fn get(id: i64, _: AuthUser, s: AppState) -> ApiResult {
	let patient = sqlx::query_as::<_, Patient>(concat!(
		"SELECT ",
		patient_columns!(),
		" FROM patients WHERE id = $1"
	))
	.bind(id)
	.fetch_one(&s.db)
	.await?;
	ok(&patient)
}

async fn create(input: PatientInput, _: AuthUser, s: AppState) -> ApiResult {
	let input = input.normalized();
	validate(input.validate(today()))?;
	let patient = sqlx::query_as::<_, Patient>(concat!(
		"INSERT INTO patients (first_name, last_name, national_id, date_of_birth, phone, email, \
		 address, notes) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING ",
		patient_columns!()
	))
	.bind(&input.first_name)
	.bind(&input.last_name)
	.bind(&input.national_id)
	.bind(input.date_of_birth)
	.bind(&input.phone)
	.bind(&input.email)
	.bind(&input.address)
	.bind(&input.notes)
	.fetch_one(&s.db)
	.await?;
	created(&patient)
}

async fn update(id: i64, input: PatientInput, _: AuthUser, s: AppState) -> ApiResult {
	let input = input.normalized();
	validate(input.validate(today()))?;
	let patient = sqlx::query_as::<_, Patient>(concat!(
		"UPDATE patients SET first_name = $2, last_name = $3, national_id = $4, \
		 date_of_birth = $5, phone = $6, email = $7, address = $8, notes = $9 \
		 WHERE id = $1 RETURNING ",
		patient_columns!()
	))
	.bind(id)
	.bind(&input.first_name)
	.bind(&input.last_name)
	.bind(&input.national_id)
	.bind(input.date_of_birth)
	.bind(&input.phone)
	.bind(&input.email)
	.bind(&input.address)
	.bind(&input.notes)
	.fetch_one(&s.db)
	.await?;
	ok(&patient)
}

async fn delete(id: i64, _: AuthUser, s: AppState) -> ApiResult {
	let deleted = sqlx::query("DELETE FROM patients WHERE id = $1")
		.bind(id)
		.execute(&s.db)
		.await?;
	if deleted.rows_affected() == 0 {
		return Err(AppError::NotFound);
	}
	no_content()
}
