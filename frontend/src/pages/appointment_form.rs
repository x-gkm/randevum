use chrono::{Duration, NaiveDate};
use randevum_shared::{Appointment, AppointmentInput, AppointmentStatus, Doctor, Patient};
use serde::{Deserialize, Serialize};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

use super::appointments::DayQuery;
use crate::api::encode;
use crate::app::Route;
use crate::components::{Alert, Input, PageHeader, Select, TextArea, setter, view_fetch};
use crate::format;
use crate::hooks::{Fetch, use_api, use_fetch};

const DURATIONS: [i64; 8] = [10, 15, 20, 30, 45, 60, 90, 120];

/// Optional pre-fill for a new appointment, e.g. from a patient's page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewAppointmentQuery {
	pub date: Option<NaiveDate>,
	pub doctor_id: Option<i64>,
	pub patient_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
struct Form {
	patient: Option<(i64, String)>,
	doctor_id: String,
	date: String,
	start: String,
	duration: String,
	reason: String,
	notes: String,
	status: String,
}

impl Form {
	fn new(q: &NewAppointmentQuery) -> Self {
		Self {
			patient: None,
			doctor_id: q.doctor_id.map(|d| d.to_string()).unwrap_or_default(),
			date: format::iso_date(q.date.unwrap_or_else(format::today)),
			start: "09:00".into(),
			duration: "30".into(),
			reason: String::new(),
			notes: String::new(),
			status: AppointmentStatus::Scheduled.as_str().into(),
		}
	}

	fn from_appointment(a: &Appointment) -> Self {
		Self {
			patient: Some((a.patient_id, a.patient_name.clone())),
			doctor_id: a.doctor_id.to_string(),
			date: format::iso_date(a.starts_at.date()),
			start: a.starts_at.format("%H:%M").to_string(),
			duration: (a.ends_at - a.starts_at).num_minutes().to_string(),
			reason: a.reason.clone().unwrap_or_default(),
			notes: a.notes.clone().unwrap_or_default(),
			status: a.status.as_str().into(),
		}
	}

	fn to_input(&self) -> Result<AppointmentInput, String> {
		let (patient_id, _) = self.patient.clone().ok_or("Choose a patient")?;
		let doctor_id = self.doctor_id.parse().map_err(|_| "Choose a doctor")?;
		let date = format::parse_iso_date(&self.date).ok_or("Enter a valid date")?;
		let start = format::parse_time(&self.start).ok_or("Enter a valid start time")?;
		let minutes: i64 = self.duration.parse().map_err(|_| "Choose a duration")?;
		let starts_at = date.and_time(start);
		let input = AppointmentInput {
			patient_id,
			doctor_id,
			starts_at,
			ends_at: starts_at + Duration::minutes(minutes),
			reason: format::non_empty(&self.reason),
			notes: format::non_empty(&self.notes),
			status: AppointmentStatus::parse(&self.status),
		};
		input.validate()?;
		Ok(input)
	}
}

#[derive(Properties, PartialEq)]
pub struct AppointmentFormProps {
	pub id: Option<i64>,
}

