use randevum_shared::{Role, User};
use yew::UseStateHandle;

/// The signed-in user. The session token itself lives in an HttpOnly cookie
/// that page scripts cannot read; on load the app asks `/api/auth/me` who is
/// signed in instead of keeping anything in local storage.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
	pub user: User,
}

impl Session {
	pub fn is_admin(&self) -> bool {
		self.user.role == Role::Admin
	}
}

/// Provided as context at the app root; `None` means signed out.
pub type SessionHandle = UseStateHandle<Option<Session>>;
