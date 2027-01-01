mod auth;
mod publish;
mod schema;
mod tools;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json};

pub use auth::McpAuth;

use crate::{App, AppState};

const PROTOCOL_VERSION: &str = "2025-03-26";
const MAX_BODY_BYTES: usize = 256 * 1024;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route(
        "/mcp",
        post(handle).layer(DefaultBodyLimit::max(MAX_BODY_BYTES)),
    )
}

#[derive(Deserialize)]
struct RpcRequest {
    jsonrpc: String,
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Option<Value>,
}

async fn handle(State(state): AppState, headers: HeaderMap, body: Bytes) -> Response {
    let Some(mcp_auth) = state.mcp_auth.as_ref() else {
        return no_store((StatusCode::NOT_FOUND, "MCP endpoint is not enabled").into_response());
    };
    if !auth::origin_allowed(&headers, &state.origin) {
        return no_store((StatusCode::FORBIDDEN, "Invalid request origin").into_response());
    }
    if !mcp_auth.verify(&headers).await {
        return no_store(
            (
                StatusCode::UNAUTHORIZED,
                [(header::WWW_AUTHENTICATE, "Bearer")],
                "Unauthorized",
            )
                .into_response(),
        );
    }

    let request: RpcRequest = match serde_json::from_slice(&body) {
        Ok(req) => req,
        Err(_) => return no_store(rpc_error(Value::Null, -32700, "Parse error")),
    };
    if request.jsonrpc != "2.0" {
        return no_store(rpc_error(
            request.id.unwrap_or(Value::Null),
            -32600,
            "Invalid Request",
        ));
    }

    // JSON-RPC notifications have no id and expect 202 Accepted with no body.
    let Some(id) = request.id else {
        return no_store(StatusCode::ACCEPTED.into_response());
    };

    let response = match request.method.as_str() {
        "initialize" => rpc_result(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "blog-cms",
                    "version": env!("CARGO_PKG_VERSION"),
                },
            }),
        ),
        "ping" => rpc_result(id, json!({})),
        "tools/list" => rpc_result(id, json!({ "tools": schema::definitions() })),
        "tools/call" => handle_tool_call(&state, id, request.params).await,
        _ => rpc_error(id, -32601, "Method not found"),
    };
    no_store(response)
}

async fn handle_tool_call(state: &App, id: Value, params: Option<Value>) -> Response {
    let Some(params) = params.as_ref().and_then(Value::as_object) else {
        return rpc_error(id, -32602, "Invalid params");
    };
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return rpc_error(id, -32602, "Missing tool name");
    };
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match tools::call(state, name, arguments).await {
        Ok(result) => {
            let text = serde_json::to_string_pretty(&result).unwrap_or_else(|_| "{}".into());
            rpc_result(
                id,
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": false,
                }),
            )
        }
        Err(message) => rpc_result(
            id,
            json!({
                "content": [{ "type": "text", "text": message }],
                "isError": true,
            }),
        ),
    }
}

fn rpc_result(id: Value, result: Value) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}

fn rpc_error(id: Value, code: i32, message: &str) -> Response {
    Json(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    }))
    .into_response()
}

fn no_store(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    response
}