#[function_component]
pub fn AppointmentForm(props: &AppointmentFormProps) -> Html {
	let api = use_api();
	let navigator = use_navigator().expect("inside router");
	let query = use_location()
		.and_then(|l| l.query::<NewAppointmentQuery>().ok())
		.unwrap_or_default();

	let form = use_state(|| Form::new(&query));
	let initialized = use_state(|| props.id.is_none() && query.patient_id.is_none());
	let error = use_state(|| None::<String>);
	let busy = use_state(|| false);

	let (existing, _) =
		use_fetch::<Appointment>(props.id.map(|id| format!("/api/appointments/{id}")));
	let (prefill_patient, _) = use_fetch::<Patient>(match props.id {
		None => query.patient_id.map(|id| format!("/api/patients/{id}")),
		Some(_) => None,
	});
	let (doctors, _) = use_fetch::<Vec<Doctor>>(Some("/api/doctors".into()));

	// Copy loaded data into the form exactly once, so later edits are kept.
	{
		let form = form.clone();
		let initialized = initialized.clone();
		use_effect_with(
			(existing.clone(), prefill_patient.clone()),
			move |(existing, patient)| {
				if !*initialized {
					if let Fetch::Ready(a) = existing {
						form.set(Form::from_appointment(a));
						initialized.set(true);
					} else if let Fetch::Ready(p) = patient {
						let mut next = (*form).clone();
						next.patient = Some((p.id, p.full_name()));
						form.set(next);
						initialized.set(true);
					}
				}
			},
		);
	}

	if let Fetch::Failed(message) = &existing {
		return html! { <div class="alert error">{ message }</div> };
	}
	if !*initialized && props.id.is_some() {
		return html! { <div class="loading">{ "Loading…" }</div> };
	}

	let back_to_day = {
		let navigator = navigator.clone();
		move |date: Option<NaiveDate>| {
			let _ = navigator.push_with_query(
				&Route::Appointments,
				&DayQuery {
					date,
					doctor_id: None,
				},
			);
		}
	};

	let onsubmit = {
		let form = form.clone();
		let error = error.clone();
		let busy = busy.clone();
		let api = api.clone();
		let id = props.id;
		let back_to_day = back_to_day.clone();
		Callback::from(move |e: SubmitEvent| {
			e.prevent_default();
			let input = match form.to_input() {
				Ok(input) => input,
				Err(message) => return error.set(Some(message)),
			};
			let (api, error, busy, back_to_day) = (
				api.clone(),
				error.clone(),
				busy.clone(),
				back_to_day.clone(),
			);
			busy.set(true);
			spawn_local(async move {
				let result = match id {
					Some(id) => {
						api.put::<_, Appointment>(&format!("/api/appointments/{id}"), &input)
							.await
					}
					None => {
						api.post::<_, Appointment>("/api/appointments", &input)
							.await
					}
				};
				busy.set(false);
				match result {
					Ok(a) => back_to_day(Some(a.starts_at.date())),
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	let ondelete = props.id.map(|id| {
		let api = api.clone();
		let error = error.clone();
		let back_to_day = back_to_day.clone();
		let date = format::parse_iso_date(&form.date);
		Callback::from(move |_| {
			if !format::confirm(
				"Delete this appointment permanently? Cancelling keeps it in the history.",
			) {
				return;
			}
			let (api, error, back_to_day) = (api.clone(), error.clone(), back_to_day.clone());
			spawn_local(async move {
				match api.delete(&format!("/api/appointments/{id}")).await {
					Ok(()) => back_to_day(date),
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	});

	// Active doctors, plus the current one when editing an old appointment.
	let doctor_options: Vec<(String, String)> = match &doctors {
		Fetch::Ready(list) => list
			.iter()
			.filter(|d| d.active || d.id.to_string() == form.doctor_id)
			.map(|d| {
				let label = if d.specialty.is_empty() {
					d.full_name.clone()
				} else {
					format!("{} — {}", d.full_name, d.specialty)
				};
				(d.id.to_string(), label)
			})
			.collect(),
		_ => Vec::new(),
	};
	let mut durations: Vec<(String, String)> = DURATIONS
		.iter()
		.map(|m| (m.to_string(), format!("{m} min")))
		.collect();
	if !DURATIONS.iter().any(|m| m.to_string() == form.duration) {
		durations.insert(0, (form.duration.clone(), format!("{} min", form.duration)));
	}
	let statuses = AppointmentStatus::ALL
		.iter()
		.map(|s| (s.as_str().to_owned(), s.label().to_owned()))
		.collect::<Vec<_>>();

	let on_patient = {
		let form = form.clone();
		Callback::from(move |patient: Option<(i64, String)>| {
			let mut next = (*form).clone();
			next.patient = patient;
			form.set(next);
		})
	};

	html! {
		<>
			<PageHeader title={if props.id.is_some() { "Edit appointment" } else { "Book appointment" }} />
			<form class="card form" {onsubmit}>
				<Alert message={(*error).clone()} />
                if props.id.is_some() {
                    <p><strong>{"Patient: "}</strong>{form.patient.as_ref().map(|(_, name)| name.clone()).unwrap_or_default()}</p>
                    <p><strong>{"Doctor: "}</strong>{doctor_options.iter().find(|(id,_)| id == &form.doctor_id).map(|(_,name)| name.clone()).unwrap_or_default()}</p>
                    <p class="muted">{"Cancel and rebook if the patient or doctor must change."}</p>
                } else {
				<PatientPicker selected={form.patient.clone()} onselect={on_patient} />
				{ view_fetch(&doctors, |_| html! {
					<Select label="Doctor" required=true value={form.doctor_id.clone()} options={doctor_options.clone()}
						placeholder={Some(AttrValue::Static("Choose a doctor…"))}
						onchange={setter(&form, |f, v| f.doctor_id = v)} />
				}) }
                }
				<div class="grid-3">
					<Input label="Date" kind="date" required=true value={form.date.clone()}
						oninput={setter(&form, |f, v| f.date = v)} />
					<Input label="Start time" kind="time" required=true value={form.start.clone()}
						oninput={setter(&form, |f, v| f.start = v)} />
					<Select label="Duration" value={form.duration.clone()} options={durations}
						onchange={setter(&form, |f, v| f.duration = v)} />
				</div>
				<Input label="Reason for visit" value={form.reason.clone()}
					oninput={setter(&form, |f, v| f.reason = v)} />
				<TextArea label="Notes" value={form.notes.clone()}
					oninput={setter(&form, |f, v| f.notes = v)} />
				if props.id.is_some() {
					<Select label="Status" value={form.status.clone()} options={statuses}
						onchange={setter(&form, |f, v| f.status = v)} />
				}
				<div class="form-actions">
					if let Some(ondelete) = ondelete {
						<button type="button" class="btn danger-ghost" onclick={ondelete}>{ "Delete" }</button>
					}
					<span class="spacer" />
					<button type="button" class="btn ghost" onclick={Callback::from(move |_| navigator.back())}>{ "Cancel" }</button>
					<button type="submit" class="btn primary" disabled={*busy}>{ "Save" }</button>
				</div>
			</form>
		</>
	}
}

#[derive(Properties, PartialEq)]
struct PatientPickerProps {
	selected: Option<(i64, String)>,
	onselect: Callback<Option<(i64, String)>>,
}

/// Search-as-you-type patient chooser.
#[function_component]
fn PatientPicker(props: &PatientPickerProps) -> Html {
	let search = use_state(String::new);
	let term = search.trim().to_owned();
	let (results, _) = use_fetch::<Vec<Patient>>(
		(props.selected.is_none() && term.chars().count() >= 2)
			.then(|| format!("/api/patients?q={}", encode(&term))),
	);

	if let Some((_, name)) = &props.selected {
		let onselect = props.onselect.clone();
		return html! {
			<div class="field">
				<span class="field-label">{ "Patient" }<span class="required">{ " *" }</span></span>
				<div class="picked">
					<strong>{ name }</strong>
					<button type="button" class="btn small ghost" onclick={Callback::from(move |_| onselect.emit(None))}>
						{ "Change" }
					</button>
				</div>
			</div>
		};
	}

	let list = match &results {
		Fetch::Ready(list) if list.is_empty() => {
			html! { <div class="picker-empty muted">{ "No matching patients." }</div> }
		}
		Fetch::Ready(list) => html! {
			<ul class="picker-results">
				{ for list.iter().take(8).map(|p| {
					let onselect = props.onselect.clone();
					let choice = (p.id, p.full_name());
					html! {
						<li key={p.id}>
							<button type="button" onclick={Callback::from(move |_| onselect.emit(Some(choice.clone())))}>
								<strong>{ p.full_name() }</strong>
								<span class="muted">
									{ [p.national_id.clone(), p.phone.clone(), p.date_of_birth.map(format::date)]
										.into_iter().flatten().collect::<Vec<_>>().join(" · ") }
								</span>
							</button>
						</li>
					}
				}) }
			</ul>
		},
		Fetch::Failed(m) => html! { <div class="alert error">{ m }</div> },
		_ => html! {},
	};

	html! {
		<div class="picker">
			<Input label="Patient" required=true value={(*search).clone()} placeholder="Search by name, ID or phone…"
				oninput={Callback::from(move |v| search.set(v))} />
			{ list }
		</div>
	}
}
