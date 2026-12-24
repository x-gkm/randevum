use randevum_shared::{Appointment, AppointmentInput, AppointmentQuery, StatusUpdate};
use sqlx::PgPool;
use warp::Filter;
use warp::filters::BoxedFilter;

use super::{ApiResult, created, json_body, no_content, ok, validate};
use crate::auth::{AuthUser, with_front_desk};
use crate::error::AppError;
use crate::state::{AppState, with_state};

pub fn routes(state: AppState) -> BoxedFilter<(ApiResult,)> {
	let list = warp::path!("api" / "appointments")
		.and(warp::get())
		.and(warp::query::<AppointmentQuery>())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(list);
	let get = warp::path!("api" / "appointments" / i64)
		.and(warp::get())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(get);
	let create = warp::path!("api" / "appointments")
		.and(warp::post())
		.and(json_body())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(create);
	let update = warp::path!("api" / "appointments" / i64)
		.and(warp::put())
		.and(json_body())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(update);
	let set_status = warp::path!("api" / "appointments" / i64 / "status")
		.and(warp::put())
		.and(json_body())
		.and(with_front_desk(state.clone()))
		.and(with_state(state.clone()))
		.then(set_status);
	let delete = warp::path!("api" / "appointments" / i64)
		.and(warp::delete())
		.and(with_front_desk(state.clone()))
		.and(with_state(state))
		.then(delete);
	list.or(get)
		.unify()
		.or(create)
		.unify()
		.or(update)
		.unify()
		.or(set_status)
		.unify()
		.or(delete)
		.unify()
		.boxed()
}

pub async fn fetch_list(db: &PgPool, q: &AppointmentQuery) -> Result<Vec<Appointment>, AppError> {
	Ok(sqlx::query_as::<_, Appointment>(concat!(
		appointment_select!(),
		" \
		 WHERE ($1::date IS NULL OR (a.starts_at >= $1::date AND a.starts_at < $1::date + 1)) \
		   AND ($2::bigint IS NULL OR a.doctor_id = $2) \
		   AND ($3::bigint IS NULL OR a.patient_id = $3) \
		 ORDER BY a.starts_at, d.full_name"
	))
	.bind(q.date)
	.bind(q.doctor_id)
	.bind(q.patient_id)
	.fetch_all(db)
	.await?)
}

async fn fetch_one(db: &PgPool, id: i64) -> Result<Appointment, AppError> {
	Ok(
		sqlx::query_as::<_, Appointment>(concat!(appointment_select!(), " WHERE a.id = $1"))
			.bind(id)
			.fetch_one(db)
			.await?,
	)
}

/// Gives a clear 400 for a missing patient/doctor instead of a raw FK error,
/// and refuses new bookings with inactive doctors.
async fn check_references(
	db: &PgPool,
	input: &AppointmentInput,
	require_active: bool,
) -> Result<(), AppError> {
	let patient: Option<(i64,)> = sqlx::query_as("SELECT id FROM patients WHERE id = $1")
		.bind(input.patient_id)
		.fetch_optional(db)
		.await?;
	if patient.is_none() {
		return Err(AppError::BadRequest("Patient not found".into()));
	}
	let doctor: Option<(bool,)> = sqlx::query_as("SELECT active FROM doctors WHERE id = $1")
		.bind(input.doctor_id)
		.fetch_optional(db)
		.await?;
	match doctor {
		None => Err(AppError::BadRequest("Doctor not found".into())),
		Some((false,)) if require_active => Err(AppError::BadRequest(
			"This doctor is inactive and cannot take new appointments".into(),
		)),
		Some(_) => Ok(()),
	}
}

async fn list(q: AppointmentQuery, _: AuthUser, s: AppState) -> ApiResult {
	ok(&fetch_list(&s.db, &q).await?)
}

async fn get(id: i64, _: AuthUser, s: AppState) -> ApiResult {
	ok(&fetch_one(&s.db, id).await?)
}

async fn create(input: AppointmentInput, _: AuthUser, s: AppState) -> ApiResult {
	let input = input.normalized();
	validate(input.validate())?;
	check_references(&s.db, &input, true).await?;
	let (id,): (i64,) = sqlx::query_as(
		"INSERT INTO appointments (patient_id, doctor_id, starts_at, ends_at, reason, notes, status) \
		 VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, 'scheduled'::appointment_status)) RETURNING id",
	)
	.bind(input.patient_id)
	.bind(input.doctor_id)
	.bind(input.starts_at)
	.bind(input.ends_at)
	.bind(&input.reason)
	.bind(&input.notes)
	.bind(input.status)
	.fetch_one(&s.db)
	.await?;
	created(&fetch_one(&s.db, id).await?)
}

async fn update(id: i64, input: AppointmentInput, _: AuthUser, s: AppState) -> ApiResult {
	let input = input.normalized();
	validate(input.validate())?;
	check_references(&s.db, &input, false).await?;
	let updated = sqlx::query(
		"UPDATE appointments SET patient_id = $2, doctor_id = $3, starts_at = $4, ends_at = $5, \
		 reason = $6, notes = $7, status = COALESCE($8, status) WHERE id = $1",
	)
	.bind(id)
	.bind(input.patient_id)
	.bind(input.doctor_id)
	.bind(input.starts_at)
	.bind(input.ends_at)
	.bind(&input.reason)
	.bind(&input.notes)
	.bind(input.status)
	.execute(&s.db)
	.await?;
	if updated.rows_affected() == 0 {
		return Err(AppError::NotFound);
	}
	ok(&fetch_one(&s.db, id).await?)
}

async fn set_status(id: i64, update: StatusUpdate, _: AuthUser, s: AppState) -> ApiResult {
	let updated = sqlx::query("UPDATE appointments SET status = $2 WHERE id = $1")
		.bind(id)
		.bind(update.status)
		.execute(&s.db)
		.await?;
	if updated.rows_affected() == 0 {
		return Err(AppError::NotFound);
	}
	ok(&fetch_one(&s.db, id).await?)
}

async fn delete(id: i64, _: AuthUser, s: AppState) -> ApiResult {
	let deleted = sqlx::query("DELETE FROM appointments WHERE id = $1")
		.bind(id)
		.execute(&s.db)
		.await?;
	if deleted.rows_affected() == 0 {
		return Err(AppError::NotFound);
	}
	no_content()
}
