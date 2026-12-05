use gloo_net::http::{Method, RequestBuilder};
use randevum_shared::ErrorBody;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::session::SessionHandle;

#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
	pub status: u16,
	pub message: String,
}

impl ApiError {
	fn network(err: impl std::fmt::Display) -> Self {
		Self {
			status: 0,
			message: format!("Could not reach the server: {err}"),
		}
	}
}

/// Thin JSON client for the backend. The browser sends the session cookie
/// itself; this marks requests for the CSRF check and signs the user out when
/// the server says the session is no longer valid.
#[derive(Clone, PartialEq)]
pub struct Api {
	session: SessionHandle,
}

impl Api {
	pub fn new(session: SessionHandle) -> Self {
		Self { session }
	}

	pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
		self.request(Method::GET, path, None::<&()>).await
	}

	pub async fn post<B: Serialize, T: DeserializeOwned>(
		&self,
		path: &str,
		body: &B,
	) -> Result<T, ApiError> {
		self.request(Method::POST, path, Some(body)).await
	}

	pub async fn put<B: Serialize, T: DeserializeOwned>(
		&self,
		path: &str,
		body: &B,
	) -> Result<T, ApiError> {
		self.request(Method::PUT, path, Some(body)).await
	}

	pub async fn delete(&self, path: &str) -> Result<(), ApiError> {
		self.request(Method::DELETE, path, None::<&()>).await
	}

	async fn request<B: Serialize, T: DeserializeOwned>(
		&self,
		method: Method,
		path: &str,
		body: Option<&B>,
	) -> Result<T, ApiError> {
		// Required by the server on every state-changing request; other origins
		// cannot add it without a CORS preflight the server never approves.
		let req = RequestBuilder::new(path)
			.method(method)
			.header("X-Requested-With", "randevum");
		let resp = match body {
			Some(body) => req.json(body).map_err(ApiError::network)?.send().await,
			None => req.send().await,
		}
		.map_err(ApiError::network)?;

		let status = resp.status();
		if status == 401 && self.session.is_some() {
			self.session.set(None);
		}
		if !resp.ok() {
			let message = match resp.json::<ErrorBody>().await {
				Ok(body) => body.error,
				Err(_) => format!("Request failed with status {status}"),
			};
			return Err(ApiError { status, message });
		}
		if status == 204 {
			// Lets `T = ()` deserialize from an empty response.
			return serde_json::from_str("null").map_err(ApiError::network);
		}
		resp.json::<T>().await.map_err(ApiError::network)
	}
}

/// Percent-encodes a query-string value.
pub fn encode(value: &str) -> String {
	String::from(js_sys::encode_uri_component(value))
}
