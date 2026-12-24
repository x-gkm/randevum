//! Extended clinic modules. Every query uses the authenticated account ID,
//! never an owner ID supplied by a doctor, nurse or patient.
use std::collections::BTreeMap;
use randevum_shared::Role;
use serde_json::{Value, json};
use warp::Filter;
use warp::filters::BoxedFilter;
use super::{ApiResult, json_body, ok};
use crate::auth::{AuthUser, with_auth};
use crate::error::AppError;
use crate::state::{AppState, with_state};

type Form = BTreeMap<String, String>;

pub fn routes(state: AppState) -> BoxedFilter<(ApiResult,)> {
    let list = warp::path!("api" / "clinic" / String)
        .and(warp::get()).and(with_auth(state.clone()))
        .and(with_state(state.clone())).then(list);
    let change = warp::path!("api" / "clinic" / String)
        .and(warp::post()).and(with_auth(state.clone()))
        .and(json_body::<Form>()).and(with_state(state)).then(change);
    list.or(change).unify().boxed()
}

async fn list(module: String, auth: AuthUser, s: AppState) -> ApiResult {
    use Role::*;
    let role = auth.user.role;
    // Explicit projections avoid exposing passwords, internal notes or unrelated records.
    let sql = match (module.as_str(), role) {
        ("departments", Admin | Receptionist) =>
            "SELECT row_to_json(x)::text FROM (SELECT id,name,description FROM departments WHERE $1::bigint > 0 ORDER BY name) x",
        ("links", Admin) =>
            "SELECT row_to_json(x)::text FROM (
              SELECT 'doctor profile' AS kind,id,full_name AS name,user_id,department_id FROM doctors
              UNION ALL SELECT 'patient profile',id,first_name||' '||last_name,user_id,NULL FROM patients
              UNION ALL SELECT role::text||' account',id,username,NULL,NULL FROM users WHERE role IN ('doctor','patient','nurse')
            ) x WHERE $1::bigint > 0 ORDER BY kind,id",
        ("assignments", Admin | Receptionist) =>
            "SELECT row_to_json(x)::text FROM (
              SELECT 'appointment' AS kind,a.id,p.first_name||' '||p.last_name AS name,a.starts_at,a.nurse_user_id
              FROM appointments a JOIN patients p ON p.id=a.patient_id
              UNION ALL SELECT 'nurse account',id,full_name,NULL,NULL FROM users WHERE role='nurse'
            ) x WHERE $1::bigint > 0 ORDER BY kind,id",
        ("directory", Patient) =>
            "SELECT row_to_json(x)::text FROM (SELECT d.id,d.full_name,d.specialty,dep.name AS department FROM doctors d LEFT JOIN departments dep ON dep.id=d.department_id WHERE d.active AND $1::bigint>0 ORDER BY d.full_name) x",
        ("schedule", Doctor | Nurse | Patient) => match role {
            Doctor => "SELECT row_to_json(x)::text FROM (SELECT a.id,p.first_name||' '||p.last_name AS patient,d.full_name AS doctor,a.starts_at,a.ends_at,a.status FROM appointments a JOIN doctors d ON d.id=a.doctor_id JOIN patients p ON p.id=a.patient_id WHERE d.user_id=$1 ORDER BY a.starts_at) x",
            Nurse => "SELECT row_to_json(x)::text FROM (SELECT a.id,p.first_name||' '||p.last_name AS patient,d.full_name AS doctor,a.starts_at,a.ends_at,a.status FROM appointments a JOIN doctors d ON d.id=a.doctor_id JOIN patients p ON p.id=a.patient_id WHERE a.nurse_user_id=$1 ORDER BY a.starts_at) x",
            _ => "SELECT row_to_json(x)::text FROM (SELECT a.id,d.full_name AS doctor,a.starts_at,a.ends_at,a.status FROM appointments a JOIN doctors d ON d.id=a.doctor_id JOIN patients p ON p.id=a.patient_id WHERE p.user_id=$1 ORDER BY a.starts_at) x",
        },
        ("records", Doctor) => "SELECT row_to_json(x)::text FROM (SELECT m.id,m.appointment_id,m.diagnosis,m.symptoms,m.treatment,m.nursing_notes,m.updated_at FROM medical_records m JOIN appointments a ON a.id=m.appointment_id JOIN doctors d ON d.id=a.doctor_id WHERE d.user_id=$1 ORDER BY m.id DESC) x",
        ("records", Nurse) => "SELECT row_to_json(x)::text FROM (SELECT m.id,m.appointment_id,m.diagnosis,m.nursing_notes,m.updated_at FROM medical_records m JOIN appointments a ON a.id=m.appointment_id WHERE a.nurse_user_id=$1 ORDER BY m.id DESC) x",
        ("prescriptions", Doctor) => "SELECT row_to_json(x)::text FROM (SELECT r.id,r.medical_record_id,r.instructions,r.published,r.issued_at,COALESCE((SELECT json_agg(i ORDER BY i.id) FROM prescription_items i WHERE i.prescription_id=r.id),'[]'::json) AS items FROM prescriptions r JOIN medical_records m ON m.id=r.medical_record_id JOIN appointments a ON a.id=m.appointment_id JOIN doctors d ON d.id=a.doctor_id WHERE d.user_id=$1 ORDER BY r.id DESC) x",
        ("prescriptions", Patient) => "SELECT row_to_json(x)::text FROM (SELECT r.id,a.id AS appointment_id,r.instructions,r.issued_at,COALESCE((SELECT json_agg(i ORDER BY i.id) FROM prescription_items i WHERE i.prescription_id=r.id),'[]'::json) AS items FROM prescriptions r JOIN medical_records m ON m.id=r.medical_record_id JOIN appointments a ON a.id=m.appointment_id JOIN patients p ON p.id=a.patient_id WHERE p.user_id=$1 AND r.published ORDER BY r.id DESC) x",
        ("payments", Admin | Accountant) => "SELECT row_to_json(x)::text FROM (SELECT id,appointment_id,amount::text AS amount,payment_method,status,created_at FROM payments WHERE $1::bigint>0 ORDER BY id DESC) x",
        ("billing-appointments", Admin | Accountant) => "SELECT row_to_json(x)::text FROM (SELECT id,starts_at,status FROM appointments WHERE $1::bigint>0 ORDER BY starts_at DESC) x",
        ("payments", Patient) => "SELECT row_to_json(x)::text FROM (SELECT b.id,b.appointment_id,b.amount::text AS amount,b.payment_method,b.status,b.created_at FROM payments b JOIN appointments a ON a.id=b.appointment_id JOIN patients p ON p.id=a.patient_id WHERE p.user_id=$1 ORDER BY b.id DESC) x",
        _ => return Err(AppError::Forbidden),
    };
    let rows = sqlx::query_scalar::<_, String>(sql).bind(auth.user.id).fetch_all(&s.db).await?;
    let values = rows.iter().map(|r| serde_json::from_str::<Value>(r))
        .collect::<Result<Vec<_>, _>>().map_err(AppError::internal)?;
    ok(&values)
}

