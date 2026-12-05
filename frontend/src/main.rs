mod api;
mod app;
mod components;
mod format;
mod hooks;
mod pages;
mod session;

fn main() {
	yew::Renderer::<app::App>::new().render();
}
