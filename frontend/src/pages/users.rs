use randevum_shared::{NewUser, Role, User};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::components::{Alert, Input, PageHeader, Select, setter, view_fetch};
use crate::format;
use crate::hooks::{use_api, use_current_session, use_fetch};

#[derive(Debug, Clone, PartialEq)]
struct Form {
	username: String,
	full_name: String,
	password: String,
	role: String,
}

impl Default for Form {
	fn default() -> Self {
		Self {
			username: String::new(),
			full_name: String::new(),
			password: String::new(),
			role: Role::Receptionist.as_str().into(),
		}
	}
}

#[function_component]
pub fn Users() -> Html {
	let session = use_current_session();
	let api = use_api();
	let (users, reload) = use_fetch::<Vec<User>>(Some("/api/users".into()));
	let form = use_state(Form::default);
	let error = use_state(|| None::<String>);
	let notice = use_state(|| None::<String>);

	let onsubmit = {
		let (form, error, notice, api, reload) = (
			form.clone(),
			error.clone(),
			notice.clone(),
			api.clone(),
			reload.clone(),
		);
		Callback::from(move |e: SubmitEvent| {
			e.prevent_default();
			let input = NewUser {
				username: form.username.trim().to_owned(),
				full_name: form.full_name.trim().to_owned(),
				password: form.password.clone(),
				role: Role::parse(&form.role).unwrap_or(Role::Receptionist),
			};
			if let Err(message) = input.validate() {
				return error.set(Some(message));
			}
			let (form, error, notice, api, reload) = (
				form.clone(),
				error.clone(),
				notice.clone(),
				api.clone(),
				reload.clone(),
			);
			spawn_local(async move {
				match api.post::<_, User>("/api/users", &input).await {
					Ok(user) => {
						error.set(None);
						notice.set(Some(format!("Created user '{}'.", user.username)));
						form.set(Form::default());
						reload.emit(());
					}
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	let delete = |u: &User| {
		let (api, error, notice, reload) =
			(api.clone(), error.clone(), notice.clone(), reload.clone());
		let (id, username) = (u.id, u.username.clone());
		Callback::from(move |_| {
			if !format::confirm(&format!(
				"Delete user '{username}'? They will be signed out immediately."
			)) {
				return;
			}
			let (api, error, notice, reload) =
				(api.clone(), error.clone(), notice.clone(), reload.clone());
			spawn_local(async move {
				match api.delete(&format!("/api/users/{id}")).await {
					Ok(()) => {
						notice.set(None);
						reload.emit(());
					}
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	let roles = Role::ALL
		.iter()
		.map(|r| (r.as_str().to_owned(), r.label().to_owned()))
		.collect::<Vec<_>>();

	html! {
		<>
			<PageHeader title="Users" subtitle={Some(AttrValue::Static("Accounts that can sign in to Randevum."))} />
			<Alert message={(*notice).clone()} kind="success" />
			<section class="card">
				{ view_fetch(&users, |list| html! {
					<div class="table-wrap">
						<table>
							<thead><tr><th>{ "Username" }</th><th>{ "Name" }</th><th>{ "Role" }</th><th>{ "Created" }</th><th></th></tr></thead>
							<tbody>
								{ for list.iter().map(|u| html! {
									<tr key={u.id}>
										<td class="mono">{ &u.username }</td>
										<td>{ &u.full_name }</td>
										<td>{ u.role.label() }</td>
										<td>{ format::date(u.created_at.date_naive()) }</td>
										<td class="row-actions">
											if u.id != session.user.id {
												<button class="btn small danger-ghost" onclick={delete(u)}>{ "Delete" }</button>
											}
										</td>
									</tr>
								}) }
							</tbody>
						</table>
					</div>
				}) }
			</section>
			<form class="card form" {onsubmit}>
				<h2>{ "Add user" }</h2>
				<Alert message={(*error).clone()} />
				<div class="grid-2">
					<Input label="Username" required=true value={form.username.clone()} oninput={setter(&form, |f, v| f.username = v)}
						autocomplete={Some(AttrValue::Static("off"))} />
					<Input label="Full name" required=true value={form.full_name.clone()} oninput={setter(&form, |f, v| f.full_name = v)} />
					<Input label="Initial password" kind="password" required=true value={form.password.clone()}
						autocomplete={Some(AttrValue::Static("new-password"))}
						oninput={setter(&form, |f, v| f.password = v)} />
					<Select label="Role" value={form.role.clone()} options={roles} onchange={setter(&form, |f, v| f.role = v)} />
				</div>
				<div class="form-actions">
					<span class="spacer" />
					<button type="submit" class="btn primary">{ "Create user" }</button>
				</div>
			</form>
		</>
	}
}
