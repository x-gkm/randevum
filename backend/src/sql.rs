//! Column lists shared between queries. These are macros rather than consts so
//! queries can be assembled with `concat!` and stay `&'static str`, which sqlx
//! requires as proof that no runtime data is spliced into SQL.

/// Public columns of `users`, aliased as `u`.
macro_rules! user_columns {
	() => {
		"u.id, u.username, u.full_name, u.role, u.created_at"
	};
}

macro_rules! patient_columns {
	() => {
		"id, first_name, last_name, national_id, date_of_birth, phone, email, address, notes, \
		 created_at"
	};
}

macro_rules! doctor_columns {
	() => {
		"id, full_name, specialty, phone, email, active, created_at"
	};
}

/// Appointment columns joined with patient and doctor names.
macro_rules! appointment_select {
	() => {
		"SELECT a.id, a.patient_id, p.first_name || ' ' || p.last_name AS patient_name, \
		 a.doctor_id, d.full_name AS doctor_name, a.starts_at, a.ends_at, a.reason, a.notes, \
		 a.status, a.created_at \
		 FROM appointments a \
		 JOIN patients p ON p.id = a.patient_id \
		 JOIN doctors d ON d.id = a.doctor_id"
	};
}
