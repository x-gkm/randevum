//! Integration tests: real routes against a real PostgreSQL database.
//!
//! `#[sqlx::test]` creates a fresh database per test (from `DATABASE_URL`,
//! which needs permission to create databases) and runs the migrations.

use serde_json::{Value, json};
use sqlx::PgPool;
use warp::Filter;
use warp::http::{HeaderMap, StatusCode};

use crate::auth::{self, SESSION_COOKIE};
use crate::error::handle_rejection;
use crate::routes;
use crate::state::AppState;

const ADMIN_PASSWORD: &str = "admin-password";

struct TestApp {
	state: AppState,
}

struct Resp {
	status: StatusCode,
	headers: HeaderMap,
	body: Value,
}

impl Resp {
	/// The session token from `Set-Cookie`.
	fn session_token(&self) -> String {
		let cookie = self.headers["set-cookie"].to_str().unwrap();
		let (pair, _) = cookie.split_once(';').unwrap();
		pair.strip_prefix(&format!("{SESSION_COOKIE}="))
			.unwrap()
			.to_owned()
	}
}

impl TestApp {
	async fn new(db: PgPool) -> Self {
		auth::bootstrap_admin(&db, Some(ADMIN_PASSWORD.into()))
			.await
			.unwrap();
		Self {
			state: AppState::new(db, chrono::Duration::hours(1)),
		}
	}

	async fn send(&self, req: warp::test::RequestBuilder) -> Resp {
		let filter = routes::api(self.state.clone()).recover(handle_rejection);
		let resp = req
			.remote_addr("10.0.0.1:50000".parse().unwrap())
			.reply(&filter)
			.await;
		let body = if resp.body().is_empty() {
			Value::Null
		} else {
			serde_json::from_slice(resp.body()).unwrap()
		};
		Resp {
			status: resp.status(),
			headers: resp.headers().clone(),
			body,
		}
	}

	/// A request as the frontend sends it: CSRF header, optional session.
	async fn call(
		&self,
		method: &str,
		path: &str,
		token: Option<&str>,
		body: Option<Value>,
	) -> Resp {
		let mut req = warp::test::request()
			.method(method)
			.path(path)
			.header("x-requested-with", "test");
		if let Some(token) = token {
			req = req.header("cookie", format!("{SESSION_COOKIE}={token}"));
		}
		if let Some(body) = body {
			req = req.json(&body);
		}
		self.send(req).await
	}

	async fn login(&self, username: &str, password: &str) -> Resp {
		let body = json!({ "username": username, "password": password });
		self.call("POST", "/api/auth/login", None, Some(body)).await
	}

	async fn admin(&self) -> String {
		let resp = self.login("admin", ADMIN_PASSWORD).await;
		assert_eq!(resp.status, StatusCode::OK);
		resp.session_token()
	}

	async fn create(&self, token: &str, path: &str, body: Value) -> i64 {
		let resp = self.call("POST", path, Some(token), Some(body)).await;
		assert_eq!(resp.status, StatusCode::CREATED, "{path}: {}", resp.body);
		resp.body["id"].as_i64().unwrap()
	}
}

fn appointment(patient: i64, doctor: i64, start: &str, end: &str) -> Value {
	json!({
		"patient_id": patient,
		"doctor_id": doctor,
		"starts_at": format!("2030-01-07T{start}:00"),
		"ends_at": format!("2030-01-07T{end}:00"),
	})
}

