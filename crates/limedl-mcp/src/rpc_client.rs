//! Async Aria2 JSON-RPC 2.0 HTTP client targeting `limedl-native` / `limedl-server`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use thiserror::Error;

use crate::models::COMPACT_STATUS_KEYS;

#[derive(Debug, Error)]
pub enum RpcClientError {
    #[error("failed to reach limedl RPC at {url}: {source}")]
    Transport {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("limedl RPC returned HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("limedl RPC error {code}: {message}")]
    RpcError { code: i64, message: String },
    #[error("unexpected limedl RPC response format: {0}")]
    InvalidResponse(String),
}

/// Thin JSON-RPC client that automatically injects `token:<secret>` when configured.
pub struct Aria2RpcClient {
    http: reqwest::Client,
    url: String,
    secret: Option<String>,
    next_id: AtomicU64,
}

impl Aria2RpcClient {
    pub fn new(
        url: impl Into<String>,
        secret: Option<String>,
        timeout: Duration,
    ) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder().timeout(timeout).build()?;
        Ok(Self {
            http,
            url: url.into(),
            secret: secret.filter(|s| !s.is_empty()),
            next_id: AtomicU64::new(1),
        })
    }

    pub async fn call(
        &self,
        method: &str,
        mut params: Vec<Value>,
    ) -> Result<Value, RpcClientError> {
        if let Some(secret) = &self.secret {
            params.insert(0, Value::String(format!("token:{secret}")));
        }

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });

        let response = self
            .http
            .post(&self.url)
            .json(&payload)
            .send()
            .await
            .map_err(|source| RpcClientError::Transport {
                url: self.url.clone(),
                source,
            })?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(RpcClientError::HttpStatus {
                status: status.as_u16(),
                body,
            });
        }

        let body: Value = response
            .json()
            .await
            .map_err(|e| RpcClientError::InvalidResponse(e.to_string()))?;

        if let Some(err) = body.get("error") {
            let code = err.get("code").and_then(Value::as_i64).unwrap_or(-1);
            let message = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown RPC error")
                .to_string();
            return Err(RpcClientError::RpcError { code, message });
        }

        body.get("result")
            .cloned()
            .ok_or_else(|| RpcClientError::InvalidResponse("missing 'result' field".into()))
    }

    pub async fn add_uri(
        &self,
        uris: Vec<String>,
        options: serde_json::Map<String, Value>,
    ) -> Result<String, RpcClientError> {
        let params = vec![
            Value::Array(uris.into_iter().map(Value::String).collect()),
            Value::Object(options),
        ];
        self.call("aria2.addUri", params)
            .await?
            .as_str()
            .map(String::from)
            .ok_or_else(|| RpcClientError::InvalidResponse("expected GID string".into()))
    }

    pub async fn tell_status(&self, gid: &str) -> Result<Value, RpcClientError> {
        let keys = Value::Array(
            COMPACT_STATUS_KEYS
                .iter()
                .map(|k| Value::String((*k).to_string()))
                .collect(),
        );
        self.call(
            "aria2.tellStatus",
            vec![Value::String(gid.to_string()), keys],
        )
        .await
    }

    pub async fn tell_active(&self) -> Result<Vec<Value>, RpcClientError> {
        let keys = status_keys_value();
        self.call("aria2.tellActive", vec![keys])
            .await?
            .as_array()
            .cloned()
            .ok_or_else(|| RpcClientError::InvalidResponse("expected array from tellActive".into()))
    }

    pub async fn tell_waiting(
        &self,
        offset: i64,
        num: usize,
    ) -> Result<Vec<Value>, RpcClientError> {
        let keys = status_keys_value();
        self.call("aria2.tellWaiting", vec![json!(offset), json!(num), keys])
            .await?
            .as_array()
            .cloned()
            .ok_or_else(|| {
                RpcClientError::InvalidResponse("expected array from tellWaiting".into())
            })
    }

    pub async fn tell_stopped(
        &self,
        offset: i64,
        num: usize,
    ) -> Result<Vec<Value>, RpcClientError> {
        let keys = status_keys_value();
        self.call("aria2.tellStopped", vec![json!(offset), json!(num), keys])
            .await?
            .as_array()
            .cloned()
            .ok_or_else(|| {
                RpcClientError::InvalidResponse("expected array from tellStopped".into())
            })
    }

    pub async fn pause(&self, gid: &str) -> Result<Value, RpcClientError> {
        self.call("aria2.pause", vec![Value::String(gid.to_string())])
            .await
    }

    pub async fn unpause(&self, gid: &str) -> Result<Value, RpcClientError> {
        self.call("aria2.unpause", vec![Value::String(gid.to_string())])
            .await
    }

    pub async fn remove(&self, gid: &str) -> Result<Value, RpcClientError> {
        self.call("aria2.remove", vec![Value::String(gid.to_string())])
            .await
    }

    pub async fn get_global_stat(&self) -> Result<Value, RpcClientError> {
        self.call("aria2.getGlobalStat", vec![]).await
    }

    pub async fn change_global_option(
        &self,
        options: serde_json::Map<String, Value>,
    ) -> Result<Value, RpcClientError> {
        self.call("aria2.changeGlobalOption", vec![Value::Object(options)])
            .await
    }

    pub async fn change_option(
        &self,
        gid: &str,
        options: serde_json::Map<String, Value>,
    ) -> Result<Value, RpcClientError> {
        self.call(
            "aria2.changeOption",
            vec![Value::String(gid.to_string()), Value::Object(options)],
        )
        .await
    }
}

fn status_keys_value() -> Value {
    Value::Array(
        COMPACT_STATUS_KEYS
            .iter()
            .map(|k| Value::String((*k).to_string()))
            .collect(),
    )
}
