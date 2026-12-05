//! Small presentational building blocks shared by the pages.

use randevum_shared::AppointmentStatus;
use web_sys::{HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};
use yew::prelude::*;

use crate::hooks::Fetch;

#[derive(Properties, PartialEq)]
pub struct InputProps {
	pub label: AttrValue,
	pub value: String,
	pub oninput: Callback<String>,
	#[prop_or(AttrValue::Static("text"))]
	pub kind: AttrValue,
	#[prop_or_default]
	pub required: bool,
	#[prop_or_default]
	pub placeholder: AttrValue,
	#[prop_or_default]
	pub autocomplete: Option<AttrValue>,
}

#[function_component]
pub fn Input(props: &InputProps) -> Html {
	let oninput = {
		let cb = props.oninput.clone();
		Callback::from(move |e: InputEvent| {
			cb.emit(e.target_unchecked_into::<HtmlInputElement>().value())
		})
	};
	html! {
		<label class="field">
			<span class="field-label">
				{ &props.label }
				if props.required { <span class="required">{ " *" }</span> }
			</span>
			<input
				type={props.kind.clone()}
				value={props.value.clone()}
				{oninput}
				required={props.required}
				placeholder={props.placeholder.clone()}
				autocomplete={props.autocomplete.clone()}
			/>
		</label>
	}
}

#[derive(Properties, PartialEq)]
pub struct TextAreaProps {
	pub label: AttrValue,
	pub value: String,
	pub oninput: Callback<String>,
	#[prop_or(3)]
	pub rows: u32,
}

#[function_component]
pub fn TextArea(props: &TextAreaProps) -> Html {
	let oninput = {
		let cb = props.oninput.clone();
		Callback::from(move |e: InputEvent| {
			cb.emit(e.target_unchecked_into::<HtmlTextAreaElement>().value())
		})
	};
	html! {
		<label class="field">
			<span class="field-label">{ &props.label }</span>
			<textarea value={props.value.clone()} {oninput} rows={props.rows.to_string()} />
		</label>
	}
}

#[derive(Properties, PartialEq)]
pub struct SelectProps {
	pub label: AttrValue,
	pub value: String,
	/// `(value, label)` pairs.
	pub options: Vec<(String, String)>,
	pub onchange: Callback<String>,
	#[prop_or_default]
	pub required: bool,
	/// Text of an empty first option; omitted if `None`.
	#[prop_or_default]
	pub placeholder: Option<AttrValue>,
}

#[function_component]
pub fn Select(props: &SelectProps) -> Html {
	let onchange = {
		let cb = props.onchange.clone();
		Callback::from(move |e: Event| {
			cb.emit(e.target_unchecked_into::<HtmlSelectElement>().value())
		})
	};
	html! {
		<label class="field">
			<span class="field-label">
				{ &props.label }
				if props.required { <span class="required">{ " *" }</span> }
			</span>
			<select {onchange} required={props.required}>
				if let Some(p) = &props.placeholder {
					<option value="" selected={props.value.is_empty()}>{ p }</option>
				}
				{ for props.options.iter().map(|(value, label)| html! {
					<option value={value.clone()} selected={*value == props.value}>{ label }</option>
				}) }
			</select>
		</label>
	}
}

#[derive(Properties, PartialEq)]
pub struct AlertProps {
	pub message: Option<String>,
	#[prop_or(AttrValue::Static("error"))]
	pub kind: AttrValue,
}

#[function_component]
pub fn Alert(props: &AlertProps) -> Html {
	match &props.message {
		Some(m) => {
			html! { <div class={classes!("alert", props.kind.to_string())} role="alert">{ m }</div> }
		}
		None => html! {},
	}
}

#[derive(Properties, PartialEq)]
pub struct StatusBadgeProps {
	pub status: AppointmentStatus,
}

#[function_component]
pub fn StatusBadge(props: &StatusBadgeProps) -> Html {
	html! {
		<span class={classes!("badge", format!("status-{}", props.status.as_str()))}>
			{ props.status.label() }
		</span>
	}
}

#[derive(Properties, PartialEq)]
pub struct PageHeaderProps {
	pub title: AttrValue,
	#[prop_or_default]
	pub subtitle: Option<AttrValue>,
	#[prop_or_default]
	pub children: Html,
}

/// Page title with optional actions on the right.
#[function_component]
pub fn PageHeader(props: &PageHeaderProps) -> Html {
	html! {
		<header class="page-header">
			<div>
				<h1>{ &props.title }</h1>
				if let Some(s) = &props.subtitle { <p class="muted">{ s }</p> }
			</div>
			<div class="actions">{ props.children.clone() }</div>
		</header>
	}
}

/// Renders a fetch state, delegating to `view` once data is ready.
pub fn view_fetch<T>(fetch: &Fetch<T>, view: impl FnOnce(&T) -> Html) -> Html {
	match fetch {
		Fetch::Idle => html! {},
		Fetch::Loading => html! { <div class="loading">{ "Loading…" }</div> },
		Fetch::Failed(message) => html! { <div class="alert error">{ message }</div> },
		Fetch::Ready(value) => view(value),
	}
}

/// Clone-modify-set for a form struct held in `use_state`.
pub fn setter<F: Clone + 'static>(
	state: &UseStateHandle<F>,
	apply: impl Fn(&mut F, String) + 'static,
) -> Callback<String> {
	let state = state.clone();
	Callback::from(move |value| {
		let mut next = (*state).clone();
		apply(&mut next, value);
		state.set(next);
	})
}
