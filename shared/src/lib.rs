//! Types shared between the Randevum backend and frontend.
//!
//! Everything that crosses the HTTP boundary lives here so the two sides can
//! never disagree about the JSON shape. With the `sqlx` feature (backend only)
//! the same structs are decoded straight from database rows.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};

/// Longest appointment the system accepts, in minutes.
pub const MAX_APPOINTMENT_MINUTES: i64 = 12 * 60;
/// Minimum password length for user accounts.
pub const MIN_PASSWORD_LEN: usize = 8;

// ---------------------------------------------------------------------------
// Users & auth
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type))]
#[cfg_attr(
	feature = "sqlx",
	sqlx(type_name = "user_role", rename_all = "snake_case")
)]
pub enum Role {
    Admin,
    Doctor,
    Nurse,
    Receptionist,
    Accountant,
    Patient,
}

impl Role {
    pub const ALL: [Role; 6] = [Role::Admin, Role::Doctor, Role::Nurse, Role::Receptionist, Role::Accountant, Role::Patient];
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Doctor => "doctor",
            Role::Nurse => "nurse",
            Role::Receptionist => "receptionist",
            Role::Accountant => "accountant",
            Role::Patient => "patient",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Role::Admin => "Administrator",
            Role::Doctor => "Doctor",
            Role::Nurse => "Nurse",
            Role::Receptionist => "Receptionist",
            Role::Accountant => "Accountant",
            Role::Patient => "Patient",
        }
    }
    pub fn parse(s: &str) -> Option<Self> { Self::ALL.into_iter().find(|r| r.as_str() == s) }
    pub fn front_desk(self) -> bool { matches!(self, Self::Admin | Self::Receptionist) }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct User {
	pub id: i64,
	pub username: String,
	pub full_name: String,
	pub role: Role,
	pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoginRequest {
	pub username: String,
	pub password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// The session token itself is only sent as an HttpOnly cookie.
pub struct LoginResponse {
	pub user: User,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
	pub current_password: String,
	pub new_password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewUser {
	pub username: String,
	pub full_name: String,
	pub password: String,
	pub role: Role,
}

impl NewUser {
	pub fn validate(&self) -> Result<(), String> {
		let username = self.username.trim();
		if username.len() < 3 {
			return Err("Username must be at least 3 characters".into());
		}
		if !username
			.chars()
			.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
		{
			return Err("Username may only contain letters, digits, '.', '_' and '-'".into());
		}
		require("Full name", &self.full_name)?;
		validate_password(&self.password)
	}
}

pub fn validate_password(password: &str) -> Result<(), String> {
	if password.chars().count() < MIN_PASSWORD_LEN {
		return Err(format!(
			"Password must be at least {MIN_PASSWORD_LEN} characters"
		));
	}
	Ok(())
}

// ---------------------------------------------------------------------------
// Patients
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Patient {
	pub id: i64,
	pub first_name: String,
	pub last_name: String,
	pub national_id: Option<String>,
	pub date_of_birth: Option<NaiveDate>,
	pub phone: Option<String>,
	pub email: Option<String>,
	pub address: Option<String>,
	pub notes: Option<String>,
	pub created_at: DateTime<Utc>,
}

impl Patient {
	pub fn full_name(&self) -> String {
		format!("{} {}", self.first_name, self.last_name)
	}

	/// Age in whole years on `today`, if the date of birth is known.
	pub fn age_on(&self, today: NaiveDate) -> Option<u32> {
		self.date_of_birth.and_then(|dob| today.years_since(dob))
	}
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PatientInput {
	pub first_name: String,
	pub last_name: String,
	pub national_id: Option<String>,
	pub date_of_birth: Option<NaiveDate>,
	pub phone: Option<String>,
	pub email: Option<String>,
	pub address: Option<String>,
	pub notes: Option<String>,
}

impl PatientInput {
	/// Trims whitespace and turns blank optional fields into `None`.
	pub fn normalized(self) -> Self {
		Self {
			first_name: self.first_name.trim().to_owned(),
			last_name: self.last_name.trim().to_owned(),
			national_id: non_blank(self.national_id),
			date_of_birth: self.date_of_birth,
			phone: non_blank(self.phone),
			email: non_blank(self.email),
			address: non_blank(self.address),
			notes: non_blank(self.notes),
		}
	}

	pub fn validate(&self, today: NaiveDate) -> Result<(), String> {
		require("First name", &self.first_name)?;
		require("Last name", &self.last_name)?;
		if self.date_of_birth.is_some_and(|dob| dob > today) {
			return Err("Date of birth cannot be in the future".into());
		}
		if let Some(email) = &self.email {
			validate_email(email)?;
		}
		Ok(())
	}
}

// ---------------------------------------------------------------------------
// Doctors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Doctor {
	pub id: i64,
	pub full_name: String,
	pub specialty: String,
	pub phone: Option<String>,
	pub email: Option<String>,
	pub active: bool,
	pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoctorInput {
	pub full_name: String,
	pub specialty: String,
	pub phone: Option<String>,
	pub email: Option<String>,
	pub active: bool,
}

impl DoctorInput {
	pub fn normalized(self) -> Self {
		Self {
			full_name: self.full_name.trim().to_owned(),
			specialty: self.specialty.trim().to_owned(),
			phone: non_blank(self.phone),
			email: non_blank(self.email),
			active: self.active,
		}
	}

	pub fn validate(&self) -> Result<(), String> {
		require("Name", &self.full_name)?;
		if let Some(email) = &self.email {
			validate_email(email)?;
		}
		Ok(())
	}
}

// ---------------------------------------------------------------------------
// Appointments
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type))]
#[cfg_attr(
	feature = "sqlx",
	sqlx(type_name = "appointment_status", rename_all = "snake_case")
)]
pub enum AppointmentStatus {
	Scheduled,
	Completed,
	Cancelled,
	NoShow,
}

