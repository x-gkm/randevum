use randevum_shared::{ChangePasswordRequest, validate_password};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::components::{Alert, Input, PageHeader, setter};
use crate::hooks::{use_api, use_current_session};

#[derive(Debug, Clone, Default, PartialEq)]
struct Form {
	current: String,
	new: String,
	confirm: String,
}

#[function_component]
pub fn Account() -> Html {
	let session = use_current_session();
	let api = use_api();
	let form = use_state(Form::default);
	let error = use_state(|| None::<String>);
	let notice = use_state(|| None::<String>);

	let onsubmit = {
		let (form, error, notice, api) = (form.clone(), error.clone(), notice.clone(), api.clone());
		Callback::from(move |e: SubmitEvent| {
			e.prevent_default();
			notice.set(None);
			if form.new != form.confirm {
				return error.set(Some("The new passwords do not match".into()));
			}
			if let Err(message) = validate_password(&form.new) {
				return error.set(Some(message));
			}
			let req = ChangePasswordRequest {
				current_password: form.current.clone(),
				new_password: form.new.clone(),
			};
			let (form, error, notice, api) =
				(form.clone(), error.clone(), notice.clone(), api.clone());
			spawn_local(async move {
				match api.post::<_, ()>("/api/auth/password", &req).await {
					Ok(()) => {
						error.set(None);
						form.set(Form::default());
						notice.set(Some(
							"Password changed. Other sessions were signed out.".into(),
						));
					}
					Err(e) => error.set(Some(e.message)),
				}
			});
		})
	};

	html! {
		<>
			<PageHeader title="Account"
				subtitle={Some(AttrValue::from(format!("{} · {} · {}", session.user.full_name, session.user.username, session.user.role.label())))} />
			<form class="card form narrow" {onsubmit}>
				<h2>{ "Change password" }</h2>
				<Alert message={(*error).clone()} />
				<Alert message={(*notice).clone()} kind="success" />
				<Input label="Current password" kind="password" required=true value={form.current.clone()}
					autocomplete={Some(AttrValue::Static("current-password"))}
					oninput={setter(&form, |f, v| f.current = v)} />
				<Input label="New password" kind="password" required=true value={form.new.clone()}
					autocomplete={Some(AttrValue::Static("new-password"))}
					oninput={setter(&form, |f, v| f.new = v)} />
				<Input label="Confirm new password" kind="password" required=true value={form.confirm.clone()}
					autocomplete={Some(AttrValue::Static("new-password"))}
					oninput={setter(&form, |f, v| f.confirm = v)} />
				<div class="form-actions">
					<span class="spacer" />
					<button type="submit" class="btn primary">{ "Change password" }</button>
				</div>
			</form>
		</>
	}
}
