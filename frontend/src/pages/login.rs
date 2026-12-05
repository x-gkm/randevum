use randevum_shared::{LoginRequest, LoginResponse};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::components::{Alert, Input, setter};
use crate::hooks::{use_api, use_session};
use crate::session::Session;

#[derive(Clone, Default, PartialEq)]
struct Form {
	username: String,
	password: String,
}

#[function_component]
pub fn Login() -> Html {
	let api = use_api();
	let session = use_session();
	let form = use_state(Form::default);
	let error = use_state(|| None::<String>);
	let busy = use_state(|| false);

	let onsubmit = {
		let form = form.clone();
		let error = error.clone();
		let busy = busy.clone();
		Callback::from(move |e: SubmitEvent| {
			e.prevent_default();
			let req = LoginRequest {
				username: form.username.clone(),
				password: form.password.clone(),
			};
			let (api, session, error, busy) =
				(api.clone(), session.clone(), error.clone(), busy.clone());
			busy.set(true);
			spawn_local(async move {
				match api.post::<_, LoginResponse>("/api/auth/login", &req).await {
					// The router guard redirects to the dashboard once a session exists.
					Ok(resp) => session.set(Some(Session { user: resp.user })),
					Err(err) => {
						error.set(Some(err.message));
						busy.set(false);
					}
				}
			});
		})
	};

	html! {
		<div class="login-page">
			<form class="card login-card" {onsubmit}>
				<div class="brand large">
					<span class="brand-mark">{ "R" }</span>
					<span>{ "Randevum" }</span>
				</div>
				<p class="muted">{ "Sign in to manage the clinic." }</p>
				<Alert message={(*error).clone()} />
				<Input label="Username" value={form.username.clone()} required=true
					autocomplete={Some(AttrValue::Static("username"))}
					oninput={setter(&form, |f, v| f.username = v)} />
				<Input label="Password" kind="password" value={form.password.clone()} required=true
					autocomplete={Some(AttrValue::Static("current-password"))}
					oninput={setter(&form, |f, v| f.password = v)} />
				<button class="btn primary block" type="submit" disabled={*busy}>
					{ if *busy { "Signing in…" } else { "Sign in" } }
				</button>
			</form>
		</div>
	}
}
