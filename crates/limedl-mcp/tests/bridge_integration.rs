//! Integration tests for `Aria2RpcClient` and compact model conversion against
//! a local mock Aria2 JSON-RPC server.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use limedl_mcp::models::{DownloadSummaryView, GlobalStatView};
use limedl_mcp::rpc_client::Aria2RpcClient;
use serde_json::{Value, json};
use tokio::net::TcpListener;

#[derive(Clone, Default)]
struct MockState {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
}

async fn mock_jsonrpc(State(state): State<MockState>, Json(req): Json<Value>) -> Json<Value> {
    let id = req.get("id").cloned().unwrap_or(json!(1));
    let method = req
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let params = req.get("params").cloned().unwrap_or(json!([]));

    state
        .calls
        .lock()
        .unwrap()
        .push((method.clone(), params.clone()));

    let first_is_token = params
        .as_array()
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        == Some("token:secret-123");
    if !first_is_token {
        return Json(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": 1, "message": "Unauthorized" }
        }));
    }

    let result = match method.as_str() {
        "aria2.addUri" => json!("0123456789abcdef"),
        "aria2.tellActive" => json!([{
            "gid": "0123456789abcdef",
            "status": "active",
            "totalLength": "1000",
            "completedLength": "250",
            "downloadSpeed": "512.5",
            "uploadSpeed": "0",
            "connections": "4",
            "dir": "/downloads",
            "files": [{ "path": "/downloads/model.safetensors" }]
        }]),
        "aria2.getGlobalStat" => json!({
            "downloadSpeed": "1024",
            "uploadSpeed": "128",
            "numActive": "1",
            "numWaiting": "2",
            "numStopped": "3"
        }),
        "aria2.pause" | "aria2.unpause" | "aria2.remove" => json!("0123456789abcdef"),
        "aria2.changeGlobalOption" | "aria2.changeOption" => json!("OK"),
        _ => {
            return Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": "Method not found" }
            }));
        }
    };

    Json(json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    }))
}

async fn spawn_mock() -> (String, MockState) {
    let state = MockState::default();
    let app = Router::new()
        .route("/jsonrpc", post(mock_jsonrpc))
        .with_state(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}/jsonrpc"), state)
}

#[tokio::test]
async fn rpc_client_injects_token_and_maps_compact_views() {
    let (url, state) = spawn_mock().await;
    let client =
        Aria2RpcClient::new(url, Some("secret-123".into()), Duration::from_secs(5)).unwrap();

    let gid = client
        .add_uri(
            vec!["https://example.com/model.safetensors".into()],
            serde_json::Map::new(),
        )
        .await
        .unwrap();
    assert_eq!(gid, "0123456789abcdef");

    let active = client.tell_active().await.unwrap();
    assert_eq!(active.len(), 1);
    let view = DownloadSummaryView::from_aria2_value(&active[0]).unwrap();
    assert_eq!(view.gid, "0123456789abcdef");
    assert_eq!(view.file_name.as_deref(), Some("model.safetensors"));
    assert_eq!(view.progress_percent, Some(25.0));
    assert_eq!(view.download_speed_bps, 512.5);

    let stat_raw = client.get_global_stat().await.unwrap();
    let stat = GlobalStatView::from_aria2_value(&stat_raw).unwrap();
    assert_eq!(stat.num_active, 1);
    assert_eq!(stat.num_waiting, 2);
    assert_eq!(stat.num_stopped, 3);
    assert_eq!(stat.download_speed_bps, 1024.0);

    let calls = state.calls.lock().unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0].0, "aria2.addUri");
    assert_eq!(calls[0].1[0], json!("token:secret-123"));
}

#[tokio::test]
async fn rpc_client_surfaces_unauthorized_error() {
    let (url, _) = spawn_mock().await;
    let client = Aria2RpcClient::new(url, Some("wrong".into()), Duration::from_secs(5)).unwrap();
    let err = client.get_global_stat().await.unwrap_err();
    assert!(err.to_string().contains("Unauthorized"));
}
