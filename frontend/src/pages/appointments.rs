use chrono::{Days, NaiveDate};
use randevum_shared::{Appointment, Doctor};
use serde::{Deserialize, Serialize};
use yew::prelude::*;
use yew_router::prelude::*;

use super::appointment_table::AppointmentTable;
use crate::app::Route;
use crate::components::{PageHeader, Select, view_fetch};
use crate::format;
use crate::hooks::{Fetch, use_fetch};

/// Query string of the appointments page, so the selected day survives
/// navigation and can be linked to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DayQuery {
	pub date: Option<NaiveDate>,
	pub doctor_id: Option<i64>,
}

#[function_component]
pub fn Appointments() -> Html {
	let navigator = use_navigator().expect("inside router");
	let query = use_location()
		.and_then(|l| l.query::<DayQuery>().ok())
		.unwrap_or_default();
	let date = query.date.unwrap_or_else(format::today);

	let mut path = format!("/api/appointments?date={}", format::iso_date(date));
	if let Some(doctor_id) = query.doctor_id {
		path.push_str(&format!("&doctor_id={doctor_id}"));
	}
	let (appointments, reload) = use_fetch::<Vec<Appointment>>(Some(path));
	let (doctors, _) = use_fetch::<Vec<Doctor>>(Some("/api/doctors".into()));

	let go = {
		let navigator = navigator.clone();
		move |q: DayQuery| {
			let _ = navigator.replace_with_query(&Route::Appointments, &q);
		}
	};
	let shift = |days: i64| {
		let go = go.clone();
		let doctor_id = query.doctor_id;
		let target = if days >= 0 {
			date.checked_add_days(Days::new(days as u64))
		} else {
			date.checked_sub_days(Days::new(days.unsigned_abs()))
		}
		.unwrap_or(date);
		Callback::from(move |_| {
			go(DayQuery {
				date: Some(target),
				doctor_id,
			})
		})
	};
	let on_date = {
		let go = go.clone();
		let doctor_id = query.doctor_id;
		Callback::from(move |e: Event| {
			let value = e
				.target_unchecked_into::<web_sys::HtmlInputElement>()
				.value();
			if let Some(d) = format::parse_iso_date(&value) {
				go(DayQuery {
					date: Some(d),
					doctor_id,
				});
			}
		})
	};
	let on_doctor = {
		let go = go.clone();
		Callback::from(move |v: String| {
			go(DayQuery {
				date: Some(date),
				doctor_id: v.parse().ok(),
			})
		})
	};

	let doctor_options = match &doctors {
		Fetch::Ready(list) => list
			.iter()
			.map(|d| (d.id.to_string(), d.full_name.clone()))
			.collect(),
		_ => Vec::new(),
	};
	let new_link = {
		let navigator = navigator.clone();
		Callback::from(move |_| {
			let _ = navigator.push_with_query(
				&Route::NewAppointment,
				&DayQuery {
					date: Some(date),
					doctor_id: None,
				},
			);
		})
	};

	html! {
		<>
			<PageHeader title="Appointments" subtitle={Some(AttrValue::from(format::weekday_date(date)))}>
				<button class="btn primary" onclick={new_link}>{ "Book appointment" }</button>
			</PageHeader>
			<div class="toolbar card">
				<div class="day-nav">
					<button class="btn" onclick={shift(-1)} aria-label="Previous day">{ "‹" }</button>
					<input type="date" value={format::iso_date(date)} onchange={on_date} />
					<button class="btn" onclick={shift(1)} aria-label="Next day">{ "›" }</button>
					<button class="btn ghost" onclick={{
						let go = go.clone();
						let doctor_id = query.doctor_id;
						Callback::from(move |_| go(DayQuery { date: None, doctor_id }))
					}}>{ "Today" }</button>
				</div>
				<div class="toolbar-filter">
					<Select label="Doctor" value={query.doctor_id.map(|d| d.to_string()).unwrap_or_default()}
						options={doctor_options} onchange={on_doctor}
						placeholder={Some(AttrValue::Static("All doctors"))} />
				</div>
			</div>
			<section class="card">
				{ view_fetch(&appointments, |list| html! {
					<AppointmentTable appointments={list.clone()} on_changed={reload.clone()}
						empty_text="No appointments on this day." />
				}) }
			</section>
		</>
	}
}
