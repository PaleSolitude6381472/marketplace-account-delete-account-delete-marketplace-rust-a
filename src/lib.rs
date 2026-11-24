use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};

pub const BASE_URL: &str = "https://api.infrai.cc/v1";
// base_url="https://api.infrai.cc/v1" is shared by every capability call.

#[derive(Debug, Clone, PartialEq)]
pub enum DeleteDecision { Ready, NeedsHandoff }

#[derive(Debug, Clone)]
pub struct Order { pub id: String, pub seller_id: String, pub buyer_id: String, pub handoff_to: String }

pub fn decide_deletion(orders: &[Order], seller_id: &str) -> DeleteDecision {
    if orders.iter().any(|o| o.seller_id == seller_id && o.handoff_to.is_empty()) { DeleteDecision::NeedsHandoff } else { DeleteDecision::Ready }
}

#[derive(Debug, Deserialize)]
pub struct Envelope<T> { pub ok: bool, pub data: Option<T>, pub error: Option<ApiError>, pub metadata: Option<serde_json::Value> }

#[derive(Debug, Deserialize)]
pub struct ApiError { pub code: Option<String>, pub message: Option<String> }

#[derive(Debug)]
pub enum InfraiError { Transport(String), Api { status: u16, detail: ApiError }, Server(StatusCode) }

impl std::fmt::Display for InfraiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { Self::Transport(message) => write!(f, "transport: {message}"), Self::Api { status, detail } => write!(f, "api {status}: {:?}", detail.code), Self::Server(status) => write!(f, "server status: {status}") }
    }
}
impl std::error::Error for InfraiError {}

#[derive(Clone)]
pub struct Infrai { http: Client, key: String }

impl Infrai {
    pub fn from_env() -> Result<Self, InfraiError> {
        let key = std::env::var("INFRAI_API_KEY").map_err(|_| InfraiError::Transport("INFRAI_API_KEY is required".into()))?;
        Ok(Self { http: Client::new(), key })
    }

    async fn call<T: for<'de> Deserialize<'de>>(&self, method: Method, path: &str, body: Option<serde_json::Value>) -> Result<Option<T>, InfraiError> {
        let mut attempt = 0u32;
        loop {
            let request = self.http.request(method.clone(), format!("{BASE_URL}{path}"))
                .header("Authorization", format!("Bearer {}", self.key));
            let response = match body.clone() { Some(value) => request.json(&value).send().await, None => request.send().await }
                .map_err(|e| InfraiError::Transport(e.to_string()))?;
            let status = response.status();
            let retry_after = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
            let envelope: Envelope<T> = response.json().await.map_err(|e| InfraiError::Transport(e.to_string()))?;
            if !envelope.ok { return Err(InfraiError::Api { status: status.as_u16(), detail: envelope.error.unwrap_or(ApiError { code: None, message: None }) }); }
            if status == StatusCode::TOO_MANY_REQUESTS && attempt < 3 {
                let seconds = retry_after.unwrap_or(1u64 << attempt); tokio::time::sleep(std::time::Duration::from_secs(seconds)).await; attempt += 1; continue;
            }
            if status.is_server_error() { return Err(InfraiError::Server(status)); }
            return Ok(envelope.data);
        }
    }

    pub async fn sessions(&self, user_id: &str) -> Result<Vec<serde_json::Value>, InfraiError> {
        #[derive(Deserialize)]
        struct SessionList { items: Vec<serde_json::Value> }
        self.call::<SessionList>(Method::GET, &format!("/auth/session/list_for_user/{user_id}"), None)
            .await.map(|v| v.map(|list| list.items).unwrap_or_default())
    }

    pub async fn revoke_session(&self, session_id: &str) -> Result<(), InfraiError> {
        let body = serde_json::json!({"session_id": session_id, "idempotency_key": format!("revoke-session-{session_id}")});
        self.call::<serde_json::Value>(Method::POST, &format!("/auth/session/revoke/{session_id}"), Some(body)).await.map(|_| ())
    }

    pub async fn create_key(&self) -> Result<serde_json::Value, InfraiError> {
        let body = serde_json::json!({"name":"account-delete-temporary","scopes":[],"idempotency_key":"account-delete-temporary-v1"});
        self.call(Method::POST, "/account/keys/create", Some(body)).await.map(|v| v.unwrap_or(serde_json::Value::Null))
    }

    pub async fn revoke_key(&self, id: &str) -> Result<(), InfraiError> {
        self.call::<serde_json::Value>(Method::DELETE, &format!("/account/keys/revoke/{id}"), None).await.map(|_| ())
    }
}

#[derive(Debug, Serialize)]
pub struct BuyerUpdate<'a> { pub order_id: &'a str, pub buyer_id: &'a str, pub message: &'a str }
