//! Klien Firestore REST v1 untuk mode sinkronisasi `firestore`.
//!
//! REST Firestore tetap membutuhkan ID token, jadi login memakai Firebase
//! Authentication email/password. Token disimpan di memori sampai hampir
//! kedaluwarsa; kata sandi hanya dibaca saat login.
//!
//! Firestore tidak punya websocket di REST, jadi perangkat mengambil event baru
//! lewat polling seperti mode Google Sheets.

use reqwest::blocking::Client;
use serde_json::{Value, json};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Token dipakai ulang paling lama sampai 60 detik sebelum kedaluwarsa.
const TOKEN_MARGIN_SECS: u64 = 60;

/// Project ID Firebase: 6 sampai 30 karakter, huruf kecil, angka, dan tanda
/// hubung; dimulai dengan huruf dan tidak diakhiri tanda hubung.
pub fn validate_project_id(raw: &str) -> Result<String, String> {
    let value = raw.trim().to_lowercase();
    let valid = (6..=30).contains(&value.len())
        && value.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !value.ends_with('-');
    if !valid {
        return Err(
            "Project ID Firestore tidak valid. Salin dari Firebase Console, contoh: rizkimotor-1a2b3."
                .into(),
        );
    }
    Ok(value)
}

/// Nama resource database tanpa host. `Write.update.name` harus memakai bentuk
/// ini; URL penuh ditolak dengan galat "lacks / at index ...".
pub fn documents_path(project: &str) -> String {
    format!("projects/{project}/databases/(default)/documents")
}

pub fn documents_base(project: &str) -> String {
    format!(
        "https://firestore.googleapis.com/v1/{}",
        documents_path(project)
    )
}

struct CachedToken {
    key: String,
    token: String,
    expires_at: u64,
}

fn cache() -> &'static Mutex<Option<CachedToken>> {
    static CACHE: OnceLock<Mutex<Option<CachedToken>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Buang token tersimpan, misalnya setelah server menolaknya.
pub fn forget_token() {
    if let Ok(mut guard) = cache().lock() {
        *guard = None;
    }
}

fn cache_key(api_key: &str, email: &str) -> String {
    format!("{api_key}\n{email}")
}

/// ID token Firebase untuk satu akun. Token dipakai ulang sampai hampir
/// kedaluwarsa agar setiap putaran sinkronisasi tidak login ulang.
pub fn id_token(
    client: &Client,
    api_key: &str,
    email: &str,
    password: &str,
) -> Result<String, String> {
    let api_key = api_key.trim();
    let email = email.trim();
    let key = cache_key(api_key, email);
    if let Ok(guard) = cache().lock()
        && let Some(cached) = guard.as_ref()
        && cached.key == key
        && now_secs() + TOKEN_MARGIN_SECS < cached.expires_at
    {
        return Ok(cached.token.clone());
    }
    let resp = client
        .post(format!(
            "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key={api_key}"
        ))
        .json(&json!({
            "email": email,
            "password": password,
            "returnSecureToken": true,
        }))
        .send()
        .map_err(|e| format!("Tidak dapat menghubungi Firebase Authentication: {e}"))?;
    let code = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if !(200..300).contains(&code) {
        return Err(auth_error(&body, code));
    }
    let reply: Value = serde_json::from_str(&body)
        .map_err(|_| "Balasan Firebase Authentication tidak valid.".to_string())?;
    let token = reply
        .get("idToken")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Firebase Authentication tidak mengirim ID token.".to_string())?
        .to_string();
    let ttl = reply
        .get("expiresIn")
        .and_then(Value::as_str)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(3600);
    if let Ok(mut guard) = cache().lock() {
        *guard = Some(CachedToken {
            key,
            token: token.clone(),
            expires_at: now_secs() + ttl,
        });
    }
    Ok(token)
}

