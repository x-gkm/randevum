use randevum_shared::{Patient, PatientInput};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

use crate::app::Route;
use crate::components::{Alert, Input, PageHeader, TextArea, setter};
use crate::format;
use crate::hooks::{Fetch, use_api, use_fetch};

#[derive(Debug, Clone, Default, PartialEq)]
struct Form {
	first_name: String,
	last_name: String,
	national_id: String,
	date_of_birth: String,
	phone: String,
	email: String,
	address: String,
	notes: String,
}

impl Form {
	fn from_patient(p: &Patient) -> Self {
		let s = |v: &Option<String>| v.clone().unwrap_or_default();
		Self {
			first_name: p.first_name.clone(),
			last_name: p.last_name.clone(),
			national_id: s(&p.national_id),
			date_of_birth: p.date_of_birth.map(format::iso_date).unwrap_or_default(),
			phone: s(&p.phone),
			email: s(&p.email),
			address: s(&p.address),
			notes: s(&p.notes),
		}
	}

	fn to_input(&self) -> Result<PatientInput, String> {
		let date_of_birth = match self.date_of_birth.trim() {
			"" => None,
			s => Some(format::parse_iso_date(s).ok_or("Enter a valid date of birth")?),
		};
		let input = PatientInput {
			first_name: self.first_name.clone(),
			last_name: self.last_name.clone(),
			national_id: Some(self.national_id.clone()),
			date_of_birth,
			phone: Some(self.phone.clone()),
			email: Some(self.email.clone()),
			address: Some(self.address.clone()),
			notes: Some(self.notes.clone()),
		}
		.normalized();
		input.validate(format::today())?;
		Ok(input)
	}
}

#[derive(Properties, PartialEq)]
pub struct PatientFormProps {
	pub id: Option<i64>,
}

#[function_component]
pub fn PatientForm(props: &PatientFormProps) -> Html {
	let api = use_api();
	let navigator = use_navigator().expect("inside router");
	let form = use_state(Form::default);
	let initialized = use_state(|| props.id.is_none());
	let error = use_state(|| None::<String>);
	let busy = use_state(|| false);
	let (existing, _) = use_fetch::<Patient>(props.id.map(|id| format!("/api/patients/{id}")));

	{
		let form = form.clone();
		let initialized = initialized.clone();
		use_effect_with(existing.clone(), move |existing| {
			if let (false, Fetch::Ready(p)) = (*initialized, existing) {
				form.set(Form::from_patient(p));
				initialized.set(true);
			}
		});
	}
	if let Fetch::Failed(message) = &existing {
		return html! { <div class="alert error">{ message }</div> };
	}
	if !*initialized {
		return html! { <div class="loading">{ "Loading…" }</div> };
	}

	let onsubmit = {
		let (form, error, busy, api, navigator) = (
			form.clone(),
			error.clone(),
			busy.clone(),
			api.clone(),
			navigator.clone(),
		);
		let id = props.id;
		Callback::from(move |e: SubmitEvent| {
			e.prevent_default();
			let input = match form.to_input() {
				Ok(input) => input,
				Err(message) => return error.set(Some(message)),
			};
			let (api, error, busy, navigator) =
				(api.clone(), error.clone(), busy.clone(), navigator.clone());
			busy.set(true);
			spawn_local(async move {
				let result = match id {
					Some(id) => {
						api.put::<_, Patient>(&format!("/api/patients/{id}"), &input)
							.await
					}
					None => api.post::<_, Patient>("/api/patients", &input).await,
				};
				busy.set(false);
				match result {
					Ok(p) => navigator.push(&Route::PatientDetail { id: p.id }),
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	html! {
		<>
			<PageHeader title={if props.id.is_some() { "Edit patient" } else { "New patient" }} />
			<form class="card form" {onsubmit}>
				<Alert message={(*error).clone()} />
				<div class="grid-2">
					<Input label="First name" required=true value={form.first_name.clone()} oninput={setter(&form, |f, v| f.first_name = v)} />
					<Input label="Last name" required=true value={form.last_name.clone()} oninput={setter(&form, |f, v| f.last_name = v)} />
					<Input label="National ID" value={form.national_id.clone()} oninput={setter(&form, |f, v| f.national_id = v)} />
					<Input label="Date of birth" kind="date" value={form.date_of_birth.clone()} oninput={setter(&form, |f, v| f.date_of_birth = v)} />
					<Input label="Phone" kind="tel" value={form.phone.clone()} oninput={setter(&form, |f, v| f.phone = v)} />
					<Input label="Email" kind="email" value={form.email.clone()} oninput={setter(&form, |f, v| f.email = v)} />
				</div>
				<Input label="Address" value={form.address.clone()} oninput={setter(&form, |f, v| f.address = v)} />
				<TextArea label="Notes (allergies, chronic conditions, …)" rows={4} value={form.notes.clone()} oninput={setter(&form, |f, v| f.notes = v)} />
				<div class="form-actions">
					<span class="spacer" />
					<button type="button" class="btn ghost" onclick={Callback::from(move |_| navigator.back())}>{ "Cancel" }</button>
					<button type="submit" class="btn primary" disabled={*busy}>{ "Save" }</button>
				</div>
			</form>
		</>
	}
}