impl AppointmentStatus {
	pub const ALL: [AppointmentStatus; 4] = [
		AppointmentStatus::Scheduled,
		AppointmentStatus::Completed,
		AppointmentStatus::Cancelled,
		AppointmentStatus::NoShow,
	];

	pub fn as_str(self) -> &'static str {
		match self {
			Self::Scheduled => "scheduled",
			Self::Completed => "completed",
			Self::Cancelled => "cancelled",
			Self::NoShow => "no_show",
		}
	}

	pub fn label(self) -> &'static str {
		match self {
			Self::Scheduled => "Scheduled",
			Self::Completed => "Completed",
			Self::Cancelled => "Cancelled",
			Self::NoShow => "No-show",
		}
	}

	pub fn parse(s: &str) -> Option<Self> {
		Self::ALL.into_iter().find(|v| v.as_str() == s)
	}

	/// Whether an appointment in this status occupies the doctor's time slot.
	pub fn blocks_slot(self) -> bool {
		matches!(self, Self::Scheduled | Self::Completed)
	}
}

/// An appointment joined with the names of its patient and doctor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Appointment {
	pub id: i64,
	pub patient_id: i64,
	pub patient_name: String,
	pub doctor_id: i64,
	pub doctor_name: String,
	/// Clinic-local wall-clock time.
	pub starts_at: NaiveDateTime,
	/// Clinic-local wall-clock time.
	pub ends_at: NaiveDateTime,
	pub reason: Option<String>,
	pub notes: Option<String>,
	pub status: AppointmentStatus,
	pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppointmentInput {
	pub patient_id: i64,
	pub doctor_id: i64,
	pub starts_at: NaiveDateTime,
	pub ends_at: NaiveDateTime,
	pub reason: Option<String>,
	pub notes: Option<String>,
	/// Defaults to `scheduled` when creating.
	pub status: Option<AppointmentStatus>,
}

impl AppointmentInput {
	pub fn normalized(self) -> Self {
		Self {
			reason: non_blank(self.reason),
			notes: non_blank(self.notes),
			..self
		}
	}

