//! Klien Supabase Realtime untuk notifikasi event baru.
//!
//! Realtime hanya menjadi jalur percepatan. Polling empat detik di thread
//! sinkronisasi tetap berjalan sebagai fallback jika websocket terputus.

use crate::auth::AppState;
use crate::database::{DatabaseConfig, looks_like_service_role};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use url::Url;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const JOIN_TIMEOUT: Duration = Duration::from_secs(10);
const HEARTBEAT: Duration = Duration::from_secs(20);
const READ_TIMEOUT: Duration = Duration::from_secs(50);
const OFFLINE_RECHECK: Duration = Duration::from_secs(5);

enum Outcome {
    ConfigChanged,
    Disconnected,
}

/// Mulai klien Realtime sekali saat aplikasi dibuka. Task ini membaca ulang
/// konfigurasi saat koneksi terputus atau konfigurasi berubah.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut backoff = 1u64;
        loop {
            let cfg = match current_config(&app) {
                Some(cfg) => cfg,
                None => {
                    set_status(&app, "off", None);
                    tokio::time::sleep(OFFLINE_RECHECK).await;
                    continue;
                }
            };
            if !cfg.configured
                || !cfg.is_online()
                || cfg.is_sheets()
                || cfg.is_firestore()
                || cfg.store_id.is_empty()
                || cfg.supabase_url.is_empty()
                || cfg.supabase_key.is_empty()
            {
                set_status(&app, "off", None);
                tokio::time::sleep(OFFLINE_RECHECK).await;
                continue;
            }
            if looks_like_service_role(&cfg.supabase_key) {
                set_status(
                    &app,
                    "off",
                    Some("Realtime membutuhkan publishable/anon key.".into()),
                );
                tokio::time::sleep(OFFLINE_RECHECK).await;
                continue;
            }
            set_status(&app, "connecting", None);
            match run(&app, &cfg).await {
                Ok(Outcome::ConfigChanged) => {
                    backoff = 1;
                    continue;
                }
                Ok(Outcome::Disconnected) | Err(()) => {
                    set_status(
                        &app,
                        "reconnecting",
                        Some("Realtime terputus; polling tetap berjalan.".into()),
                    );
                }
            }
            tokio::time::sleep(Duration::from_secs(backoff)).await;
            backoff = (backoff * 2).min(30);
        }
    });
}

fn current_config(app: &AppHandle) -> Option<DatabaseConfig> {
    let state = app.state::<AppState>();
    state.database.lock().ok().map(|cfg| cfg.clone())
}

fn same_connection(app: &AppHandle, cfg: &DatabaseConfig) -> bool {
    current_config(app)
        .map(|current| {
            current.mode == cfg.mode
                && current.configured
                && current.supabase_url == cfg.supabase_url
                && current.supabase_key == cfg.supabase_key
                && current.store_id == cfg.store_id
        })
        .unwrap_or(false)
}

fn set_status(app: &AppHandle, value: &str, error: Option<String>) {
    let state = app.state::<AppState>();
    if let Ok(mut status) = state.sync.lock() {
        status.realtime = value.into();
        status.realtime_error = error;
    }
}

fn websocket_url(cfg: &DatabaseConfig) -> Result<String, ()> {
    let mut url = Url::parse(&cfg.supabase_url).map_err(|_| ())?;
    let scheme = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        _ => return Err(()),
    };
    url.set_scheme(scheme).map_err(|_| ())?;
    url.set_path("/realtime/v1/websocket");
    url.set_query(None);
    url.query_pairs_mut()
        .append_pair("apikey", &cfg.supabase_key)
        .append_pair("vsn", "1.0.0");
    Ok(url.to_string())
}

