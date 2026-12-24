CREATE TABLE departments (
 id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 name TEXT NOT NULL UNIQUE CHECK (length(trim(name)) > 0),
 description TEXT NOT NULL DEFAULT ''
);
ALTER TABLE doctors ADD COLUMN department_id BIGINT REFERENCES departments(id);
ALTER TABLE doctors ADD COLUMN user_id BIGINT UNIQUE REFERENCES users(id);
ALTER TABLE patients ADD COLUMN user_id BIGINT UNIQUE REFERENCES users(id);
ALTER TABLE appointments ADD COLUMN nurse_user_id BIGINT REFERENCES users(id);
CREATE INDEX appointments_nurse_idx ON appointments(nurse_user_id);

CREATE TABLE medical_records (
 id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 appointment_id BIGINT NOT NULL UNIQUE REFERENCES appointments(id),
 diagnosis TEXT,
 symptoms TEXT,
 treatment TEXT,
 nursing_notes TEXT,
 updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE prescriptions (
 id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 medical_record_id BIGINT NOT NULL REFERENCES medical_records(id),
 instructions TEXT NOT NULL DEFAULT '',
 published BOOLEAN NOT NULL DEFAULT false,
 issued_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE prescription_items (
 id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 prescription_id BIGINT NOT NULL REFERENCES prescriptions(id),
 medication_name TEXT NOT NULL,
 dosage TEXT NOT NULL,
 frequency TEXT NOT NULL DEFAULT '',
 duration TEXT NOT NULL DEFAULT ''
);
CREATE TABLE payments (
 id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 appointment_id BIGINT NOT NULL REFERENCES appointments(id),
 amount NUMERIC(10,2) NOT NULL CHECK (amount > 0),
 payment_method TEXT NOT NULL CHECK (payment_method IN ('cash','card','bank_transfer')),
 status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','paid','refunded')),
 created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX prescription_record_idx ON prescriptions(medical_record_id);
CREATE INDEX item_prescription_idx ON prescription_items(prescription_id);
CREATE INDEX payment_appointment_idx ON payments(appointment_id);

-- Prevent changing the owner of a historical appointment. Cancel and rebook instead.
CREATE FUNCTION preserve_appointment_ownership() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NEW.patient_id IS DISTINCT FROM OLD.patient_id OR NEW.doctor_id IS DISTINCT FROM OLD.doctor_id THEN
  RAISE EXCEPTION 'Cancel and rebook to change patient or doctor' USING ERRCODE = '23514';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER appointment_ownership BEFORE UPDATE ON appointments
FOR EACH ROW EXECUTE FUNCTION preserve_appointment_ownership();
