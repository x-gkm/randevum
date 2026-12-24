use randevum_shared::{AppointmentStatus, Dashboard as DashboardData};
use yew::prelude::*;
use yew_router::prelude::*;

use super::appointment_table::AppointmentTable;
use crate::app::Route;
use crate::components::{PageHeader, view_fetch};
use crate::format;
use crate::hooks::{use_current_session, use_fetch};

#[function_component]
pub fn Dashboard() -> Html {
	let session = use_current_session();
	let (data, reload) = use_fetch::<DashboardData>(Some("/api/dashboard".into()));

	let body = view_fetch(&data, |d| {
		let count = |s: AppointmentStatus| d.today.iter().filter(|a| a.status == s).count();
		html! {
			<>
				<div class="stats">
					<Stat label="Appointments today" value={d.today.iter().filter(|a| a.status.blocks_slot()).count().to_string()} />
					<Stat label="Still to see" value={count(AppointmentStatus::Scheduled).to_string()} />
					<Stat label="Seen" value={count(AppointmentStatus::Completed).to_string()} />
					<Stat label="Patients on file" value={d.patient_count.to_string()} />
					<Stat label="Active doctors" value={d.active_doctor_count.to_string()} />
				</div>
				<section class="card">
					<h2>{ "Today's schedule" }</h2>
					<AppointmentTable appointments={d.today.clone()} on_changed={reload.clone()}
						empty_text="No appointments booked for today." />
				</section>
			</>
		}
	});

	let first_name = session
		.user
		.full_name
		.split_whitespace()
		.next()
		.unwrap_or_default()
		.to_owned();
	html! {
		<>
			<PageHeader title={format!("{} dashboard · Hello, {first_name}", session.user.role.label())} subtitle={Some(AttrValue::from(format::weekday_date(format::today())))}>
				<Link<Route> to={Route::NewPatient} classes="btn">{ "New patient" }</Link<Route>>
				<Link<Route> to={Route::NewAppointment} classes="btn primary">{ "Book appointment" }</Link<Route>>
			</PageHeader>
			{ body }
		</>
	}
}

#[derive(Properties, PartialEq)]
struct StatProps {
	label: AttrValue,
	value: AttrValue,
}

#[function_component]
fn Stat(props: &StatProps) -> Html {
	html! {
		<div class="stat card">
			<div class="stat-value">{ &props.value }</div>
			<div class="stat-label">{ &props.label }</div>
		</div>
	}
}
