use randevum_shared::{Appointment, AppointmentStatus, StatusUpdate};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

use crate::app::Route;
use crate::components::{Alert, StatusBadge};
use crate::format;
use crate::hooks::use_api;

#[derive(Properties, PartialEq)]
pub struct AppointmentTableProps {
	pub appointments: Vec<Appointment>,
	/// Called after a status change so the parent can refetch.
	pub on_changed: Callback<()>,
	/// Show the date column (for lists spanning several days).
	#[prop_or_default]
	pub show_date: bool,
	#[prop_or(true)]
	pub show_patient: bool,
	#[prop_or(AttrValue::Static("No appointments."))]
	pub empty_text: AttrValue,
}

#[function_component]
pub fn AppointmentTable(props: &AppointmentTableProps) -> Html {
	let api = use_api();
	let error = use_state(|| None::<String>);

	if props.appointments.is_empty() {
		return html! { <div class="empty">{ &props.empty_text }</div> };
	}

	let set_status = |id: i64, status: AppointmentStatus| {
		let api = api.clone();
		let error = error.clone();
		let on_changed = props.on_changed.clone();
		Callback::from(move |_| {
			let (api, error, on_changed) = (api.clone(), error.clone(), on_changed.clone());
			spawn_local(async move {
				let path = format!("/api/appointments/{id}/status");
				match api
					.put::<_, Appointment>(&path, &StatusUpdate { status })
					.await
				{
					Ok(_) => {
						error.set(None);
						on_changed.emit(());
					}
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	let rows = props.appointments.iter().map(|a| {
		let actions = match a.status {
			AppointmentStatus::Scheduled => html! {
				<>
					<button class="btn small success" onclick={set_status(a.id, AppointmentStatus::Completed)}>{ "Done" }</button>
					<button class="btn small" onclick={set_status(a.id, AppointmentStatus::NoShow)}>{ "No-show" }</button>
					<button class="btn small danger-ghost" onclick={set_status(a.id, AppointmentStatus::Cancelled)}>{ "Cancel" }</button>
				</>
			},
			_ => html! {
				<button class="btn small ghost" onclick={set_status(a.id, AppointmentStatus::Scheduled)}>{ "Reopen" }</button>
			},
		};
		html! {
			<tr key={a.id} class={classes!(format!("row-{}", a.status.as_str()))}>
				if props.show_date { <td class="nowrap">{ format::date(a.starts_at.date()) }</td> }
				<td class="nowrap mono">{ format!("{}–{}", format::time(a.starts_at), format::time(a.ends_at)) }</td>
				if props.show_patient {
					<td>
						<Link<Route> to={Route::PatientDetail { id: a.patient_id }}>{ &a.patient_name }</Link<Route>>
					</td>
				}
				<td>{ &a.doctor_name }</td>
				<td class="reason">{ format::opt(&a.reason) }</td>
				<td><StatusBadge status={a.status} /></td>
				<td class="row-actions">
					{ actions }
					<Link<Route> to={Route::EditAppointment { id: a.id }} classes="btn small ghost">{ "Edit" }</Link<Route>>
				</td>
			</tr>
		}
	});

	html! {
		<>
			<Alert message={(*error).clone()} />
			<div class="table-wrap">
				<table>
					<thead>
						<tr>
							if props.show_date { <th>{ "Date" }</th> }
							<th>{ "Time" }</th>
							if props.show_patient { <th>{ "Patient" }</th> }
							<th>{ "Doctor" }</th>
							<th>{ "Reason" }</th>
							<th>{ "Status" }</th>
							<th></th>
						</tr>
					</thead>
					<tbody>{ for rows }</tbody>
				</table>
			</div>
		</>
	}
}
