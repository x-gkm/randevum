use randevum_shared::Patient;
use yew::prelude::*;
use yew_router::prelude::*;

use crate::api::encode;
use crate::app::Route;
use crate::components::{PageHeader, view_fetch};
use crate::format;
use crate::hooks::use_fetch;

#[function_component]
pub fn Patients() -> Html {
	let search = use_state(String::new);
	let term = search.trim().to_owned();
	let path = if term.is_empty() {
		"/api/patients".to_owned()
	} else {
		format!("/api/patients?q={}", encode(&term))
	};
	let (patients, _) = use_fetch::<Vec<Patient>>(Some(path));
	let today = format::today();

	let oninput = {
		let search = search.clone();
		Callback::from(move |e: InputEvent| {
			search.set(
				e.target_unchecked_into::<web_sys::HtmlInputElement>()
					.value(),
			)
		})
	};

	html! {
		<>
			<PageHeader title="Patients">
				<Link<Route> to={Route::NewPatient} classes="btn primary">{ "New patient" }</Link<Route>>
			</PageHeader>
			<div class="toolbar card">
				<input class="search" type="search" placeholder="Search by name, national ID or phone…"
					value={(*search).clone()} {oninput} />
			</div>
			<section class="card">
				{ view_fetch(&patients, |list| {
					if list.is_empty() {
						return html! { <div class="empty">{ if term.is_empty() { "No patients yet." } else { "No patients match your search." } }</div> };
					}
					html! {
						<div class="table-wrap">
							<table>
								<thead>
									<tr><th>{ "Name" }</th><th>{ "National ID" }</th><th>{ "Date of birth" }</th><th>{ "Phone" }</th><th>{ "Email" }</th></tr>
								</thead>
								<tbody>
									{ for list.iter().map(|p| html! {
										<tr key={p.id}>
											<td><Link<Route> to={Route::PatientDetail { id: p.id }}>{ format!("{}, {}", p.last_name, p.first_name) }</Link<Route>></td>
											<td class="mono">{ format::opt(&p.national_id) }</td>
											<td>{ match (p.date_of_birth, p.age_on(today)) {
												(Some(d), Some(age)) => format!("{} ({age})", format::date(d)),
												_ => "—".into(),
											} }</td>
											<td>{ format::opt(&p.phone) }</td>
											<td>{ format::opt(&p.email) }</td>
										</tr>
									}) }
								</tbody>
							</table>
							if list.len() >= 200 { <p class="muted small">{ "Showing the first 200 results — refine your search." }</p> }
						</div>
					}
				}) }
			</section>
		</>
	}
}