#[sqlx::test]
async fn session_cookie_lifecycle(db: PgPool) {
	let app = TestApp::new(db).await;

	let anon = app.call("GET", "/api/auth/me", None, None).await;
	assert_eq!(anon.status, StatusCode::UNAUTHORIZED);

	let bad = app.login("admin", "wrong").await;
	assert_eq!(bad.status, StatusCode::BAD_REQUEST);
	let unknown = app.login("nobody", "wrong").await;
	assert_eq!(
		unknown.body, bad.body,
		"must not reveal whether a user exists"
	);

	let ok = app.login("admin", ADMIN_PASSWORD).await;
	assert_eq!(ok.status, StatusCode::OK);
	let cookie = ok.headers["set-cookie"].to_str().unwrap();
	for attr in [
		"HttpOnly",
		"SameSite=Strict",
		"Path=/api",
		"Secure",
		"Max-Age=3600",
	] {
		assert!(cookie.contains(attr), "cookie lacks {attr}: {cookie}");
	}
	assert_eq!(ok.body["user"]["username"], "admin");
	assert!(
		ok.body.get("token").is_none(),
		"token must not be readable by scripts"
	);

	let token = ok.session_token();
	let me = app.call("GET", "/api/auth/me", Some(&token), None).await;
	assert_eq!(me.status, StatusCode::OK);
	assert_eq!(me.body["role"], "admin");

	let out = app
		.call("POST", "/api/auth/logout", Some(&token), None)
		.await;
	assert_eq!(out.status, StatusCode::NO_CONTENT);
	assert!(
		out.headers["set-cookie"]
			.to_str()
			.unwrap()
			.contains("Max-Age=0")
	);
	let after = app.call("GET", "/api/auth/me", Some(&token), None).await;
	assert_eq!(after.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn repeated_failed_logins_are_throttled(db: PgPool) {
	let app = TestApp::new(db).await;
	for _ in 0..5 {
		assert_eq!(
			app.login("admin", "guess").await.status,
			StatusCode::BAD_REQUEST
		);
	}
	// Blocked even with the right password, so guessing cannot continue.
	let blocked = app.login("admin", ADMIN_PASSWORD).await;
	assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
	let retry: u64 = blocked.headers["retry-after"]
		.to_str()
		.unwrap()
		.parse()
		.unwrap();
	assert!(retry > 0 && retry <= 15 * 60);
}

#[sqlx::test]
async fn state_changes_require_the_csrf_header(db: PgPool) {
	let app = TestApp::new(db).await;
	let token = app.admin().await;
	let cookie = format!("{SESSION_COOKIE}={token}");

	let forged = warp::test::request()
		.method("POST")
		.path("/api/patients")
		.header("cookie", &cookie)
		.json(&json!({ "first_name": "A", "last_name": "B" }));
	assert_eq!(app.send(forged).await.status, StatusCode::FORBIDDEN);

	let read = warp::test::request()
		.method("GET")
		.path("/api/patients")
		.header("cookie", &cookie);
	assert_eq!(app.send(read).await.status, StatusCode::OK);
}

#[sqlx::test]
async fn doctors_cannot_be_double_booked(db: PgPool) {
	let app = TestApp::new(db).await;
	let t = app.admin().await;
	let doctor = app
		.create(
			&t,
			"/api/doctors",
			json!({ "full_name": "Dr. A", "specialty": "", "active": true }),
		)
		.await;
	let other_doctor = app
		.create(
			&t,
			"/api/doctors",
			json!({ "full_name": "Dr. B", "specialty": "", "active": true }),
		)
		.await;
	let patient = app
		.create(
			&t,
			"/api/patients",
			json!({ "first_name": "Ayşe", "last_name": "Yılmaz" }),
		)
		.await;

	let first = app
		.create(
			&t,
			"/api/appointments",
			appointment(patient, doctor, "10:00", "10:30"),
		)
		.await;

	let overlap = app
		.call(
			"POST",
			"/api/appointments",
			Some(&t),
			Some(appointment(patient, doctor, "10:15", "10:45")),
		)
		.await;
	assert_eq!(overlap.status, StatusCode::CONFLICT);
	assert!(overlap.body["error"].as_str().unwrap().contains("overlaps"));

	// Back-to-back and other doctors are fine.
	app.create(
		&t,
		"/api/appointments",
		appointment(patient, doctor, "10:30", "11:00"),
	)
	.await;
	app.create(
		&t,
		"/api/appointments",
		appointment(patient, other_doctor, "10:00", "10:30"),
	)
	.await;

	// Moving an appointment onto a taken slot is also refused.
	let moved = app
		.call(
			"PUT",
			&format!("/api/appointments/{first}"),
			Some(&t),
			Some(appointment(patient, doctor, "10:20", "10:40")),
		)
		.await;
	assert_eq!(moved.status, StatusCode::CONFLICT);

	// A cancelled slot can be rebooked.
	let cancel = app
		.call(
			"PUT",
			&format!("/api/appointments/{first}/status"),
			Some(&t),
			Some(json!({ "status": "cancelled" })),
		)
		.await;
	assert_eq!(cancel.status, StatusCode::OK);
	assert_eq!(cancel.body["status"], "cancelled");
	app.create(
		&t,
		"/api/appointments",
		appointment(patient, doctor, "10:00", "10:30"),
	)
	.await;

	let backwards = app
		.call(
			"POST",
			"/api/appointments",
			Some(&t),
			Some(appointment(patient, doctor, "12:00", "11:00")),
		)
		.await;
	assert_eq!(backwards.status, StatusCode::BAD_REQUEST);

	let day = app
		.call(
			"GET",
			&format!("/api/appointments?date=2030-01-07&doctor_id={doctor}"),
			Some(&t),
			None,
		)
		.await;
	assert_eq!(day.body.as_array().unwrap().len(), 3);
	assert_eq!(day.body[0]["patient_name"], "Ayşe Yılmaz");
}

#[sqlx::test]
async fn inactive_doctors_take_no_new_bookings(db: PgPool) {
	let app = TestApp::new(db).await;
	let t = app.admin().await;
	let doctor = app
		.create(
			&t,
			"/api/doctors",
			json!({ "full_name": "Dr. Gone", "specialty": "", "active": false }),
		)
		.await;
	let patient = app
		.create(
			&t,
			"/api/patients",
			json!({ "first_name": "A", "last_name": "B" }),
		)
		.await;
	let resp = app
		.call(
			"POST",
			"/api/appointments",
			Some(&t),
			Some(appointment(patient, doctor, "09:00", "09:30")),
		)
		.await;
	assert_eq!(resp.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn records_with_history_cannot_be_deleted(db: PgPool) {
	let app = TestApp::new(db).await;
	let t = app.admin().await;
	let doctor = app
		.create(
			&t,
			"/api/doctors",
			json!({ "full_name": "Dr. A", "specialty": "", "active": true }),
		)
		.await;
	let patient = app
		.create(
			&t,
			"/api/patients",
			json!({ "first_name": "A", "last_name": "B" }),
		)
		.await;
	let lonely = app
		.create(
			&t,
			"/api/patients",
			json!({ "first_name": "C", "last_name": "D" }),
		)
		.await;
	app.create(
		&t,
		"/api/appointments",
		appointment(patient, doctor, "09:00", "09:30"),
	)
	.await;

	let p = app
		.call(
			"DELETE",
			&format!("/api/patients/{patient}"),
			Some(&t),
			None,
		)
		.await;
	assert_eq!(p.status, StatusCode::CONFLICT);
	let d = app
		.call("DELETE", &format!("/api/doctors/{doctor}"), Some(&t), None)
		.await;
	assert_eq!(d.status, StatusCode::CONFLICT);
	assert!(d.body["error"].as_str().unwrap().contains("inactive"));
	let ok = app
		.call("DELETE", &format!("/api/patients/{lonely}"), Some(&t), None)
		.await;
	assert_eq!(ok.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn staff_cannot_use_admin_endpoints(db: PgPool) {
	let app = TestApp::new(db).await;
	let t = app.admin().await;
	app.create(
		&t,
		"/api/users",
		json!({
			"username": "reception", "full_name": "Front Desk", "password": "password1", "role": "staff"
		}),
	)
	.await;
	let staff = app.login("reception", "password1").await.session_token();

	let patient = app
		.create(
			&staff,
			"/api/patients",
			json!({ "first_name": "A", "last_name": "B" }),
		)
		.await;
	for (method, path) in [
		("GET", "/api/users".to_owned()),
		("DELETE", format!("/api/patients/{patient}")),
	] {
		let resp = app.call(method, &path, Some(&staff), None).await;
		assert_eq!(resp.status, StatusCode::FORBIDDEN, "{method} {path}");
	}
	let doctor = app
		.call(
			"POST",
			"/api/doctors",
			Some(&staff),
			Some(json!({ "full_name": "X", "specialty": "", "active": true })),
		)
		.await;
	assert_eq!(doctor.status, StatusCode::FORBIDDEN);

	let self_delete = app.call("DELETE", "/api/users/1", Some(&t), None).await;
	assert_eq!(self_delete.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn patient_search_handles_unicode_and_wildcards(db: PgPool) {
	let app = TestApp::new(db).await;
	let t = app.admin().await;
	app.create(
		&t,
		"/api/patients",
		json!({ "first_name": "Mehmet", "last_name": "Şahin", "phone": "0532 000 1122" }),
	)
	.await;
	app.create(
		&t,
		"/api/patients",
		json!({ "first_name": "Zeynep", "last_name": "Öztürk", "national_id": "12345678901" }),
	)
	.await;

	let search = |q: &'static str| {
		let app = &app;
		let t = t.clone();
		async move {
			let resp = app
				.call("GET", &format!("/api/patients?q={q}"), Some(&t), None)
				.await;
			resp.body.as_array().unwrap().len()
		}
	};
	assert_eq!(search("%C5%9Fah").await, 1, "lower-case ş must match Ş");
	assert_eq!(search("%C3%B6zt%C3%BCrk").await, 1, "ö/ü must match Ö/ü");
	assert_eq!(search("1122").await, 1);
	assert_eq!(search("123456").await, 1);
	assert_eq!(search("%25").await, 0, "a literal % is not a wildcard");
	assert_eq!(search("").await, 2);

	let dup = app
		.call(
			"POST",
			"/api/patients",
			Some(&t),
			Some(json!({ "first_name": "X", "last_name": "Y", "national_id": "12345678901" })),
		)
		.await;
	assert_eq!(dup.status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn changing_password_signs_out_other_sessions(db: PgPool) {
	let app = TestApp::new(db).await;
	let here = app.admin().await;
	let elsewhere = app.admin().await;

	let wrong = app
		.call(
			"POST",
			"/api/auth/password",
			Some(&here),
			Some(json!({ "current_password": "nope", "new_password": "new-password" })),
		)
		.await;
	assert_eq!(wrong.status, StatusCode::BAD_REQUEST);

	let changed = app
		.call(
			"POST",
			"/api/auth/password",
			Some(&here),
			Some(json!({ "current_password": ADMIN_PASSWORD, "new_password": "new-password" })),
		)
		.await;
	assert_eq!(changed.status, StatusCode::NO_CONTENT);

	assert_eq!(
		app.call("GET", "/api/auth/me", Some(&here), None)
			.await
			.status,
		StatusCode::OK
	);
	assert_eq!(
		app.call("GET", "/api/auth/me", Some(&elsewhere), None)
			.await
			.status,
		StatusCode::UNAUTHORIZED
	);
	assert_eq!(
		app.login("admin", "new-password").await.status,
		StatusCode::OK
	);
}