fn auth_error(body: &str, code: u16) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .pointer("/error/message")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();
    let upper = message.to_uppercase();
    if upper.contains("EMAIL_NOT_FOUND")
        || upper.contains("INVALID_PASSWORD")
        || upper.contains("INVALID_LOGIN_CREDENTIALS")
        || upper.contains("INVALID_EMAIL")
    {
        return "Email atau password Firebase salah.".into();
    }
    if upper.contains("API_KEY_INVALID") || message.contains("API key not valid") {
        return "Web API key Firebase tidak valid. Salin dari Project settings > Your apps.".into();
    }
    if upper.contains("OPERATION_NOT_ALLOWED") || upper.contains("PASSWORD_LOGIN_DISABLED") {
        return "Login email/password belum aktif. Aktifkan di Firebase Authentication > Sign-in method."
            .into();
    }
    if upper.contains("TOO_MANY_ATTEMPTS_TRY_LATER") {
        return "Terlalu banyak percobaan login. Tunggu beberapa menit lalu coba lagi.".into();
    }
    if message.is_empty() {
        return format!("Firebase Authentication menolak login (HTTP {code}).");
    }
    format!("Firebase Authentication menolak login (HTTP {code}). {message}")
}

pub fn firestore_error(body: &str, code: u16) -> String {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let status = parsed
        .as_ref()
        .and_then(|value| value.pointer("/error/status"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let message = parsed
        .as_ref()
        .and_then(|value| value.pointer("/error/message"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let short: String = if message.is_empty() {
        body.chars().take(240).collect()
    } else {
        message.chars().take(240).collect()
    };
    match code {
        401 => format!("Firestore menolak ID token (HTTP 401). {short}"),
        403 => format!(
            "Aturan Firestore menolak akun ini (HTTP 403). Buka Firebase Console > Firestore Database > Rules (bukan Realtime Database), tempel isi firebase/firestore.rules, lalu tekan Publish. {short}"
        ),
        404 => {
            "Project Firestore tidak ditemukan. Periksa Project ID pada Firebase Console.".into()
        }
        400 if status == "FAILED_PRECONDITION" => format!(
            "Firestore belum dibuat di project ini. Buat database Firestore di Firebase Console. {short}"
        ),
        _ => format!("Firestore membalas HTTP {code}. {short}"),
    }
}

/// Token ditolak, sehingga token tersimpan harus dibuang sebelum dicoba lagi.
pub fn token_rejected(body: &str, code: u16) -> bool {
    if code == 401 {
        return true;
    }
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .pointer("/error/status")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .is_some_and(|status| status == "UNAUTHENTICATED")
}

/// Sinyal dokumen terlalu besar, biasanya karena gambar data URL di payload.
pub fn is_too_large(body: &str) -> bool {
    let lower = body.to_lowercase();
    lower.contains("maximum allowed size")
        || lower.contains("too large")
        || lower.contains("request payload size exceeds")
}

fn field_text(field: &Value) -> Option<String> {
    field
        .get("stringValue")
        .and_then(Value::as_str)
        .or_else(|| field.get("timestampValue").and_then(Value::as_str))
        .or_else(|| field.get("integerValue").and_then(Value::as_str))
        .map(str::to_string)
}

/// Satu `Write` untuk event. `serverAt` diisi server lewat transform agar
/// urutannya sama di semua perangkat.
pub fn event_write(project: &str, store_id: &str, event: &Value) -> Result<Value, String> {
    let id = event.get("id").and_then(Value::as_str).unwrap_or_default();
    if id.is_empty() || id.contains('/') || id == "." || id == ".." {
        return Err("ID event tidak bisa dipakai sebagai nama dokumen Firestore.".into());
    }
    let text = |name: &str| {
        event
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let row_id = event.get("rowId").and_then(Value::as_i64).unwrap_or(0);
    let payload = event.get("payload").cloned().unwrap_or_else(|| json!({}));
    Ok(json!({
        "update": {
            "name": format!("{}/stores/{store_id}/events/{id}", documents_path(project)),
            "fields": {
                "id": {"stringValue": id},
                "storeId": {"stringValue": store_id},
                "deviceId": {"stringValue": text("deviceId")},
                "entity": {"stringValue": text("entity")},
                "rowId": {"integerValue": row_id.to_string()},
                "op": {"stringValue": text("op")},
                "payload": {"stringValue": payload.to_string()},
                "createdAt": {"stringValue": text("createdAt")},
            }
        },
        "updateTransforms": [{"fieldPath": "serverAt", "setToServerValue": "REQUEST_TIME"}]
    }))
}

/// Isi `structuredQuery` untuk koleksi event satu toko.
///
/// Filter memakai `GREATER_THAN_OR_EQUAL` karena semua event dalam satu commit
/// mendapat `serverAt` yang sama; event yang sudah terbaca disaring lewat tabel
/// `sync_seen`.
pub fn events_query(entity: Option<&str>, cursor: Option<&str>, limit: u32) -> Value {
    let mut query = json!({
        "from": [{"collectionId": "events"}],
        "limit": limit,
    });
    if let Some(entity) = entity {
        query["where"] = json!({
            "fieldFilter": {
                "field": {"fieldPath": "entity"},
                "op": "EQUAL",
                "value": {"stringValue": entity},
            }
        });
    } else if let Some(cursor) = cursor.filter(|value| !value.is_empty()) {
        // Cursor disimpan sebagai `serverAt|id`; Firestore hanya memakai waktu.
        let server_at = cursor.split_once('|').map_or(cursor, |(at, _)| at);
        query["where"] = json!({
            "fieldFilter": {
                "field": {"fieldPath": "serverAt"},
                "op": "GREATER_THAN_OR_EQUAL",
                "value": {"timestampValue": server_at},
            }
        });
        query["orderBy"] = json!([{"field": {"fieldPath": "serverAt"}, "direction": "ASCENDING"}]);
    }
    query
}

/// Badan `:runQuery`. Endpoint itu hanya menerima parent berupa dokumen, jadi
/// koleksi `events` disebut di `structuredQuery` dan parent-nya dokumen toko.
/// Menaruh koleksi di URL ditolak dengan galat "Document parent name ... lacks".
pub fn run_query_body(project: &str, store_id: &str, query: Value) -> Value {
    json!({
        "parent": format!("{}/stores/{store_id}", documents_path(project)),
        "structuredQuery": query,
    })
}

fn document_event(document: &Value) -> Value {
    let fields = document.get("fields").and_then(Value::as_object);
    let text = |name: &str| fields.and_then(|map| map.get(name)).and_then(field_text);
    let id = text("id")
        .or_else(|| {
            document
                .get("name")
                .and_then(Value::as_str)
                .and_then(|name| name.rsplit('/').next())
                .map(str::to_string)
        })
        .unwrap_or_default();
    let payload = text("payload")
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .unwrap_or_else(|| json!({}));
    json!({
        "id": id,
        "entity": text("entity").unwrap_or_default(),
        "op": text("op").unwrap_or_default(),
        "payload": payload,
        "deviceId": text("deviceId").unwrap_or_default(),
        "serverAt": text("serverAt").unwrap_or_default(),
    })
}

/// Mengubah balasan `runQuery` menjadi daftar event berbentuk sama dengan
/// Supabase, sehingga penerapan event memakai jalur yang sudah ada.
pub fn parse_events(body: &str) -> Result<Vec<Value>, String> {
    let rows: Vec<Value> =
        serde_json::from_str(body).map_err(|e| format!("Balasan Firestore tidak valid: {e}"))?;
    Ok(rows
        .iter()
        .filter_map(|row| row.get("document"))
        .map(document_event)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_project_id() {
        assert_eq!(
            validate_project_id(" rizkimotor-1a2b3 ").unwrap(),
            "rizkimotor-1a2b3"
        );
        assert!(validate_project_id("RizkiMotor").is_ok());
        assert!(validate_project_id("abc").is_err());
        assert!(validate_project_id("1rizkimotor").is_err());
        assert!(validate_project_id("rizkimotor-").is_err());
        assert!(validate_project_id("rizki_motor").is_err());
        assert!(validate_project_id("https://rizkimotor.firebaseapp.com").is_err());
    }

    #[test]
    fn writes_event_document_with_server_time_transform() {
        let event = json!({
            "id": "abc123",
            "deviceId": "dev-1",
            "entity": "products",
            "rowId": 7,
            "op": "upsert",
            "payload": {"id": 7, "name": "Oli"},
            "createdAt": "2026-12-10T07:00:00.000Z",
        });
        let write = event_write(
            "rizkimotor-1a2b3",
            "11111111-1111-4111-8111-111111111111",
            &event,
        )
        .unwrap();

        // Firestore menolak URL penuh; `update.name` harus berupa nama resource.
        let name = write
            .pointer("/update/name")
            .and_then(Value::as_str)
            .unwrap();
        assert_eq!(
            name,
            "projects/rizkimotor-1a2b3/databases/(default)/documents/stores/11111111-1111-4111-8111-111111111111/events/abc123"
        );
        assert!(!name.contains("https://"), "name: {name}");
        assert_eq!(
            write
                .pointer("/update/fields/rowId/integerValue")
                .and_then(Value::as_str),
            Some("7")
        );
        assert_eq!(
            write
                .pointer("/updateTransforms/0/setToServerValue")
                .and_then(Value::as_str),
            Some("REQUEST_TIME")
        );
        let payload = write
            .pointer("/update/fields/payload/stringValue")
            .and_then(Value::as_str)
            .unwrap();
        assert!(payload.contains("\"Oli\""), "payload: {payload}");
    }

    #[test]
    fn rejects_event_id_that_is_not_a_document_name() {
        for id in ["", "a/b", ".", ".."] {
            let event = json!({ "id": id, "payload": {} });
            assert!(
                event_write("rizkimotor-1a2b3", "store", &event).is_err(),
                "id: {id}"
            );
        }
    }

    #[test]
    fn builds_document_name_and_url_separately() {
        assert_eq!(
            documents_path("rizkimotor-1a2b3"),
            "projects/rizkimotor-1a2b3/databases/(default)/documents"
        );
        assert_eq!(
            documents_base("rizkimotor-1a2b3"),
            "https://firestore.googleapis.com/v1/projects/rizkimotor-1a2b3/databases/(default)/documents"
        );
    }

    #[test]
    fn builds_cursor_query_from_server_at() {
        let query = events_query(None, Some("2026-12-10T07:00:00.123456Z|abc"), 200);
        assert_eq!(
            query
                .pointer("/where/fieldFilter/op")
                .and_then(Value::as_str),
            Some("GREATER_THAN_OR_EQUAL")
        );
        assert_eq!(
            query
                .pointer("/where/fieldFilter/value/timestampValue")
                .and_then(Value::as_str),
            Some("2026-12-10T07:00:00.123456Z")
        );
        assert_eq!(
            query
                .pointer("/orderBy/0/direction")
                .and_then(Value::as_str),
            Some("ASCENDING")
        );
        assert!(events_query(None, None, 1).get("where").is_none());
    }

    #[test]
    fn queries_events_under_store_document() {
        let body = run_query_body("rizkimotor-1a2b3", "store-1", events_query(None, None, 200));
        assert_eq!(
            body.pointer("/parent").and_then(Value::as_str),
            Some("projects/rizkimotor-1a2b3/databases/(default)/documents/stores/store-1")
        );
        assert_eq!(
            body.pointer("/structuredQuery/from/0/collectionId")
                .and_then(Value::as_str),
            Some("events")
        );
    }

    #[test]
    fn parses_query_response_to_events() {
        let body = r#"[
            {"readTime": "2026-12-10T07:00:01Z"},
            {"document": {
                "name": "projects/p/databases/(default)/documents/stores/s/events/abc",
                "fields": {
                    "id": {"stringValue": "abc"},
                    "entity": {"stringValue": "products"},
                    "deviceId": {"stringValue": "dev-1"},
                    "op": {"stringValue": "upsert"},
                    "rowId": {"integerValue": "7"},
                    "payload": {"stringValue": "{\"id\":7,\"name\":\"Oli\"}"},
                    "serverAt": {"timestampValue": "2026-12-10T07:00:00.123456Z"}
                }
            }}
        ]"#;
        let events = parse_events(body).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["entity"], "products");
        assert_eq!(events[0]["payload"]["name"], "Oli");
        assert_eq!(events[0]["serverAt"], "2026-12-10T07:00:00.123456Z");
    }

    #[test]
    fn recognises_error_states() {
        let body = r#"{"error":{"code":403,"status":"PERMISSION_DENIED","message":"Missing or insufficient permissions."}}"#;
        assert!(firestore_error(body, 403).contains("firestore.rules"));
        assert!(!token_rejected(body, 403));
        assert!(token_rejected(
            r#"{"error":{"status":"UNAUTHENTICATED"}}"#,
            400
        ));
        assert!(is_too_large(
            r#"{"error":{"message":"Document exceeds the maximum allowed size"}}"#
        ));
        assert!(!is_too_large(
            r#"{"error":{"message":"Missing or insufficient permissions."}}"#
        ));
    }
}
