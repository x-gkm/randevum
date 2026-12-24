use randevum_shared::{AppointmentQuery, Dashboard};
use warp::Filter;
use warp::filters::BoxedFilter;

use super::appointments::fetch_list;
use super::{ApiResult, ok, today};
use crate::auth::{AuthUser, with_front_desk};
use crate::state::{AppState, with_state};

pub fn routes(state: AppState) -> BoxedFilter<(ApiResult,)> {
	warp::path!("api" / "dashboard")
		.and(warp::get())
		.and(with_front_desk(state.clone()))
		.and(with_state(state))
		.then(dashboard)
		.boxed()
}

async fn dashboard(_: AuthUser, s: AppState) -> ApiResult {
	let date = today();
	let (patient_count, active_doctor_count): (i64, i64) = sqlx::query_as(
		"SELECT (SELECT count(*) FROM patients), (SELECT count(*) FROM doctors WHERE active)",
	)
	.fetch_one(&s.db)
	.await?;
	let today = fetch_list(
		&s.db,
		&AppointmentQuery {
			date: Some(date),
			..Default::default()
		},
	)
	.await?;
	ok(&Dashboard {
		date,
		patient_count,
		active_doctor_count,
		today,
	})
}
