use yew::prelude::*;
use yew_router::prelude::*;

use crate::api::Api;
use crate::hooks::{use_api, use_session};
use crate::pages;
use crate::session::{Session, SessionHandle};
use randevum_shared::User;

#[derive(Debug, Clone, PartialEq, Routable)]
pub enum Route {
	#[at("/")]
	Dashboard,
	#[at("/login")]
	Login,
	#[at("/appointments")]
	Appointments,
	#[at("/appointments/new")]
	NewAppointment,
	#[at("/appointments/:id")]
	EditAppointment { id: i64 },
	#[at("/patients")]
	Patients,
	#[at("/patients/new")]
	NewPatient,
	#[at("/patients/:id")]
	PatientDetail { id: i64 },
	#[at("/patients/:id/edit")]
	EditPatient { id: i64 },
	#[at("/doctors")]
	Doctors,
	#[at("/users")]
	Users,
	#[at("/clinic/:module")]
    Clinic { module: String },
	#[at("/account")]
	Account,
	#[not_found]
	#[at("/404")]
	NotFound,
}

#[function_component]
pub fn App() -> Html {
	let session: SessionHandle = use_state(|| None);
	// Whether `/api/auth/me` has answered yet; until then we do not know if
	// the browser holds a valid session cookie.
	let checked = use_state(|| false);
	{
		let (session, checked) = (session.clone(), checked.clone());
		use_effect_with((), move |()| {
			let api = Api::new(session.clone());
			wasm_bindgen_futures::spawn_local(async move {
				if let Ok(user) = api.get::<User>("/api/auth/me").await {
					session.set(Some(Session { user }));
				}
				checked.set(true);
			});
		});
	}
	if !*checked {
		return html! { <div class="loading full">{ "Loading…" }</div> };
	}
	html! {
		<ContextProvider<SessionHandle> context={session}>
			<BrowserRouter>
				<Switch<Route> render={|route| html! { <Guard {route} /> }} />
			</BrowserRouter>
		</ContextProvider<SessionHandle>>
	}
}

#[derive(Properties, PartialEq)]
struct GuardProps {
	route: Route,
}

/// Sends signed-out users to the login page and wraps everything else in the
/// app shell.
#[function_component]
fn Guard(props: &GuardProps) -> Html {
	let session = use_session();
	let Some(current) = session.as_ref() else {
		return match props.route {
			Route::Login => html! { <pages::login::Login /> },
			_ => html! { <Redirect<Route> to={Route::Login} /> },
		};
	};

	let front_desk = current.user.role.front_desk();
    let page = match props.route.clone() {
        Route::Clinic { module } => {
            if pages::clinic::modules(current.user.role).iter().any(|(m,_)| *m == module.as_str()) {
                html! { <pages::clinic::Clinic key={module.clone()} module={module.clone()} /> }
            } else { html! { <div class="alert error">{"Access denied"}</div> } }
        }
        Route::Dashboard if !front_desk => html! { <pages::clinic::RoleDashboard /> },
        Route::Appointments | Route::NewAppointment | Route::EditAppointment { .. } |
        Route::Patients | Route::NewPatient | Route::PatientDetail { .. } |
        Route::EditPatient { .. } | Route::Doctors if !front_desk =>
            html! { <div class="alert error">{"Access denied"}</div> },
		Route::Login => return html! { <Redirect<Route> to={Route::Dashboard} /> },
		Route::Dashboard => html! { <pages::dashboard::Dashboard /> },
		Route::Appointments => html! { <pages::appointments::Appointments /> },
		Route::NewAppointment => {
			html! { <pages::appointment_form::AppointmentForm id={None::<i64>} /> }
		}
		Route::EditAppointment { id } => {
			html! { <pages::appointment_form::AppointmentForm id={Some(id)} /> }
		}
		Route::Patients => html! { <pages::patients::Patients /> },
		Route::NewPatient => html! { <pages::patient_form::PatientForm id={None::<i64>} /> },
		Route::PatientDetail { id } => html! { <pages::patient_detail::PatientDetail {id} /> },
		Route::EditPatient { id } => html! { <pages::patient_form::PatientForm id={Some(id)} /> },
		Route::Doctors => html! { <pages::doctors::Doctors /> },
		Route::Users if current.is_admin() => html! { <pages::users::Users /> },
		Route::Users => {
			html! { <div class="alert error">{ "Only administrators can manage users." }</div> }
		}
		Route::Account => html! { <pages::account::Account /> },
		Route::NotFound => html! {
			<div class="empty">
				<h1>{ "Page not found" }</h1>
				<Link<Route> to={Route::Dashboard}>{ "Back to the dashboard" }</Link<Route>>
			</div>
		},
	};
	html! { <Layout route={props.route.clone()}>{ page }</Layout> }
}

#[derive(Properties, PartialEq)]
struct LayoutProps {
	route: Route,
	children: Html,
}

#[function_component]
fn Layout(props: &LayoutProps) -> Html {
	let session = use_session();
	let api = use_api();
	let Some(current) = session.as_ref() else {
		return html! {};
	};

	let logout = {
		let session = session.clone();
		Callback::from(move |_| {
			let api = api.clone();
			let session = session.clone();
			wasm_bindgen_futures::spawn_local(async move {
				// Sign out locally even if the server call fails.
				let _ = api.post::<_, ()>("/api/auth/logout", &()).await;
				session.set(None);
			});
		})
	};

	let section = section_of(&props.route);
	let link = |route: Route, label: &'static str| {
		let active = if matches!(&route, Route::Clinic { .. }) { route == props.route } else { section_of(&route) == section };
		html! {
			<Link<Route> to={route} classes={classes!("nav-link", active.then_some("active"))}>
				{ label }
			</Link<Route>>
		}
	};

	html! {
		<div class="shell">
			<aside class="sidebar">
				<div class="brand">
					<span class="brand-mark">{ "R" }</span>
					<span>{ "Randevum" }</span>
				</div>
				<nav>
					{ link(Route::Dashboard, "Dashboard") }
                    if current.user.role.front_desk() {
					{ link(Route::Appointments, "Appointments") }
					{ link(Route::Patients, "Patients") }
					{ link(Route::Doctors, "Doctors") }
                    }
                    {for pages::clinic::modules(current.user.role).iter().map(|(module,label)| link(Route::Clinic{module:(*module).into()},*label))}
					if current.is_admin() { { link(Route::Users, "Users") } }
				</nav>
				<div class="sidebar-footer">
					<Link<Route> to={Route::Account} classes="user-chip">
						<strong>{ &current.user.full_name }</strong>
						<span class="muted">{ current.user.role.label() }</span>
					</Link<Route>>
					<button class="btn ghost small" onclick={logout}>{ "Sign out" }</button>
				</div>
			</aside>
			<main class="content">{ props.children.clone() }</main>
		</div>
	}
}

/// Groups routes so the nav highlights the right entry on sub-pages.
fn section_of(route: &Route) -> u8 {
	match route {
		Route::Dashboard | Route::Login | Route::NotFound => 0,
		Route::Appointments | Route::NewAppointment | Route::EditAppointment { .. } => 1,
		Route::Patients
		| Route::NewPatient
		| Route::PatientDetail { .. }
		| Route::EditPatient { .. } => 2,
		Route::Doctors => 3,
		Route::Users => 4,
		Route::Account => 5,
        Route::Clinic { .. } => 6,
	}
}
