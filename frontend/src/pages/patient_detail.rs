use randevum_shared::{Appointment, Patient};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

use super::appointment_form::NewAppointmentQuery;
use super::appointment_table::AppointmentTable;
use crate::app::Route;
use crate::components::{Alert, PageHeader, view_fetch};
use crate::format;
use crate::hooks::{Fetch, use_api, use_current_session, use_fetch};

#[derive(Properties, PartialEq)]
pub struct PatientDetailProps {
	pub id: i64,
}

#[function_component]
pub fn PatientDetail(props: &PatientDetailProps) -> Html {
	let id = props.id;
	let api = use_api();
	let session = use_current_session();
	let navigator = use_navigator().expect("inside router");
	let error = use_state(|| None::<String>);
	let (patient, _) = use_fetch::<Patient>(Some(format!("/api/patients/{id}")));
	let (history, reload) =
		use_fetch::<Vec<Appointment>>(Some(format!("/api/appointments?patient_id={id}")));

	let Fetch::Ready(p) = &patient else {
		return view_fetch(&patient, |_| html! {});
	};

	let book = {
		let navigator = navigator.clone();
		Callback::from(move |_| {
			let q = NewAppointmentQuery {
				patient_id: Some(id),
				..Default::default()
			};
			let _ = navigator.push_with_query(&Route::NewAppointment, &q);
		})
	};
	let delete = {
		let (api, error, navigator) = (api.clone(), error.clone(), navigator.clone());
		let name = p.full_name();
		Callback::from(move |_| {
			if !format::confirm(&format!("Delete {name}? This cannot be undone.")) {
				return;
			}
			let (api, error, navigator) = (api.clone(), error.clone(), navigator.clone());
			spawn_local(async move {
				match api.delete(&format!("/api/patients/{id}")).await {
					Ok(()) => navigator.push(&Route::Patients),
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	let today = format::today();
	let row = |label: &'static str, value: String| {
		html! {
			<div class="detail-row"><dt>{ label }</dt><dd>{ value }</dd></div>
		}
	};

	html! {
		<>
			<PageHeader title={p.full_name()} subtitle={p.age_on(today).map(|a| AttrValue::from(format!("{a} years old")))}>
				if session.is_admin() {
					<button class="btn danger-ghost" onclick={delete}>{ "Delete" }</button>
				}
				<Link<Route> to={Route::EditPatient { id }} classes="btn">{ "Edit" }</Link<Route>>
				<button class="btn primary" onclick={book}>{ "Book appointment" }</button>
			</PageHeader>
			<Alert message={(*error).clone()} />
			<section class="card">
				<dl class="details">
					{ row("National ID", format::opt(&p.national_id)) }
					{ row("Date of birth", p.date_of_birth.map(format::date).unwrap_or_else(|| "—".into())) }
					{ row("Phone", format::opt(&p.phone)) }
					{ row("Email", format::opt(&p.email)) }
					{ row("Address", format::opt(&p.address)) }
					{ row("Registered", format::date(p.created_at.date_naive())) }
				</dl>
				if let Some(notes) = &p.notes {
					<div class="notes"><h3>{ "Notes" }</h3><p>{ notes }</p></div>
				}
			</section>
			<section class="card">
				<h2>{ "Appointments" }</h2>
				{ view_fetch(&history, |list| {
					// Most recent first.
					let mut list = list.clone();
					list.reverse();
					html! {
						<AppointmentTable appointments={list} on_changed={reload.clone()} show_date=true
							show_patient=false empty_text="This patient has no appointments yet." />
					}
				}) }
			</section>
		</>
	}
}
