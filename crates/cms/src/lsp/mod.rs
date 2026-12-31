mod edits;
mod framing;
mod transform;
mod workspace;

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result};
use axum::{
    extract::{
        Path as AxumPath, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::IntoResponse,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::{
    io::{AsyncWriteExt, BufReader},
    process::Child,
};

use crate::{AppState, WebError, WebResult, load};

pub(crate) const MAX_LSP_MESSAGE: usize = 16 * 1024 * 1024;

pub async fn connect(
    ws: WebSocketUpgrade,
    State(state): AppState,
    AxumPath(slug): AxumPath<String>,
) -> WebResult {
    let permit = state
        .lsp_sessions
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            WebError(
                StatusCode::TOO_MANY_REQUESTS,
                "言語サーバーの同時接続数が上限に達しています。".into(),
            )
        })?;

    let (media, media_dir) = {
        let _guard = state.write.lock().await;
        let article = load(&state.store, &slug)?;
        (article.metadata.media, state.store.media_dir())
    };

    let dir = workspace::prepare(&media, &media_dir)?;
    let child = workspace::spawn_tinymist(dir.path()).map_err(|error| {
        eprintln!("Failed to start tinymist LSP: {error:#}");
        WebError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Tinymist 言語サーバーを起動できませんでした。".into(),
        )
    })?;

    Ok(ws
        .max_message_size(MAX_LSP_MESSAGE)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            let _workspace = dir;
            if let Err(error) = bridge(socket, child, _workspace.path()).await {
                eprintln!("Tinymist LSP session ended: {error:#}");
            }
        })
        .into_response())
}

async fn bridge(socket: WebSocket, mut child: Child, workspace_path: &Path) -> Result<()> {
    let mut stdin = child.stdin.take().context("missing tinymist stdin")?;
    let stdout = child.stdout.take().context("missing tinymist stdout")?;
    let mut reader = BufReader::new(stdout);

    let real_root_uri = workspace::path_to_file_uri(workspace_path);
    let (mut ws_tx, mut ws_rx) = socket.split();
    let tracker = Arc::new(Mutex::new(transform::Tracker::default()));

    let real_root_for_in = real_root_uri.clone();
    let tracker_in = Arc::clone(&tracker);
    let client_to_server = async move {
        while let Some(frame) = ws_rx.next().await {
            let Ok(message) = frame else { break };
            match message {
                Message::Text(text) => {
                    let payload = match serde_json::from_str::<Value>(&text) {
                        Ok(mut value) => {
                            tracker_in
                                .lock()
                                .unwrap()
                                .client_message(&mut value, &real_root_for_in);
                            serde_json::to_string(&value)?
                        }
                        Err(_) => text.to_string(),
                    };
                    framing::write(&mut stdin, payload.as_bytes()).await?;
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
        let _ = stdin.shutdown().await;
        Ok::<(), anyhow::Error>(())
    };

    let server_to_client = async move {
        while let Some(bytes) = framing::read(&mut reader).await? {
            let text = match serde_json::from_slice::<Value>(&bytes) {
                Ok(mut value) => {
                    tracker
                        .lock()
                        .unwrap()
                        .server_message(&mut value, &real_root_uri);
                    serde_json::to_string(&value)?
                }
                Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
            };
            if ws_tx.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
        let _ = ws_tx.close().await;
        Ok::<(), anyhow::Error>(())
    };

    tokio::select! {
        result = client_to_server => result?,
        result = server_to_client => result?,
    }
    let _ = child.kill().await;
    Ok(())
}
