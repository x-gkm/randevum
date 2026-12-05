use serde::de::DeserializeOwned;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;

use crate::api::Api;
use crate::session::{Session, SessionHandle};

#[hook]
pub fn use_session() -> SessionHandle {
	use_context::<SessionHandle>().expect("session context is provided by App")
}

/// The signed-in user's session. Only for components rendered behind the
/// login guard.
#[hook]
pub fn use_current_session() -> Session {
	use_session()
		.as_ref()
		.cloned()
		.expect("rendered only when signed in")
}

#[hook]
pub fn use_api() -> Api {
	Api::new(use_session())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fetch<T> {
	/// Nothing requested (the path was `None`).
	Idle,
	Loading,
	Ready(T),
	Failed(String),
}

/// GETs `path` whenever it changes (or `reload` is emitted). Responses that
/// arrive after a newer request was started are dropped, so fast typing in a
/// search box cannot show stale results.
#[hook]
pub fn use_fetch<T>(path: Option<String>) -> (Fetch<T>, Callback<()>)
where
	T: DeserializeOwned + Clone + 'static,
{
	let api = use_api();
	let state = use_state(|| Fetch::<T>::Loading);
	let version = use_state(|| 0u32);
	let latest = use_mut_ref(|| 0u64);
	{
		let state = state.clone();
		use_effect_with((path, *version), move |(path, _)| {
			let request_id = {
				let mut latest = latest.borrow_mut();
				*latest += 1;
				*latest
			};
			match path.clone() {
				None => state.set(Fetch::Idle),
				Some(path) => spawn_local(async move {
					let result = api.get::<T>(&path).await;
					if *latest.borrow() != request_id {
						return;
					}
					state.set(match result {
						Ok(value) => Fetch::Ready(value),
						Err(err) => Fetch::Failed(err.message),
					});
				}),
			}
		});
	}
	let reload = Callback::from(move |()| version.set(*version + 1));
	((*state).clone(), reload)
}
