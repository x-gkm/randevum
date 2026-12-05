use randevum_shared::{Doctor, DoctorInput};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::components::{Alert, Input, PageHeader, setter, view_fetch};
use crate::format;
use crate::hooks::{use_api, use_current_session, use_fetch};

/// What the editor panel is showing.
#[derive(Clone, PartialEq)]
enum Editing {
	None,
	New,
	Existing(Doctor),
}

#[function_component]
pub fn Doctors() -> Html {
	let session = use_current_session();
	let api = use_api();
	let (doctors, reload) = use_fetch::<Vec<Doctor>>(Some("/api/doctors".into()));
	let editing = use_state(|| Editing::None);
	let error = use_state(|| None::<String>);
	let admin = session.is_admin();

	let close = {
		let (editing, reload) = (editing.clone(), reload.clone());
		Callback::from(move |saved: bool| {
			editing.set(Editing::None);
			if saved {
				reload.emit(());
			}
		})
	};
	let delete = |d: &Doctor| {
		let (api, error, reload) = (api.clone(), error.clone(), reload.clone());
		let (id, name) = (d.id, d.full_name.clone());
		Callback::from(move |_| {
			if !format::confirm(&format!("Delete {name}?")) {
				return;
			}
			let (api, error, reload) = (api.clone(), error.clone(), reload.clone());
			spawn_local(async move {
				match api.delete(&format!("/api/doctors/{id}")).await {
					Ok(()) => {
						error.set(None);
						reload.emit(());
					}
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	let editor = match &*editing {
		Editing::None => html! {},
		Editing::New => html! { <DoctorEditor doctor={None::<Doctor>} on_close={close.clone()} /> },
		Editing::Existing(d) => {
			html! { <DoctorEditor key={d.id} doctor={Some(d.clone())} on_close={close.clone()} /> }
		}
	};

	html! {
		<>
			<PageHeader title="Doctors">
				if admin {
					<button class="btn primary" onclick={{
						let editing = editing.clone();
						Callback::from(move |_| editing.set(Editing::New))
					}}>{ "Add doctor" }</button>
				}
			</PageHeader>
			{ editor }
			<Alert message={(*error).clone()} />
			<section class="card">
				{ view_fetch(&doctors, |list| {
					if list.is_empty() {
						return html! { <div class="empty">{ "No doctors yet." }</div> };
					}
					html! {
						<div class="table-wrap">
							<table>
								<thead>
									<tr><th>{ "Name" }</th><th>{ "Specialty" }</th><th>{ "Phone" }</th><th>{ "Email" }</th><th>{ "Status" }</th>
									if admin { <th></th> }</tr>
								</thead>
								<tbody>
									{ for list.iter().map(|d| html! {
										<tr key={d.id} class={classes!((!d.active).then_some("row-inactive"))}>
											<td><strong>{ &d.full_name }</strong></td>
											<td>{ if d.specialty.is_empty() { "—".to_owned() } else { d.specialty.clone() } }</td>
											<td>{ format::opt(&d.phone) }</td>
											<td>{ format::opt(&d.email) }</td>
											<td>
												if d.active { <span class="badge status-completed">{ "Active" }</span> }
												else { <span class="badge status-cancelled">{ "Inactive" }</span> }
											</td>
											if admin {
												<td class="row-actions">
													<button class="btn small ghost" onclick={{
														let (editing, d) = (editing.clone(), d.clone());
														Callback::from(move |_| editing.set(Editing::Existing(d.clone())))
													}}>{ "Edit" }</button>
													<button class="btn small danger-ghost" onclick={delete(d)}>{ "Delete" }</button>
												</td>
											}
										</tr>
									}) }
								</tbody>
							</table>
						</div>
					}
				}) }
			</section>
		</>
	}
}

#[derive(Debug, Clone, PartialEq)]
struct Form {
	full_name: String,
	specialty: String,
	phone: String,
	email: String,
	active: bool,
}

#[derive(Properties, PartialEq)]
struct DoctorEditorProps {
	doctor: Option<Doctor>,
	/// `true` if something was saved.
	on_close: Callback<bool>,
}

#[function_component]
fn DoctorEditor(props: &DoctorEditorProps) -> Html {
	let api = use_api();
	let form = use_state(|| match &props.doctor {
		Some(d) => Form {
			full_name: d.full_name.clone(),
			specialty: d.specialty.clone(),
			phone: d.phone.clone().unwrap_or_default(),
			email: d.email.clone().unwrap_or_default(),
			active: d.active,
		},
		None => Form {
			full_name: String::new(),
			specialty: String::new(),
			phone: String::new(),
			email: String::new(),
			active: true,
		},
	});
	let error = use_state(|| None::<String>);

	let onsubmit = {
		let (form, error, api, on_close) = (
			form.clone(),
			error.clone(),
			api.clone(),
			props.on_close.clone(),
		);
		let id = props.doctor.as_ref().map(|d| d.id);
		Callback::from(move |e: SubmitEvent| {
			e.prevent_default();
			let input = DoctorInput {
				full_name: form.full_name.clone(),
				specialty: form.specialty.clone(),
				phone: Some(form.phone.clone()),
				email: Some(form.email.clone()),
				active: form.active,
			}
			.normalized();
			if let Err(message) = input.validate() {
				return error.set(Some(message));
			}
			let (api, error, on_close) = (api.clone(), error.clone(), on_close.clone());
			spawn_local(async move {
				let result = match id {
					Some(id) => {
						api.put::<_, Doctor>(&format!("/api/doctors/{id}"), &input)
							.await
					}
					None => api.post::<_, Doctor>("/api/doctors", &input).await,
				};
				match result {
					Ok(_) => on_close.emit(true),
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};
	let toggle_active = {
		let form = form.clone();
		Callback::from(move |_| {
			let mut next = (*form).clone();
			next.active = !next.active;
			form.set(next);
		})
	};
	let cancel = {
		let on_close = props.on_close.clone();
		Callback::from(move |_| on_close.emit(false))
	};

	html! {
		<form class="card form editor" {onsubmit}>
			<h2>{ if props.doctor.is_some() { "Edit doctor" } else { "Add doctor" } }</h2>
			<Alert message={(*error).clone()} />
			<div class="grid-2">
				<Input label="Full name" required=true value={form.full_name.clone()} oninput={setter(&form, |f, v| f.full_name = v)} />
				<Input label="Specialty" value={form.specialty.clone()} oninput={setter(&form, |f, v| f.specialty = v)} />
				<Input label="Phone" kind="tel" value={form.phone.clone()} oninput={setter(&form, |f, v| f.phone = v)} />
				<Input label="Email" kind="email" value={form.email.clone()} oninput={setter(&form, |f, v| f.email = v)} />
			</div>
			<label class="checkbox">
				<input type="checkbox" checked={form.active} onchange={toggle_active} />
				{ "Active — can take new appointments" }
			</label>
			<div class="form-actions">
				<span class="spacer" />
				<button type="button" class="btn ghost" onclick={cancel}>{ "Cancel" }</button>
				<button type="submit" class="btn primary">{ "Save" }</button>
			</div>
		</form>
	}
}