async fn run(app: &AppHandle, cfg: &DatabaseConfig) -> Result<Outcome, ()> {
    let url = websocket_url(cfg)?;
    let (mut socket, _) = tokio::time::timeout(CONNECT_TIMEOUT, connect_async(url))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())?;
    let topic = format!("realtime:store:{}", cfg.store_id);
    let join = json!({
        "topic": topic,
        "event": "phx_join",
        "payload": {
            "config": {
                "broadcast": { "ack": false, "self": false },
                "presence": { "enabled": false },
                "private": false
            }
        },
        "ref": "1",
        "join_ref": "1"
    });
    socket
        .send(Message::Text(join.to_string().into()))
        .await
        .map_err(|_| ())?;
    if !wait_joined(&mut socket).await {
        return Err(());
    }
    set_status(app, "connected", None);

    let mut heartbeat = tokio::time::interval(HEARTBEAT);
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    heartbeat.tick().await;
    let mut config_check = tokio::time::interval(Duration::from_secs(5));
    config_check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    config_check.tick().await;
    let mut next_ref = 2u64;
    loop {
        tokio::select! {
            _ = config_check.tick() => {
                if !same_connection(app, cfg) {
                    return Ok(Outcome::ConfigChanged);
                }
                // Konfigurasi disimpan ulang bisa sempat menulis "connecting";
                // socket yang masih hidup harus mengembalikan status connected.
                set_status(app, "connected", None);
            }
            _ = heartbeat.tick() => {
                let beat = json!({
                    "topic": "phoenix",
                    "event": "heartbeat",
                    "payload": {},
                    "ref": next_ref.to_string()
                });
                next_ref = next_ref.wrapping_add(1);
                if socket
                    .send(Message::Text(beat.to_string().into()))
                    .await
                    .is_err()
                {
                    return Ok(Outcome::Disconnected);
                }
            }
            message = tokio::time::timeout(READ_TIMEOUT, socket.next()) => {
                match message {
                    Err(_) | Ok(None) => return Ok(Outcome::Disconnected),
                    Ok(Some(Err(_))) => return Ok(Outcome::Disconnected),
                    Ok(Some(Ok(Message::Text(text)))) => {
                        if !handle_text(app, &text) {
                            return Ok(Outcome::Disconnected);
                        }
                    }
                    Ok(Some(Ok(Message::Ping(payload)))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            return Ok(Outcome::Disconnected);
                        }
                    }
                    Ok(Some(Ok(Message::Close(_)))) => return Ok(Outcome::Disconnected),
                    _ => {}
                }
            }
        }
    }
}

async fn wait_joined(
    socket: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
) -> bool {
    let timer = tokio::time::sleep(JOIN_TIMEOUT);
    tokio::pin!(timer);
    loop {
        tokio::select! {
            _ = &mut timer => return false,
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    let Ok(value) = serde_json::from_str::<Value>(&text) else {
                        continue;
                    };
                    match value.get("event").and_then(Value::as_str).unwrap_or("") {
                        "phx_reply" => {
                            return value
                                .pointer("/payload/status")
                                .and_then(Value::as_str)
                                == Some("ok");
                        }
                        "phx_error" | "phx_close" => return false,
                        _ => {}
                    }
                }
                Some(Ok(Message::Ping(payload))) => {
                    if socket.send(Message::Pong(payload)).await.is_err() {
                        return false;
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return false,
                _ => {}
            }
        }
    }
}

fn handle_text(app: &AppHandle, text: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return true;
    };
    match value.get("event").and_then(Value::as_str).unwrap_or("") {
        "broadcast" => {
            if value.pointer("/payload/event").and_then(Value::as_str) == Some("db-change") {
                let state = app.state::<AppState>();
                state.wake_sync();
            }
            true
        }
        "phx_error" | "phx_close" => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(url: &str, key: &str, store: &str) -> DatabaseConfig {
        DatabaseConfig {
            mode: "supabase".into(),
            supabase_url: url.into(),
            supabase_key: key.into(),
            store_id: store.into(),
            configured: true,
            ..DatabaseConfig::blank()
        }
    }

    #[test]
    fn builds_supabase_websocket_url() {
        let cfg = config(
            "https://example.supabase.co",
            "sb_publishable_key+with/slash",
            "11111111-1111-1111-1111-111111111111",
        );
        let url = websocket_url(&cfg).unwrap();
        assert!(url.starts_with("wss://example.supabase.co/realtime/v1/websocket?"));
        assert!(url.contains("vsn=1.0.0"));
        assert!(url.contains("apikey=sb_publishable_key%2Bwith%2Fslash"));
    }

    #[test]
    fn builds_local_websocket_url() {
        let cfg = config(
            "http://localhost:54321",
            "anon",
            "22222222-2222-2222-2222-222222222222",
        );
        let url = websocket_url(&cfg).unwrap();
        assert!(url.starts_with("ws://localhost:54321/realtime/v1/websocket?"));
    }

    #[test]
    fn recognises_database_change_broadcast() {
        // Hanya memastikan bentuk pesan Supabase yang diterima parser.
        let text = r#"{"topic":"realtime:store:x","event":"broadcast","payload":{"event":"db-change","type":"broadcast","payload":{"store_id":"x"}}}"#;
        let value: Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            value.get("event").and_then(Value::as_str),
            Some("broadcast")
        );
        assert_eq!(
            value.pointer("/payload/event").and_then(Value::as_str),
            Some("db-change")
        );
    }
}