fn field<'a>(f: &'a Form, key: &str) -> &'a str {
    f.get(key).map(|v| v.trim()).unwrap_or("")
}
fn required<'a>(f: &'a Form, key: &str) -> Result<&'a str, AppError> {
    let value = field(f,key);
    if value.is_empty() || value.len()>4000 {
        Err(AppError::BadRequest(format!("{key} is required (max 4000 bytes)")))
    } else { Ok(value) }
}
fn id(f: &Form, key: &str) -> Result<i64, AppError> {
    required(f,key)?.parse::<i64>().ok().filter(|n| *n>0)
        .ok_or_else(|| AppError::BadRequest(format!("Invalid {key}")))
}
fn amount(f: &Form) -> Result<&str, AppError> {
    let v = required(f,"amount")?;
    let (whole, fraction) = v.split_once('.').unwrap_or((v,""));
    if whole.is_empty() || whole.len()>8 || fraction.len()>2 ||
        !whole.bytes().all(|c| c.is_ascii_digit()) ||
        !fraction.bytes().all(|c| c.is_ascii_digit()) ||
        !v.bytes().any(|c| matches!(c,b'1'..=b'9')) {
        return Err(AppError::BadRequest("Use a positive decimal amount (e.g. 125.50)".into()));
    }
    Ok(v)
}