	pub fn validate(&self) -> Result<(), String> {
		if self.ends_at <= self.starts_at {
			return Err("The appointment must end after it starts".into());
		}
		if (self.ends_at - self.starts_at).num_minutes() > MAX_APPOINTMENT_MINUTES {
			return Err("An appointment cannot be longer than 12 hours".into());
		}
		Ok(())
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusUpdate {
	pub status: AppointmentStatus,
}

/// Filters for `GET /api/appointments`; all optional.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppointmentQuery {
	pub date: Option<NaiveDate>,
	pub doctor_id: Option<i64>,
	pub patient_id: Option<i64>,
}

// ---------------------------------------------------------------------------
// Dashboard & errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dashboard {
	pub date: NaiveDate,
	pub patient_count: i64,
	pub active_doctor_count: i64,
	pub today: Vec<Appointment>,
}

/// Body of every non-2xx JSON response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
	pub error: String,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn non_blank(s: Option<String>) -> Option<String> {
	s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn require(field: &str, value: &str) -> Result<(), String> {
	if value.trim().is_empty() {
		Err(format!("{field} is required"))
	} else {
		Ok(())
	}
}

fn validate_email(email: &str) -> Result<(), String> {
	match email.split_once('@') {
		Some((local, domain)) if !local.is_empty() && domain.contains('.') => Ok(()),
		_ => Err(format!("'{email}' is not a valid email address")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn dt(s: &str) -> NaiveDateTime {
		NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").unwrap()
	}

	fn appt(start: &str, end: &str) -> AppointmentInput {
		AppointmentInput {
			patient_id: 1,
			doctor_id: 1,
			starts_at: dt(start),
			ends_at: dt(end),
			reason: Some("  ".into()),
			notes: None,
			status: None,
		}
	}

	#[test]
	fn appointment_validation() {
		assert!(
			appt("2026-01-01T10:00", "2026-01-01T10:30")
				.validate()
				.is_ok()
		);
		assert!(
			appt("2026-01-01T10:00", "2026-01-01T10:00")
				.validate()
				.is_err()
		);
		assert!(
			appt("2026-01-01T10:00", "2026-01-01T09:00")
				.validate()
				.is_err()
		);
		assert!(
			appt("2026-01-01T08:00", "2026-01-01T21:00")
				.validate()
				.is_err()
		);
		assert_eq!(
			appt("2026-01-01T10:00", "2026-01-01T10:30")
				.normalized()
				.reason,
			None
		);
	}

	#[test]
	fn patient_validation() {
		let today = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
		let p = PatientInput {
			first_name: " Ayşe ".into(),
			last_name: "Yılmaz".into(),
			email: Some("  ".into()),
			..Default::default()
		}
		.normalized();
		assert_eq!(p.first_name, "Ayşe");
		assert_eq!(p.email, None);
		assert!(p.validate(today).is_ok());

		let future = PatientInput {
			date_of_birth: NaiveDate::from_ymd_opt(2027, 1, 1),
			..p.clone()
		};
		assert!(future.validate(today).is_err());

		let bad_email = PatientInput {
			email: Some("nope".into()),
			..p
		};
		assert!(bad_email.validate(today).is_err());
	}

	#[test]
	fn user_validation() {
		let u = NewUser {
			username: "dr.ali".into(),
			full_name: "Ali".into(),
			password: "longenough".into(),
			role: Role::Receptionist,
		};
		assert!(u.validate().is_ok());
		assert!(
			NewUser {
				username: "a b c".into(),
				..u.clone()
			}
			.validate()
			.is_err()
		);
		assert!(
			NewUser {
				password: "short".into(),
				..u
			}
			.validate()
			.is_err()
		);
	}

	#[test]
	fn status_round_trip() {
		for s in AppointmentStatus::ALL {
			assert_eq!(AppointmentStatus::parse(s.as_str()), Some(s));
			// The wire format must match the Postgres enum labels.
			let json = serde_json::to_string(&s).unwrap();
			assert_eq!(json, format!("\"{}\"", s.as_str()));
		}
		for r in Role::ALL {
			let json = serde_json::to_string(&r).unwrap();
			assert_eq!(json, format!("\"{}\"", r.as_str()));
		}
	}
}
