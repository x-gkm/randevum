-- Needed for the exclusion constraint that prevents double-booking a doctor.
CREATE EXTENSION IF NOT EXISTS btree_gist;

CREATE TYPE user_role AS ENUM ('admin', 'staff');
CREATE TYPE appointment_status AS ENUM ('scheduled', 'completed', 'cancelled', 'no_show');

CREATE TABLE users (
	id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
	username      TEXT NOT NULL UNIQUE,
	full_name     TEXT NOT NULL,
	password_hash TEXT NOT NULL,
	role          user_role NOT NULL DEFAULT 'staff',
	created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Only a SHA-256 of each bearer token is stored, so a database leak does not
-- leak usable sessions.
CREATE TABLE sessions (
	token_hash BYTEA PRIMARY KEY,
	user_id    BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
	expires_at TIMESTAMPTZ NOT NULL,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX sessions_user_id_idx ON sessions (user_id);

-- Names use an ICU collation so case-insensitive search (ILIKE) and sorting
-- work for non-ASCII letters such as Ş/ş and Ö/ö even when the database
-- was created with the C locale.
CREATE TABLE doctors (
	id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
	full_name  TEXT COLLATE "und-x-icu" NOT NULL,
	specialty  TEXT NOT NULL DEFAULT '',
	phone      TEXT,
	email      TEXT,
	active     BOOLEAN NOT NULL DEFAULT TRUE,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE patients (
	id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
	first_name    TEXT COLLATE "und-x-icu" NOT NULL,
	last_name     TEXT COLLATE "und-x-icu" NOT NULL,
	national_id   TEXT UNIQUE,
	date_of_birth DATE,
	phone         TEXT,
	email         TEXT,
	address       TEXT,
	notes         TEXT,
	created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX patients_name_idx ON patients (last_name, first_name);

-- Times are clinic-local wall-clock times (TIMESTAMP, not TIMESTAMPTZ):
-- a single clinic books in its own time zone.
CREATE TABLE appointments (
	id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
	-- RESTRICT: deleting a patient or doctor must not silently erase history.
	patient_id BIGINT NOT NULL REFERENCES patients (id) ON DELETE RESTRICT,
	doctor_id  BIGINT NOT NULL REFERENCES doctors (id) ON DELETE RESTRICT,
	starts_at  TIMESTAMP NOT NULL,
	ends_at    TIMESTAMP NOT NULL,
	reason     TEXT,
	notes      TEXT,
	status     appointment_status NOT NULL DEFAULT 'scheduled',
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	CONSTRAINT appointments_time_order CHECK (ends_at > starts_at),
	-- A doctor cannot have two live appointments that overlap. Enforced in the
	-- database so concurrent bookings cannot race past an application check.
	CONSTRAINT appointments_no_overlap EXCLUDE USING gist (
		doctor_id WITH =,
		tsrange(starts_at, ends_at) WITH &&
	) WHERE (status IN ('scheduled', 'completed'))
);
CREATE INDEX appointments_starts_at_idx ON appointments (starts_at);
CREATE INDEX appointments_patient_idx ON appointments (patient_id, starts_at);