async fn change(module: String, auth: AuthUser, f: Form, s: AppState) -> ApiResult {
    use Role::*;
    let uid = auth.user.id;
    if f.values().any(|v| v.len()>4000) { return Err(AppError::BadRequest("Field too long".into())); }
    let affected = match (module.as_str(), auth.user.role) {
        ("departments", Admin) =>
            sqlx::query("INSERT INTO departments(name,description) VALUES($1,$2)")
                .bind(required(&f,"name")?).bind(field(&f,"description")).execute(&s.db).await?,
        ("department-link", Admin) =>
            sqlx::query("UPDATE doctors SET department_id=$2 WHERE id=$1")
                .bind(id(&f,"doctor_id")?).bind(id(&f,"department_id")?).execute(&s.db).await?,
        ("doctor-link", Admin) =>
            sqlx::query("UPDATE doctors SET user_id=$2 WHERE id=$1 AND user_id IS NULL AND EXISTS(SELECT 1 FROM users WHERE id=$2 AND role='doctor')")
                .bind(id(&f,"profile_id")?).bind(id(&f,"user_id")?).execute(&s.db).await?,
        ("patient-link", Admin) =>
            sqlx::query("UPDATE patients SET user_id=$2 WHERE id=$1 AND user_id IS NULL AND EXISTS(SELECT 1 FROM users WHERE id=$2 AND role='patient')")
                .bind(id(&f,"profile_id")?).bind(id(&f,"user_id")?).execute(&s.db).await?,
        ("assignments", Admin | Receptionist) =>
            sqlx::query("UPDATE appointments SET nurse_user_id=$2 WHERE id=$1 AND EXISTS(SELECT 1 FROM users WHERE id=$2 AND role='nurse')")
                .bind(id(&f,"appointment_id")?).bind(id(&f,"nurse_user_id")?).execute(&s.db).await?,
        ("book", Patient) => {
            let parse_time = |key| -> Result<chrono::NaiveDateTime, AppError> {
                let raw=required(&f,key)?;
                chrono::NaiveDateTime::parse_from_str(raw,"%Y-%m-%dT%H:%M")
                    .map_err(|_|AppError::BadRequest("Use YYYY-MM-DDTHH:MM for the date and time".into()))
            };
            let start=parse_time("starts_at")?;
            let end=parse_time("ends_at")?;
            if start<=chrono::Local::now().naive_local() || end<=start || (end-start).num_minutes()>randevum_shared::MAX_APPOINTMENT_MINUTES {
                return Err(AppError::BadRequest("Choose a future appointment with a valid duration".into()));
            }
            sqlx::query("INSERT INTO appointments(patient_id,doctor_id,starts_at,ends_at)
                SELECT p.id,d.id,$3,$4 FROM patients p CROSS JOIN doctors d WHERE p.user_id=$1 AND d.id=$2 AND d.active")
                .bind(uid).bind(id(&f,"doctor_id")?).bind(start).bind(end).execute(&s.db).await?
        },
        ("cancel", Patient) =>
            sqlx::query("UPDATE appointments a SET status='cancelled' FROM patients p WHERE a.id=$1 AND a.patient_id=p.id AND p.user_id=$2 AND a.status='scheduled' AND a.starts_at>$3")
                .bind(id(&f,"appointment_id")?).bind(uid).bind(chrono::Local::now().naive_local()).execute(&s.db).await?,
        ("complete", Doctor) =>
            sqlx::query("UPDATE appointments a SET status='completed' FROM doctors d WHERE a.id=$1 AND a.doctor_id=d.id AND d.user_id=$2 AND a.status='scheduled'")
                .bind(id(&f,"appointment_id")?).bind(uid).execute(&s.db).await?,
        ("records", Doctor) =>
            sqlx::query("INSERT INTO medical_records(appointment_id,diagnosis,symptoms,treatment)
              SELECT a.id,$3,$4,$5 FROM appointments a JOIN doctors d ON d.id=a.doctor_id WHERE a.id=$1 AND d.user_id=$2 AND a.status IN ('scheduled','completed')
              ON CONFLICT(appointment_id) DO UPDATE SET diagnosis=EXCLUDED.diagnosis,symptoms=EXCLUDED.symptoms,treatment=EXCLUDED.treatment,updated_at=now()")
                .bind(id(&f,"appointment_id")?).bind(uid).bind(required(&f,"diagnosis")?).bind(field(&f,"symptoms")).bind(field(&f,"treatment")).execute(&s.db).await?,
        ("records", Nurse) =>
            sqlx::query("INSERT INTO medical_records(appointment_id,nursing_notes)
              SELECT id,$3 FROM appointments WHERE id=$1 AND nurse_user_id=$2 AND status IN ('scheduled','completed') FOR UPDATE
              ON CONFLICT(appointment_id) DO UPDATE SET nursing_notes=EXCLUDED.nursing_notes,updated_at=now()")
                .bind(id(&f,"appointment_id")?).bind(uid).bind(required(&f,"nursing_notes")?).execute(&s.db).await?,
        ("prescriptions", Doctor) =>
            sqlx::query("INSERT INTO prescriptions(medical_record_id,instructions)
              SELECT m.id,$3 FROM medical_records m JOIN appointments a ON a.id=m.appointment_id JOIN doctors d ON d.id=a.doctor_id WHERE m.id=$1 AND d.user_id=$2 AND m.diagnosis IS NOT NULL")
                .bind(id(&f,"medical_record_id")?).bind(uid).bind(field(&f,"instructions")).execute(&s.db).await?,
        ("prescription-items", Doctor) =>
            sqlx::query("INSERT INTO prescription_items(prescription_id,medication_name,dosage,frequency,duration)
              SELECT r.id,$3,$4,$5,$6 FROM prescriptions r JOIN medical_records m ON m.id=r.medical_record_id JOIN appointments a ON a.id=m.appointment_id JOIN doctors d ON d.id=a.doctor_id WHERE r.id=$1 AND d.user_id=$2 AND NOT r.published FOR UPDATE OF r")
                .bind(id(&f,"prescription_id")?).bind(uid).bind(required(&f,"medication_name")?).bind(required(&f,"dosage")?).bind(field(&f,"frequency")).bind(field(&f,"duration")).execute(&s.db).await?,
        ("publish", Doctor) =>
            sqlx::query("UPDATE prescriptions r SET published=true FROM medical_records m,appointments a,doctors d WHERE r.id=$1 AND r.medical_record_id=m.id AND m.appointment_id=a.id AND a.doctor_id=d.id AND d.user_id=$2 AND NOT r.published AND EXISTS(SELECT 1 FROM prescription_items i WHERE i.prescription_id=r.id)")
                .bind(id(&f,"prescription_id")?).bind(uid).execute(&s.db).await?,
        ("payments", Admin | Accountant) => {
            let method=required(&f,"payment_method")?;
            if !matches!(method,"cash"|"card"|"bank_transfer") { return Err(AppError::BadRequest("Invalid payment method".into())); }
            sqlx::query("INSERT INTO payments(appointment_id,amount,payment_method) VALUES($1,$2::text::numeric,$3)")
                .bind(id(&f,"appointment_id")?).bind(amount(&f)?).bind(method).execute(&s.db).await?
        },
        ("payment-status", Admin | Accountant) => {
            let status=required(&f,"status")?;
            if !matches!(status,"paid"|"refunded") { return Err(AppError::BadRequest("Invalid payment status".into())); }
            sqlx::query("UPDATE payments SET status=$2 WHERE id=$1 AND ((status='pending' AND $2='paid') OR (status='paid' AND $2='refunded'))")
                .bind(id(&f,"payment_id")?).bind(status).execute(&s.db).await?
        },
        _ => return Err(AppError::Forbidden),
    };
    if affected.rows_affected()==0 { return Err(AppError::NotFound); }
    ok(&json!({"saved": true}))
}
