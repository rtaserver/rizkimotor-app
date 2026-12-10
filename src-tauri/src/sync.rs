use crate::auth::AppState;
use crate::database::DatabaseConfig;
use crate::stock;
use chrono::Local;
use reqwest::blocking::Client;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::time::Duration;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub state: String,
    pub last_sync: Option<String>,
    pub pending: i64,
    pub failed: i64,
    pub last_error: Option<String>,
    pub schema_ready: bool,
    /// off | connecting | connected | reconnecting | error
    pub realtime: String,
    pub realtime_error: Option<String>,
}

impl Default for SyncStatus {
    fn default() -> Self {
        Self {
            state: "local".into(),
            last_sync: None,
            pending: 0,
            failed: 0,
            last_error: None,
            schema_ready: false,
            realtime: "off".into(),
            realtime_error: None,
        }
    }
}

struct TableSpec {
    name: &'static str,
    columns: &'static [&'static str],
}

const TABLES: &[TableSpec] = &[
    TableSpec {
        name: "store_profile",
        columns: &[
            "id",
            "store_name",
            "store_address",
            "store_phone",
            "receipt_footer",
        ],
    },
    TableSpec {
        name: "users",
        columns: &[
            "id",
            "username",
            "name",
            "password_hash",
            "role",
            "active",
            "created_at",
            "avatar",
        ],
    },
    TableSpec {
        name: "categories",
        columns: &["id", "name", "parent_id"],
    },
    TableSpec {
        name: "products",
        columns: &[
            "id",
            "code",
            "name",
            "second_name",
            "description",
            "image",
            "category_id",
            "cost_price",
            "sell_price",
            "reseller_price",
            "stock",
            "stock_base",
            "min_stock",
            "active",
            "updated_at",
        ],
    },
    TableSpec {
        name: "customers",
        columns: &[
            "id",
            "name",
            "phone",
            "address",
            "note",
            "active",
            "created_at",
            "updated_at",
        ],
    },
    TableSpec {
        name: "purchase_orders",
        columns: &[
            "id",
            "number",
            "supplier_name",
            "supplier_phone",
            "supplier_address",
            "order_date",
            "note",
            "status",
            "total",
            "created_at",
            "updated_at",
            "received_at",
        ],
    },
    TableSpec {
        name: "sales",
        columns: &[
            "id",
            "invoice",
            "cashier_id",
            "cashier_name",
            "customer_id",
            "subtotal",
            "discount",
            "total",
            "paid",
            "change",
            "method",
            "payment_method",
            "price_type",
            "note",
            "created_at",
        ],
    },
    TableSpec {
        name: "debts",
        columns: &[
            "id",
            "transaction_id",
            "customer_id",
            "amount",
            "paid",
            "status",
            "due_date",
            "created_at",
            "updated_at",
        ],
    },
    TableSpec {
        name: "sale_items",
        columns: &[
            "id",
            "sale_id",
            "product_id",
            "code",
            "name",
            "price",
            "qty",
            "line_total",
        ],
    },
    TableSpec {
        name: "purchase_order_items",
        columns: &[
            "id",
            "purchase_id",
            "product_id",
            "code",
            "name",
            "qty",
            "cost_price",
            "line_total",
        ],
    },
    TableSpec {
        name: "stock_movements",
        columns: &[
            "id",
            "product_id",
            "change",
            "stock_after",
            "note",
            "user_name",
            "created_at",
        ],
    },
];

const AUTOINCREMENT_TABLES: &[&str] = &[
    "users",
    "categories",
    "products",
    "customers",
    "purchase_orders",
    "sales",
    "debts",
    "sale_items",
    "purchase_order_items",
    "stock_movements",
];

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sync_outbox (
            id TEXT PRIMARY KEY,
            entity TEXT NOT NULL,
            row_id INTEGER NOT NULL,
            op TEXT NOT NULL,
            payload TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS sync_seen (
            id TEXT PRIMARY KEY,
            seen_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE TABLE IF NOT EXISTS sync_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS sync_errors (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            event_id TEXT NOT NULL,
            server_at TEXT NOT NULL DEFAULT '',
            message TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE INDEX IF NOT EXISTS idx_sync_outbox_entity_row
            ON sync_outbox (entity, row_id);
        INSERT OR IGNORE INTO sync_meta (key, value) VALUES ('applying', '0');",
    )?;
    let has_server_at = {
        let mut stmt = conn.prepare("PRAGMA table_info(sync_errors)")?;
        let columns = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        columns.iter().any(|name| name == "server_at")
    };
    if !has_server_at {
        conn.execute(
            "ALTER TABLE sync_errors ADD COLUMN server_at TEXT NOT NULL DEFAULT ''",
            [],
        )?;
    }
    Ok(())
}

fn drop_triggers(conn: &Connection) -> rusqlite::Result<()> {
    for spec in TABLES {
        conn.execute_batch(&format!(
            "DROP TRIGGER IF EXISTS sync_{name}_insert;
             DROP TRIGGER IF EXISTS sync_{name}_update;
             DROP TRIGGER IF EXISTS sync_{name}_delete;",
            name = spec.name
        ))?;
    }
    Ok(())
}

fn install_triggers(conn: &Connection, spec: &TableSpec) -> rusqlite::Result<()> {
    let json_pairs = spec
        .columns
        .iter()
        .map(|c| format!("'{}', NEW.\"{}\"", c, c))
        .collect::<Vec<_>>()
        .join(", ");
    let delete_pairs = if spec.name == "stock_movements" {
        "'id', OLD.\"id\", 'product_id', OLD.\"product_id\"".to_string()
    } else {
        "'id', OLD.\"id\"".to_string()
    };
    let when = "COALESCE((SELECT value FROM sync_meta WHERE key='applying'), '0') <> '1'";
    let stamp = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";
    let sql = format!(
        "DROP TRIGGER IF EXISTS sync_{name}_insert;
         CREATE TRIGGER sync_{name}_insert AFTER INSERT ON \"{name}\"
         WHEN {when}
         BEGIN
             DELETE FROM sync_outbox WHERE entity = '{name}' AND row_id = NEW.\"id\";
             INSERT INTO sync_outbox (id, entity, row_id, op, payload, created_at)
             VALUES (lower(hex(randomblob(16))), '{name}', NEW.\"id\", 'upsert',
                     json_object({json_pairs}), {stamp});
         END;
         DROP TRIGGER IF EXISTS sync_{name}_update;
         CREATE TRIGGER sync_{name}_update AFTER UPDATE ON \"{name}\"
         WHEN {when}
         BEGIN
             DELETE FROM sync_outbox WHERE entity = '{name}' AND row_id = NEW.\"id\";
             INSERT INTO sync_outbox (id, entity, row_id, op, payload, created_at)
             VALUES (lower(hex(randomblob(16))), '{name}', NEW.\"id\", 'upsert',
                     json_object({json_pairs}), {stamp});
         END;
         DROP TRIGGER IF EXISTS sync_{name}_delete;
         CREATE TRIGGER sync_{name}_delete AFTER DELETE ON \"{name}\"
         WHEN {when}
         BEGIN
             DELETE FROM sync_outbox WHERE entity = '{name}' AND row_id = OLD.\"id\";
             INSERT INTO sync_outbox (id, entity, row_id, op, payload, created_at)
             VALUES (lower(hex(randomblob(16))), '{name}', OLD.\"id\", 'delete',
                     json_object({delete_pairs}), {stamp});
         END;",
        name = spec.name
    );
    conn.execute_batch(&sql)
}

fn hash_device(value: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Mengulang event yang gagal dengan memundurkan cursor ke `server_at`
/// paling awal dan menghapus penanda `sync_seen` untuk event tersebut.
pub fn retry_failed_events(conn: &Connection, cfg: &DatabaseConfig) -> Result<(), String> {
    let min: Option<String> = conn
        .query_row(
            "SELECT MIN(server_at) FROM sync_errors WHERE server_at <> ''",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let failed: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_errors", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if failed == 0 {
        return Ok(());
    }
    // Putar ulang juga event milik perangkat ini. Tanpa itu, perubahan lokal
    // yang lebih baru bisa tertimpa event perangkat lain saat replay.
    conn.execute(
        "INSERT OR REPLACE INTO sync_meta (key, value) VALUES (?1, '1')",
        params![format!("replay_all:{}", cfg.store_id)],
    )
    .map_err(|e| e.to_string())?;
    // Hapus semua penanda agar event setelah cursor diputar ulang berurutan.
    // Ini mencegah event lama yang gagal menimpa event yang lebih baru.
    conn.execute("DELETE FROM sync_seen", [])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM sync_errors", [])
        .map_err(|e| e.to_string())?;
    if let Some(min) = min {
        conn.execute(
            "INSERT OR REPLACE INTO sync_meta (key, value) VALUES (?1, ?2)",
            params![format!("cursor:{}", cfg.store_id), min],
        )
        .map_err(|e| e.to_string())?;
    } else if failed > 0 {
        // Error lama tanpa server_at: paksa tarik ulang dari awal.
        conn.execute(
            "DELETE FROM sync_meta WHERE key = ?1",
            params![format!("cursor:{}", cfg.store_id)],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn foreign_key_failure_count(conn: &Connection) -> Result<i64, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM sync_errors WHERE message = 'FOREIGN KEY constraint failed'",
        [],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

fn retry_new_foreign_key_failures(
    conn: &Connection,
    cfg: &DatabaseConfig,
    previous_count: i64,
) -> Result<bool, String> {
    if foreign_key_failure_count(conn)? <= previous_count {
        return Ok(false);
    }
    retry_failed_events(conn, cfg)?;
    Ok(true)
}

pub fn reset_remote_state(conn: &Connection, store_id: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM sync_meta WHERE key IN (?1, ?2, ?3, ?4)",
        rusqlite::params![
            format!("snapshot:{store_id}"),
            format!("initial_sync_ok:{store_id}"),
            format!("cursor:{store_id}"),
            format!("replay_all:{store_id}"),
        ],
    )
    .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM sync_meta WHERE key = 'last_server_at'", [])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM sync_seen", [])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM sync_errors", [])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Menyiapkan basis data untuk ikut sinkronisasi.
///
/// Urutannya penting dan hanya diketahui di sini: skema sinkronisasi, trigger
/// outbox dan baseline stok, lalu snapshot awal bila mode online. Sebelumnya
/// urutan ini disalin di dua tempat yang berbeda, sehingga mudah bergeser.
pub fn bootstrap(conn: &mut Connection, cfg: &DatabaseConfig) -> Result<(), String> {
    init_schema(conn).map_err(|e| e.to_string())?;
    prepare(conn, cfg)?;
    // Jika aplikasi berhenti sebelum snapshot pertama selesai, ulangi snapshot
    // sebelum thread sinkronisasi mengirim outbox secara bertahap.
    if cfg.is_online() {
        seed_snapshot(conn, cfg)?;
    }
    Ok(())
}

/// Memasang trigger outbox, menyiapkan ID global per perangkat, dan
/// menghitung baseline stok lama sekali saja.
pub fn prepare(conn: &Connection, cfg: &DatabaseConfig) -> Result<(), String> {
    conn.execute(
        "UPDATE sync_meta SET value = '0' WHERE key = 'applying'",
        [],
    )
    .map_err(|e| e.to_string())?;
    if cfg.is_online() || !cfg.store_id.is_empty() {
        for spec in TABLES {
            install_triggers(conn, spec).map_err(|e| e.to_string())?;
        }
    } else {
        drop_triggers(conn).map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM sync_outbox", [])
            .map_err(|e| e.to_string())?;
    }
    let slot: i64 = cfg.device_code.parse::<i64>().unwrap_or(0) & 0x0fff;
    let base = (slot << 39) | ((hash_device(&cfg.device_id) & 0x7f_ffff_ffff) as i64);
    for table in AUTOINCREMENT_TABLES {
        let current: Option<i64> = conn
            .query_row(
                "SELECT seq FROM sqlite_sequence WHERE name = ?1",
                params![table],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let max_id: i64 = conn
            .query_row(
                &format!("SELECT COALESCE(MAX(id), 0) FROM \"{table}\""),
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let target = base.max(max_id);
        if current.unwrap_or(0) < target {
            if current.is_some() {
                conn.execute(
                    "UPDATE sqlite_sequence SET seq = ?1 WHERE name = ?2",
                    params![target, table],
                )
                .map_err(|e| e.to_string())?;
            } else {
                conn.execute(
                    "INSERT INTO sqlite_sequence (name, seq) VALUES (?1, ?2)",
                    params![table, target],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    let initialized: Option<String> = conn
        .query_row(
            "SELECT value FROM sync_meta WHERE key = 'stock_base_initialized'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if initialized.as_deref() != Some("1") {
        conn.execute(
            "UPDATE sync_meta SET value = '1' WHERE key = 'applying'",
            [],
        )
        .map_err(|e| e.to_string())?;
        let result = stock::derive_bases(conn);
        conn.execute(
            "UPDATE sync_meta SET value = '0' WHERE key = 'applying'",
            [],
        )
        .map_err(|e| e.to_string())?;
        result.map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('stock_base_initialized', '1')",
            [],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn value_from_ref(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(_) => Value::Null,
    }
}

pub fn seed_snapshot(conn: &mut Connection, cfg: &DatabaseConfig) -> Result<(), String> {
    if !cfg.is_online() || cfg.store_id.is_empty() {
        return Ok(());
    }
    let key = format!("snapshot:{}", cfg.store_id);
    let seeded: Option<String> = conn
        .query_row(
            "SELECT value FROM sync_meta WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if seeded.as_deref() == Some("1") {
        return Ok(());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM sync_outbox", [])
        .map_err(|e| e.to_string())?;
    for spec in TABLES {
        let columns = spec
            .columns
            .iter()
            .map(|c| format!("\"{}\"", c))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!("SELECT {columns} FROM \"{}\"", spec.name);
        let mut stmt = tx.prepare(&sql).map_err(|e| e.to_string())?;
        let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
        let mut payloads: Vec<(i64, String)> = Vec::new();
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let mut map = Map::new();
            for (index, column) in spec.columns.iter().enumerate() {
                map.insert(
                    (*column).to_string(),
                    value_from_ref(row.get_ref(index).map_err(|e| e.to_string())?),
                );
            }
            let row_id = map.get("id").and_then(Value::as_i64).unwrap_or(0);
            payloads.push((
                row_id,
                serde_json::to_string(&Value::Object(map)).map_err(|e| e.to_string())?,
            ));
        }
        drop(rows);
        drop(stmt);
        for (row_id, payload) in payloads {
            tx.execute(
                "INSERT INTO sync_outbox (id, entity, row_id, op, payload, created_at)
                 VALUES (lower(hex(randomblob(16))), ?1, ?2, 'upsert', ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                params![spec.name, row_id, payload],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    tx.execute(
        "INSERT OR REPLACE INTO sync_meta (key, value) VALUES (?1, '1')",
        params![key],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Deserialize)]
struct RemoteEvent {
    id: String,
    entity: String,
    op: String,
    payload: Value,
    #[serde(alias = "deviceId")]
    device_id: String,
    #[serde(alias = "serverAt")]
    server_at: String,
}

struct OutboxRow {
    id: String,
    entity: String,
    row_id: i64,
    op: String,
    payload: String,
    created_at: String,
}

fn http_error(resp: reqwest::blocking::Response) -> String {
    let code = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    let short: String = body.chars().take(240).collect();
    if code == 404 {
        "Tabel sinkronisasi belum ada di Supabase. Jalankan file supabase/schema.sql di SQL Editor."
            .into()
    } else if code == 401 || code == 403 {
        format!("Key Supabase ditolak atau RLS menolak akses (HTTP {code}). {short}")
    } else {
        format!("Supabase membalas HTTP {code}. {short}")
    }
}

fn load_outbox(conn: &Connection) -> Result<Vec<OutboxRow>, String> {
    const MAX_BATCH_BYTES: usize = 1_500_000;
    let mut stmt = conn
        .prepare("SELECT id, entity, row_id, op, payload, created_at FROM sync_outbox ORDER BY created_at ASC, rowid ASC LIMIT 100")
        .map_err(|e| e.to_string())?;
    let mapped = stmt
        .query_map([], |r| {
            Ok(OutboxRow {
                id: r.get(0)?,
                entity: r.get(1)?,
                row_id: r.get(2)?,
                op: r.get(3)?,
                payload: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let mut bytes = 0usize;
    for row in mapped {
        let row = row.map_err(|e| e.to_string())?;
        let size = row.payload.len() + 256;
        if !rows.is_empty() && bytes + size > MAX_BATCH_BYTES {
            break;
        }
        bytes += size;
        rows.push(row);
    }
    Ok(rows)
}

fn sheets_error(body: &str, code: u16) -> String {
    let short: String = body.chars().take(240).collect();
    if code == 404 {
        return "URL Apps Script tidak ditemukan. Pakai alamat /exec dari deploy terbaru.".into();
    }
    format!("Google Sheets membalas HTTP {code}. {short}")
}

fn sheets_reply(body: &str) -> Result<Value, String> {
    let reply: Value =
        serde_json::from_str(body).map_err(|e| format!("Balasan Apps Script tidak valid: {e}"))?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(reply)
    } else {
        Err(reply
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Apps Script menolak permintaan.")
            .to_string())
    }
}

/// Spreadsheet dibatasi 50.000 karakter per sel, jadi media tidak ikut
/// dikirim. Gambar tetap ada di perangkat yang membuatnya.
fn without_media(event: &Value) -> Value {
    let mut event = event.clone();
    if let Some(payload) = event.get_mut("payload").and_then(Value::as_object_mut) {
        payload.remove("image");
        payload.remove("avatar");
    }
    event
}

fn send_outbox_firestore(
    cfg: &DatabaseConfig,
    client: &Client,
    rows: &[OutboxRow],
) -> Result<(), String> {
    let base = crate::firebase::documents_base(&cfg.firebase_project);
    let mut events: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "id": row.id,
                "storeId": cfg.store_id,
                "deviceId": cfg.device_id,
                "entity": row.entity,
                "rowId": row.row_id,
                "op": row.op,
                "payload": serde_json::from_str::<Value>(&row.payload).unwrap_or_else(|_| json!({})),
                "createdAt": row.created_at,
            })
        })
        .collect();
    for _ in 0..2 {
        let token = crate::firebase::id_token(
            client,
            &cfg.firebase_api_key,
            &cfg.firebase_email,
            &cfg.firebase_password,
        )?;
        let writes = events
            .iter()
            .map(|event| crate::firebase::event_write(&cfg.firebase_project, &cfg.store_id, event))
            .collect::<Result<Vec<_>, String>>()?;
        let resp = client
            .post(format!("{base}:commit"))
            .bearer_auth(&token)
            .json(&json!({ "writes": writes }))
            .send()
            .map_err(|e| format!("Tidak dapat mengirim data ke Firestore: {e}"))?;
        let code = resp.status().as_u16();
        let body = resp.text().unwrap_or_default();
        if (200..300).contains(&code) {
            return Ok(());
        }
        if crate::firebase::token_rejected(&body, code) {
            crate::firebase::forget_token();
        }
        // Gambar/avatar data URL bisa membengkakkan dokumen. Kirim ulang tanpa
        // media agar data transaksi lain tidak tertahan selamanya.
        if crate::firebase::is_too_large(&body) {
            events = events.iter().map(without_media).collect();
            continue;
        }
        return Err(format!(
            "Saat mengirim event: {}",
            crate::firebase::firestore_error(&body, code)
        ));
    }
    Err("Firestore menolak data karena terlalu besar, bahkan tanpa gambar.".into())
}

/// Event milik perangkat ini ikut dikembalikan, lalu dilewati saat diterapkan
/// dengan cursor tetap maju. Filter `deviceId` di server butuh indeks gabungan,
/// jadi penyaringan dilakukan di sini.
fn fetch_events_firestore(
    cfg: &DatabaseConfig,
    client: &Client,
    cursor: Option<&str>,
) -> Result<Vec<RemoteEvent>, String> {
    let base = crate::firebase::documents_base(&cfg.firebase_project);
    let token = crate::firebase::id_token(
        client,
        &cfg.firebase_api_key,
        &cfg.firebase_email,
        &cfg.firebase_password,
    )?;
    let query = crate::firebase::run_query_body(
        &cfg.firebase_project,
        &cfg.store_id,
        crate::firebase::events_query(None, cursor, 200),
    );
    let resp = client
        .post(format!("{base}:runQuery"))
        .bearer_auth(&token)
        .json(&query)
        .send()
        .map_err(|e| format!("Tidak dapat mengambil data dari Firestore: {e}"))?;
    let code = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if !(200..300).contains(&code) {
        if crate::firebase::token_rejected(&body, code) {
            crate::firebase::forget_token();
        }
        return Err(format!(
            "Saat mengambil event: {}",
            crate::firebase::firestore_error(&body, code)
        ));
    }
    let events = crate::firebase::parse_events(&body)?;
    serde_json::from_value(Value::Array(events))
        .map_err(|e| format!("Daftar event Firestore tidak valid: {e}"))
}

fn send_outbox_sheets(
    cfg: &DatabaseConfig,
    client: &Client,
    rows: &[OutboxRow],
) -> Result<(), String> {
    let events: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "id": row.id,
                "storeId": cfg.store_id,
                "deviceId": cfg.device_id,
                "entity": row.entity,
                "rowId": row.row_id,
                "op": row.op,
                "payload": serde_json::from_str::<Value>(&row.payload).unwrap_or_else(|_| json!({})),
                "createdAt": row.created_at,
            })
        })
        .map(|event| without_media(&event))
        .collect();
    let resp = client
        .post(&cfg.sheets_url)
        .json(&json!({
            "token": cfg.sheets_token,
            "action": "push",
            "storeId": cfg.store_id,
            "events": events,
        }))
        .send()
        .map_err(|e| format!("Tidak dapat mengirim data ke Google Sheets: {e}"))?;
    let code = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if !(200..300).contains(&code) {
        return Err(sheets_error(&body, code));
    }
    sheets_reply(&body)?;
    Ok(())
}

fn fetch_events_sheets(
    cfg: &DatabaseConfig,
    client: &Client,
    cursor: Option<&str>,
    include_own: bool,
) -> Result<Vec<RemoteEvent>, String> {
    let resp = client
        .post(&cfg.sheets_url)
        .json(&json!({
            "token": cfg.sheets_token,
            "action": "pull",
            "storeId": cfg.store_id,
            "deviceId": cfg.device_id,
            "cursor": cursor.unwrap_or_default(),
            "includeOwn": include_own,
            "limit": 200,
        }))
        .send()
        .map_err(|e| format!("Tidak dapat mengambil data dari Google Sheets: {e}"))?;
    let code = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if !(200..300).contains(&code) {
        return Err(sheets_error(&body, code));
    }
    let reply = sheets_reply(&body)?;
    let events = reply.get("events").cloned().unwrap_or_else(|| json!([]));
    serde_json::from_value(events).map_err(|e| format!("Daftar event Apps Script tidak valid: {e}"))
}

fn send_outbox(cfg: &DatabaseConfig, client: &Client, rows: &[OutboxRow]) -> Result<(), String> {
    if rows.is_empty() {
        return Ok(());
    }
    if cfg.is_sheets() {
        return send_outbox_sheets(cfg, client, rows);
    }
    if cfg.is_firestore() {
        return send_outbox_firestore(cfg, client, rows);
    }
    let mut events: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "id": row.id,
                "store_id": cfg.store_id,
                "device_id": cfg.device_id,
                "entity": row.entity,
                "row_id": row.row_id,
                "op": row.op,
                "payload": serde_json::from_str::<Value>(&row.payload).unwrap_or_else(|_| json!({})),
                "created_at": row.created_at,
            })
        })
        .collect();
    let send = |events: &[Value]| -> Result<reqwest::blocking::Response, String> {
        let request = crate::database::with_key_headers(
            client
                .post(format!("{}/rest/v1/rizkimotor_events", cfg.supabase_url))
                .query(&[("on_conflict", "id")])
                .header("x-store-id", &cfg.store_id)
                .header("Prefer", "resolution=ignore-duplicates,return=minimal"),
            &cfg.supabase_key,
        );
        request
            .json(events)
            .send()
            .map_err(|e| format!("Tidak dapat mengirim data: {e}"))
    };
    let mut resp = send(&events)?;
    // Gambar/avatar data URL bisa membengkakkan body. Kirim ulang tanpa media
    // agar data transaksi lain tidak tertahan selamanya.
    if resp.status().as_u16() == 413 {
        for event in &mut events {
            if let Some(payload) = event.get_mut("payload").and_then(Value::as_object_mut) {
                payload.remove("image");
                payload.remove("avatar");
            }
        }
        resp = send(&events)?;
    }
    if !resp.status().is_success() {
        return Err(http_error(resp));
    }
    Ok(())
}

fn delete_outbox(conn: &Connection, rows: &[OutboxRow]) -> Result<(), String> {
    if rows.is_empty() {
        return Ok(());
    }
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    let placeholders = std::iter::repeat_n("?", ids.len())
        .collect::<Vec<_>>()
        .join(",");
    conn.execute(
        &format!("DELETE FROM sync_outbox WHERE id IN ({placeholders})"),
        params_from_iter(ids),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn load_cursor(conn: &Connection, cfg: &DatabaseConfig) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT value FROM sync_meta WHERE key = ?1",
        params![format!("cursor:{}", cfg.store_id)],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn cursor_parts(cursor: &str) -> (&str, Option<&str>) {
    match cursor.split_once('|') {
        Some((server_at, id)) => (server_at, Some(id)),
        None => (cursor, None),
    }
}

fn fetch_events(
    cfg: &DatabaseConfig,
    client: &Client,
    cursor: Option<&str>,
    include_own: bool,
) -> Result<Vec<RemoteEvent>, String> {
    if cfg.is_sheets() {
        return fetch_events_sheets(cfg, client, cursor, include_own);
    }
    if cfg.is_firestore() {
        return fetch_events_firestore(cfg, client, cursor);
    }
    let mut request = crate::database::with_key_headers(
        client
            .get(format!("{}/rest/v1/rizkimotor_events", cfg.supabase_url))
            .query(&[
                (
                    "select",
                    "id,entity,row_id,op,payload,device_id,server_at".to_string(),
                ),
                ("store_id", format!("eq.{}", cfg.store_id)),
                ("order", "server_at.asc,id.asc".to_string()),
                ("limit", "200".to_string()),
            ])
            .header("x-store-id", &cfg.store_id),
        &cfg.supabase_key,
    );
    if !include_own {
        request = request.query(&[("device_id", format!("neq.{}", cfg.device_id))]);
    }
    if let Some(cursor) = cursor.filter(|c| !c.is_empty()) {
        let (server_at, id) = cursor_parts(cursor);
        if let Some(id) = id {
            // Composite cursor: jangan lewatkan event dengan server_at sama.
            request = request.query(&[(
                "or".to_string(),
                format!("(server_at.gt.{server_at},and(server_at.eq.{server_at},id.gt.{id}))"),
            )]);
        } else {
            request = request.query(&[("server_at".to_string(), format!("gte.{server_at}"))]);
        }
    }
    let resp = request
        .send()
        .map_err(|e| format!("Tidak dapat mengambil data: {e}"))?;
    if !resp.status().is_success() {
        return Err(http_error(resp));
    }
    resp.json()
        .map_err(|e| format!("Balasan Supabase tidak valid: {e}"))
}

// Event milik perangkat ini dilewati. Saat pengulangan event gagal,
// include_own dipakai agar urutan event remote tetap utuh.
fn apply_events_with_mode(
    conn: &Connection,
    cfg: &DatabaseConfig,
    events: &[RemoteEvent],
    cursor: Option<String>,
    include_own: bool,
) -> Result<usize, String> {
    let mut applied = 0;
    let mut last_event: Option<(String, String)> = None;
    let mut stock_products = std::collections::HashSet::new();
    for event in events {
        if event.device_id == cfg.device_id && !include_own {
            // Firestore juga mengembalikan event perangkat ini, jadi cursor tetap
            // harus maju agar halaman yang sama tidak diambil berulang kali.
            last_event = Some((event.server_at.clone(), event.id.clone()));
            continue;
        }
        let stock_product = if event.entity == "stock_movements" {
            event.payload.get("product_id").and_then(Value::as_i64)
        } else if event.entity == "products" && event.op == "upsert" {
            event.payload.get("id").and_then(Value::as_i64)
        } else {
            None
        };
        let stock_is_movement = event.entity == "stock_movements";
        let seen: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sync_seen WHERE id = ?1)",
                params![event.id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let mut stock_applied = false;
        if !seen {
            conn.execute(
                "UPDATE sync_meta SET value = '1' WHERE key = 'applying'",
                [],
            )
            .map_err(|e| e.to_string())?;
            if let Err(error) = conn.execute("SAVEPOINT sync_event", []) {
                let _ = conn.execute(
                    "UPDATE sync_meta SET value = '0' WHERE key = 'applying'",
                    [],
                );
                return Err(error.to_string());
            }
            let result = apply_event(conn, &event.entity, &event.op, &event.payload);
            match &result {
                Ok(()) => {
                    let _ = conn.execute("RELEASE sync_event", []);
                }
                Err(_) => {
                    let _ = conn.execute("ROLLBACK TO sync_event", []);
                    let _ = conn.execute("RELEASE sync_event", []);
                }
            }
            // Reset flag sebelum mencatat error, agar kegagalan menulis log
            // tidak membuat trigger lokal berhenti mencatat perubahan.
            conn.execute(
                "UPDATE sync_meta SET value = '0' WHERE key = 'applying'",
                [],
            )
            .map_err(|e| e.to_string())?;
            match result {
                Ok(()) => {
                    stock_applied = true;
                    applied += 1;
                }
                Err(error) => {
                    conn.execute(
                        "INSERT INTO sync_errors (event_id, server_at, message) VALUES (?1, ?2, ?3)",
                        params![event.id, event.server_at, error],
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            conn.execute(
                "INSERT OR IGNORE INTO sync_seen (id) VALUES (?1)",
                params![event.id],
            )
            .map_err(|e| e.to_string())?;
        } else {
            let failed: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sync_errors WHERE event_id = ?1)",
                    params![event.id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            stock_applied = !failed;
        }
        if stock_applied && let Some(product_id) = stock_product {
            let has_movements: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM stock_movements WHERE product_id = ?1)",
                    params![product_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if stock_is_movement || has_movements {
                stock_products.insert(product_id);
            }
        }
        last_event = Some((event.server_at.clone(), event.id.clone()));
    }
    if !stock_products.is_empty() {
        // Hitung ulang stok juga tidak boleh memicu outbox, agar perangkat
        // tidak saling mengirim event stok yang sama tanpa henti.
        conn.execute(
            "UPDATE sync_meta SET value = '1' WHERE key = 'applying'",
            [],
        )
        .map_err(|e| e.to_string())?;
        let result = (|| {
            for product_id in stock_products {
                stock::recompute(conn, product_id).map_err(|e| e.to_string())?;
            }
            Ok::<(), String>(())
        })();
        conn.execute(
            "UPDATE sync_meta SET value = '0' WHERE key = 'applying'",
            [],
        )
        .map_err(|e| e.to_string())?;
        result?;
    }
    if let Some((server_at, event_id)) = last_event {
        let should_store = match cursor.as_deref() {
            Some(current) => {
                let (current_at, current_id) = cursor_parts(current);
                server_at.as_str() > current_at
                    || (server_at.as_str() == current_at
                        && current_id.is_none_or(|id| event_id.as_str() > id))
            }
            None => true,
        };
        if should_store {
            conn.execute(
                "INSERT OR REPLACE INTO sync_meta (key, value) VALUES (?1, ?2)",
                params![
                    format!("cursor:{}", cfg.store_id),
                    format!("{server_at}|{event_id}")
                ],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(applied)
}

fn value_to_sql(value: &Value) -> rusqlite::types::Value {
    match value {
        Value::Null => rusqlite::types::Value::Null,
        Value::Bool(b) => rusqlite::types::Value::Integer(if *b { 1 } else { 0 }),
        Value::Number(n) => n
            .as_i64()
            .map(rusqlite::types::Value::Integer)
            .unwrap_or_else(|| rusqlite::types::Value::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => rusqlite::types::Value::Text(s.clone()),
        other => rusqlite::types::Value::Text(other.to_string()),
    }
}

fn apply_event(conn: &Connection, entity: &str, op: &str, payload: &Value) -> Result<(), String> {
    let spec = TABLES
        .iter()
        .find(|t| t.name == entity)
        .ok_or_else(|| format!("Entitas tidak dikenal: {entity}"))?;
    let map = payload
        .as_object()
        .ok_or_else(|| "Payload bukan objek.".to_string())?;
    let id = map
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| "Payload tanpa id.".to_string())?;
    if op == "delete" {
        conn.execute(
            &format!("DELETE FROM \"{}\" WHERE id = ?1", spec.name),
            params![id],
        )
        .map_err(|e| e.to_string())?;
        return Ok(());
    }
    if op != "upsert" {
        return Err(format!("Operasi tidak dikenal: {op}"));
    }
    let columns: Vec<&str> = spec
        .columns
        .iter()
        .copied()
        .filter(|c| map.contains_key(*c))
        .collect();
    if !columns.contains(&"id") {
        return Err("Payload tanpa id.".into());
    }
    let values: Vec<rusqlite::types::Value> = columns
        .iter()
        .map(|column| value_to_sql(map.get(*column).unwrap_or(&Value::Null)))
        .collect();
    let placeholders = std::iter::repeat_n("?", columns.len())
        .collect::<Vec<_>>()
        .join(",");
    let quoted = columns
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(",");
    let updates = columns
        .iter()
        .filter(|c| **c != "id")
        .map(|c| format!("\"{c}\" = excluded.\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let conflict = if updates.is_empty() {
        "DO NOTHING".to_string()
    } else {
        format!("DO UPDATE SET {updates}")
    };
    let sql = format!(
        "INSERT INTO \"{}\" ({quoted}) VALUES ({placeholders}) ON CONFLICT(id) {conflict}",
        spec.name
    );
    conn.execute(&sql, params_from_iter(values.iter()))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn sync_once(state: &AppState, cfg: &DatabaseConfig) -> Result<(), String> {
    if !cfg.is_online() {
        return Ok(());
    }
    if !cfg.is_sheets() && crate::database::looks_like_service_role(&cfg.supabase_key) {
        return Err(
            "Kunci database tidak valid. Gunakan publishable/anon key, bukan service_role.".into(),
        );
    }
    let _guard = match state.sync_lock.try_lock() {
        Ok(guard) => guard,
        Err(_) => return Ok(()),
    };
    {
        let mut status = state
            .sync
            .lock()
            .map_err(|_| "Status sinkronisasi tidak tersedia.")?;
        status.state = "syncing".into();
        status.last_error = None;
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let result = (|| {
        // Kirim beberapa batch per putaran agar snapshot awal tidak tertahan
        // satu batch per 4 detik. Batas mencegah satu putaran terlalu lama.
        for _ in 0..50 {
            let rows = {
                let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                load_outbox(&conn)?
            };
            if rows.is_empty() {
                break;
            }
            send_outbox(cfg, &client, &rows)?;
            let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
            delete_outbox(&conn, &rows)?;
        }
        // Jangan menarik event remote saat masih ada perubahan lokal yang belum
        // terkirim; event lama bisa menimpa perubahan yang lebih baru.
        let pending: i64 = {
            let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
            conn.query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
                .map_err(|e| e.to_string())?
        };
        if pending > 0 {
            return Ok(());
        }
        let mut replayed_foreign_keys = false;
        'pull: loop {
            let mut cursor = {
                let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                load_cursor(&conn, cfg)?
            };
            let replay_all: bool = {
                let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sync_meta WHERE key = ?1 AND value = '1')",
                    params![format!("replay_all:{}", cfg.store_id)],
                    |r| r.get(0),
                )
                .unwrap_or(false)
            };
            let fk_failures_before = {
                let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                foreign_key_failure_count(&conn)?
            };
            // Tarik beberapa halaman sekaligus saat perangkat baru bergabung.
            let mut drained = false;
            for _ in 0..50 {
                let events = fetch_events(cfg, &client, cursor.as_deref(), replay_all)?;
                if events.is_empty() {
                    drained = true;
                    break;
                }
                let count = events.len();
                let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                // Perubahan lokal bisa masuk setelah pengecekan di atas. Periksa lagi
                // di bawah lock yang sama dengan penerapan event agar event remote
                // lama tidak menimpa perubahan yang lebih baru.
                let pending_now: i64 = conn
                    .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
                    .map_err(|e| e.to_string())?;
                if pending_now > 0 {
                    break;
                }
                apply_events_with_mode(&conn, cfg, &events, cursor.clone(), replay_all)?;
                if count < 200 {
                    drained = true;
                    break;
                }
                cursor = {
                    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                    load_cursor(&conn, cfg)?
                };
            }
            if drained && !replayed_foreign_keys {
                let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                if retry_new_foreign_key_failures(&conn, cfg, fk_failures_before)? {
                    replayed_foreign_keys = true;
                    continue 'pull;
                }
            }
            if drained && replay_all {
                let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
                conn.execute(
                    "DELETE FROM sync_meta WHERE key = ?1",
                    params![format!("replay_all:{}", cfg.store_id)],
                )
                .map_err(|e| e.to_string())?;
            }
            break;
        }
        Ok::<(), String>(())
    })();
    let mut status = state
        .sync
        .lock()
        .map_err(|_| "Status sinkronisasi tidak tersedia.")?;
    match &result {
        Ok(()) => {
            status.state = "idle".into();
            status.last_sync = Some(now_stamp());
            status.last_error = None;
            status.schema_ready = true;
        }
        Err(error) => {
            status.state = if error.contains("Tidak dapat") {
                "offline".into()
            } else {
                "error".into()
            };
            status.last_error = Some(error.clone());
            if error.contains("Tabel sinkronisasi") {
                status.schema_ready = false;
            }
        }
    }
    status.pending = state
        .db
        .lock()
        .ok()
        .and_then(|conn| {
            conn.query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| {
                r.get::<_, i64>(0)
            })
            .ok()
        })
        .unwrap_or(0);
    status.failed = state
        .db
        .lock()
        .ok()
        .and_then(|conn| {
            conn.query_row("SELECT COUNT(*) FROM sync_errors", [], |r| {
                r.get::<_, i64>(0)
            })
            .ok()
        })
        .unwrap_or(0);
    // Tandai sinkronisasi awal hanya setelah seluruh outbox lokal terkirim;
    // jangan biarkan Owner dibuat di atas snapshot yang belum lengkap.
    if result.is_ok()
        && status.pending == 0
        && status.failed == 0
        && let Ok(conn) = state.db.lock()
    {
        let _ = conn.execute(
            "INSERT OR REPLACE INTO sync_meta (key, value) VALUES (?1, '1')",
            params![format!("initial_sync_ok:{}", cfg.store_id)],
        );
    }
    result
}

fn now_stamp() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apply_events(
        conn: &Connection,
        cfg: &DatabaseConfig,
        events: &[RemoteEvent],
        cursor: Option<String>,
    ) -> Result<usize, String> {
        apply_events_with_mode(conn, cfg, events, cursor, false)
    }

    fn connection() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::auth::init_schema(&conn).unwrap();
        crate::products::init_schema(&conn).unwrap();
        crate::settings::init_schema(&conn).unwrap();
        crate::customers::init_schema(&conn).unwrap();
        crate::sales::init_schema(&conn).unwrap();
        crate::debts::init_schema(&conn).unwrap();
        crate::purchases::init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    fn config() -> DatabaseConfig {
        DatabaseConfig {
            mode: "supabase".into(),
            supabase_url: "https://example.supabase.co".into(),
            supabase_key: "test".into(),
            sheets_url: String::new(),
            sheets_token: String::new(),
            firebase_project: String::new(),
            firebase_api_key: String::new(),
            firebase_email: String::new(),
            firebase_password: String::new(),
            store_id: "11111111-1111-4111-8111-111111111111".into(),
            store_name: "Test".into(),
            device_id: "22222222-2222-4222-8222-222222222222".into(),
            device_name: "Test Device".into(),
            device_code: "001".into(),
            configured: true,
            joined: false,
        }
    }

    fn bare_connection() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::auth::init_schema(&conn).unwrap();
        crate::products::init_schema(&conn).unwrap();
        crate::settings::init_schema(&conn).unwrap();
        crate::customers::init_schema(&conn).unwrap();
        crate::sales::init_schema(&conn).unwrap();
        crate::debts::init_schema(&conn).unwrap();
        crate::purchases::init_schema(&conn).unwrap();
        conn
    }

    #[test]
    fn bootstrap_creates_schema_and_seeds_once() {
        // Skema sinkronisasi belum ada: bootstrap harus membuatnya sendiri.
        let mut conn = bare_connection();
        let cfg = config();
        conn.execute(
            "INSERT INTO products (code, name) VALUES ('P-1', 'Oli')",
            [],
        )
        .unwrap();

        bootstrap(&mut conn, &cfg).unwrap();
        let after_first: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(after_first, 1);

        bootstrap(&mut conn, &cfg).unwrap();
        let after_second: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(after_second, 1, "snapshot tidak boleh terkirim dua kali");

        let initialized: String = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = 'stock_base_initialized'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(initialized, "1");
    }

    #[test]
    fn local_bootstrap_leaves_no_snapshot() {
        let mut conn = bare_connection();
        let mut cfg = config();
        cfg.mode = "local".into();
        cfg.store_id = String::new();

        bootstrap(&mut conn, &cfg).unwrap();

        let outbox: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(outbox, 0);
        let snapshots: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_meta WHERE key LIKE 'snapshot:%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(snapshots, 0);
    }

    #[test]
    fn insert_product_is_captured() {
        let conn = connection();
        prepare(&conn, &config()).unwrap();
        conn.execute(
            "INSERT INTO products (code, name) VALUES ('P-1', 'Oli')",
            [],
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let payload: String = conn
            .query_row("SELECT payload FROM sync_outbox LIMIT 1", [], |r| r.get(0))
            .unwrap();
        assert!(payload.contains("\"code\":\"P-1\""));
        assert!(payload.contains("\"stock_base\":0"));
    }

    #[test]
    fn pending_outbox_keeps_latest_row_state() {
        let conn = connection();
        prepare(&conn, &config()).unwrap();
        conn.execute(
            "INSERT INTO products (code, name) VALUES ('P-1', 'Oli')",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE products SET name = 'Oli Baru' WHERE code = 'P-1'",
            [],
        )
        .unwrap();
        let (count, payload): (i64, String) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(MAX(payload), '') FROM sync_outbox",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(count, 1);
        assert!(payload.contains("Oli Baru"), "payload: {payload}");
        conn.execute("DELETE FROM products WHERE code = 'P-1'", [])
            .unwrap();
        let (count, op): (i64, String) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(MAX(op), '') FROM sync_outbox",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(op, "delete");
    }

    #[test]
    fn applying_remote_event_does_not_emit_outbox() {
        let conn = connection();
        prepare(&conn, &config()).unwrap();
        conn.execute(
            "UPDATE sync_meta SET value = '1' WHERE key = 'applying'",
            [],
        )
        .unwrap();
        apply_event(
            &conn,
            "products",
            "upsert",
            &json!({"id": 99, "code": "P-9", "name": "Ban", "stock": 0, "stock_base": 0}),
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
        let name: String = conn
            .query_row("SELECT name FROM products WHERE id = 99", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Ban");
    }

    #[test]
    fn remote_store_profile_event_updates_settings() {
        let conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        let local_settings = crate::settings::Settings {
            printer_mode: "network".into(),
            printer_ip: "10.0.0.9".into(),
            ..Default::default()
        };
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app', ?1)",
            params![serde_json::to_string(&local_settings).unwrap()],
        )
        .unwrap();
        let event = RemoteEvent {
            id: "evt-store-profile".into(),
            entity: "store_profile".into(),
            op: "upsert".into(),
            payload: json!({
                "id": 1,
                "store_name": "Toko Uji",
                "store_address": "Jl. Contoh 1",
                "store_phone": "0800000000",
                "receipt_footer": "Terima kasih"
            }),
            device_id: "other-device".into(),
            server_at: "2026-12-08T10:00:00Z".into(),
        };

        assert_eq!(apply_events(&conn, &cfg, &[event], None).unwrap(), 1);
        let settings = crate::settings::load(&conn);
        assert_eq!(settings.store_name, "Toko Uji");
        assert_eq!(settings.store_address, "Jl. Contoh 1");
        assert_eq!(settings.store_phone, "0800000000");
        assert_eq!(settings.receipt_footer, "Terima kasih");
        assert_eq!(settings.printer_ip, "10.0.0.9");
        let outbox: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |row| row.get(0))
            .unwrap();
        assert_eq!(outbox, 0);
    }

    #[test]
    fn stock_recompute_does_not_emit_outbox() {
        let conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        let events = vec![
            RemoteEvent {
                id: "evt-product-stock".into(),
                entity: "products".into(),
                op: "upsert".into(),
                payload: json!({"id": 8, "code": "P-8", "name": "Ban", "stock": 15, "stock_base": 0}),
                device_id: "other-device".into(),
                server_at: "2026-01-01T00:00:00+00:00".into(),
            },
            RemoteEvent {
                id: "evt-movement-stock".into(),
                entity: "stock_movements".into(),
                op: "upsert".into(),
                payload: json!({
                    "id": 800,
                    "product_id": 8,
                    "change": 15,
                    "stock_after": 15,
                    "note": "Stok awal",
                    "user_name": "Tester"
                }),
                device_id: "other-device".into(),
                server_at: "2026-01-01T00:00:01+00:00".into(),
            },
        ];
        apply_events(&conn, &cfg, &events, None).unwrap();
        let stock: i64 = conn
            .query_row("SELECT stock FROM products WHERE id = 8", [], |r| r.get(0))
            .unwrap();
        let outbox: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stock, 15);
        assert_eq!(outbox, 0);
    }

    #[test]
    fn snapshot_is_only_seeded_once() {
        let mut conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        conn.execute(
            "INSERT INTO products (code, name, stock) VALUES ('P-1', 'Oli', 5)",
            [],
        )
        .unwrap();
        seed_snapshot(&mut conn, &cfg).unwrap();
        let first: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert!(first >= 1);
        seed_snapshot(&mut conn, &cfg).unwrap();
        let second: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn delete_event_removes_row() {
        let conn = connection();
        conn.execute(
            "INSERT INTO products (code, name) VALUES ('P-1', 'Oli')",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE sync_meta SET value = '1' WHERE key = 'applying'",
            [],
        )
        .unwrap();
        apply_event(&conn, "products", "delete", &json!({"id": 1})).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM products WHERE id = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn out_of_order_parent_event_does_not_leave_foreign_key_failure() {
        let conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        let timestamp = "2026-01-01T00:00:00+00:00";
        let events = [
            RemoteEvent {
                id: "evt-a-product".into(),
                entity: "products".into(),
                op: "upsert".into(),
                payload: json!({"id": 20, "code": "P-20", "name": "Ban", "category_id": 10}),
                device_id: "other-device".into(),
                server_at: timestamp.into(),
            },
            RemoteEvent {
                id: "evt-z-category".into(),
                entity: "categories".into(),
                op: "upsert".into(),
                payload: json!({"id": 10, "name": "Oli"}),
                device_id: "other-device".into(),
                server_at: timestamp.into(),
            },
        ];
        let fk_failures_before = foreign_key_failure_count(&conn).unwrap();

        apply_events(&conn, &cfg, &events[..1], None).unwrap();
        apply_events(
            &conn,
            &cfg,
            &events[1..],
            Some(format!("{timestamp}|{}", events[0].id)),
        )
        .unwrap();

        assert!(retry_new_foreign_key_failures(&conn, &cfg, fk_failures_before).unwrap());
        apply_events_with_mode(&conn, &cfg, &events, Some(timestamp.into()), true).unwrap();

        let failures: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_errors", [], |row| row.get(0))
            .unwrap();
        assert_eq!(failures, 0);
        let category_id: i64 = conn
            .query_row(
                "SELECT category_id FROM products WHERE id = 20",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(category_id, 10);
    }

    #[test]
    fn replay_applies_own_events() {
        let conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        let event = RemoteEvent {
            id: "evt-own".into(),
            entity: "categories".into(),
            op: "upsert".into(),
            payload: json!({ "id": 7, "name": "Oli", "parent_id": null }),
            device_id: cfg.device_id.clone(),
            server_at: "2026-01-01T00:00:00+00:00".into(),
        };
        apply_events(&conn, &cfg, std::slice::from_ref(&event), None).unwrap();
        let before: i64 = conn
            .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, 0);
        apply_events_with_mode(&conn, &cfg, &[event], None, true).unwrap();
        let after: i64 = conn
            .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
            .unwrap();
        assert_eq!(after, 1);
    }

    #[test]
    fn local_only_config_does_not_queue_changes() {
        let conn = connection();
        let mut cfg = config();
        cfg.mode = "local".into();
        cfg.store_id.clear();
        prepare(&conn, &cfg).unwrap();
        conn.execute(
            "INSERT INTO products (code, name) VALUES ('P-1', 'Oli')",
            [],
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn switching_project_clears_cursor_and_snapshot() {
        let mut conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        conn.execute(
            "INSERT INTO products (code, name) VALUES ('P-1', 'Oli')",
            [],
        )
        .unwrap();
        seed_snapshot(&mut conn, &cfg).unwrap();
        let first: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert!(first >= 1);
        conn.execute(
            "INSERT INTO sync_meta (key, value) VALUES (?1, '1'), (?2, '2026-01-01')",
            params![
                format!("initial_sync_ok:{}", cfg.store_id),
                format!("cursor:{}", cfg.store_id),
            ],
        )
        .unwrap();
        reset_remote_state(&conn, &cfg.store_id).unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_meta WHERE key LIKE '%:' || ?1",
                [&cfg.store_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        seed_snapshot(&mut conn, &cfg).unwrap();
        let second: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn movement_delete_payload_carries_product_id() {
        let conn = connection();
        prepare(&conn, &config()).unwrap();
        conn.execute(
            "INSERT INTO products (id, code, name) VALUES (5, 'P-5', 'Oli')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO stock_movements (id, product_id, change, stock_after, note, user_name) VALUES (9, 5, 3, 3, 'Awal', 'Tester')",
            [],
        )
        .unwrap();
        conn.execute("DELETE FROM stock_movements WHERE id = 9", [])
            .unwrap();
        let payload: String = conn
            .query_row(
                "SELECT payload FROM sync_outbox WHERE entity = 'stock_movements' AND op = 'delete' ORDER BY created_at DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(payload.contains("\"product_id\":5"));
    }

    #[test]
    fn stale_product_event_does_not_overwrite_stock() {
        let conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        let product = |id: &str, stock: i64| RemoteEvent {
            id: id.into(),
            entity: "products".into(),
            op: "upsert".into(),
            payload: json!({"id": 7, "code": "P-7", "name": "Ban", "stock": stock, "stock_base": 0}),
            device_id: "other-device".into(),
            server_at: "2026-01-01T00:00:00+00:00".into(),
        };
        let movement = |id: &str, change: i64, stock_after: i64| RemoteEvent {
            id: id.into(),
            entity: "stock_movements".into(),
            op: "upsert".into(),
            payload: json!({
                "id": change + 100,
                "product_id": 7,
                "change": change,
                "stock_after": stock_after,
                "note": "Uji",
                "user_name": "Tester"
            }),
            device_id: "other-device".into(),
            server_at: "2026-01-01T00:00:01+00:00".into(),
        };
        apply_events(&conn, &cfg, &[product("evt-product", 15)], None).unwrap();
        apply_events(&conn, &cfg, &[movement("evt-in", 15, 15)], None).unwrap();
        apply_events(&conn, &cfg, &[movement("evt-out", -5, 10)], None).unwrap();
        apply_events(&conn, &cfg, &[product("evt-stale", 12)], None).unwrap();
        let stock: i64 = conn
            .query_row("SELECT stock FROM products WHERE id = 7", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stock, 10);
    }

    #[test]
    fn product_event_keeps_stock_until_movement_arrives() {
        let conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        let product = RemoteEvent {
            id: "evt-product".into(),
            entity: "products".into(),
            op: "upsert".into(),
            payload: json!({"id": 7, "code": "P-7", "name": "Ban", "stock": 10, "stock_base": 0}),
            device_id: "other-device".into(),
            server_at: "2026-01-01T00:00:00+00:00".into(),
        };
        apply_events(&conn, &cfg, &[product], None).unwrap();
        let stock: i64 = conn
            .query_row("SELECT stock FROM products WHERE id = 7", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stock, 10);

        let movement = RemoteEvent {
            id: "evt-movement".into(),
            entity: "stock_movements".into(),
            op: "upsert".into(),
            payload: json!({"id": 8, "product_id": 7, "change": 10, "stock_after": 10}),
            device_id: "other-device".into(),
            server_at: "2026-01-01T00:00:01+00:00".into(),
        };
        apply_events(&conn, &cfg, &[movement], None).unwrap();
        let stock: i64 = conn
            .query_row("SELECT stock FROM products WHERE id = 7", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stock, 10);
    }

    #[test]
    fn failed_movement_does_not_reset_stock() {
        let conn = connection();
        let cfg = config();
        prepare(&conn, &cfg).unwrap();
        let product = RemoteEvent {
            id: "evt-product".into(),
            entity: "products".into(),
            op: "upsert".into(),
            payload: json!({"id": 7, "code": "P-7", "name": "Ban", "stock": 10, "stock_base": 0}),
            device_id: "other-device".into(),
            server_at: "2026-01-01T00:00:00+00:00".into(),
        };
        apply_events(&conn, &cfg, &[product], None).unwrap();
        let movement = RemoteEvent {
            id: "evt-movement".into(),
            entity: "stock_movements".into(),
            op: "upsert".into(),
            payload: json!({"id": 8, "product_id": 7, "change": 10, "stock_after": 10}),
            device_id: "other-device".into(),
            server_at: "2026-01-01T00:00:01+00:00".into(),
        };
        apply_events(&conn, &cfg, &[movement], None).unwrap();
        let stock: i64 = conn
            .query_row("SELECT stock FROM products WHERE id = 7", [], |r| r.get(0))
            .unwrap();
        let errors: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_errors", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stock, 10);
        assert_eq!(errors, 1);
    }

    #[test]
    fn retry_failed_rewinds_cursor_and_seen() {
        let conn = connection();
        let cfg = config();
        conn.execute("INSERT INTO sync_seen (id) VALUES ('evt-1')", [])
            .unwrap();
        conn.execute(
            "INSERT INTO sync_errors (event_id, server_at, message) VALUES ('evt-1', '2026-01-01T00:00:00+00:00', 'bentrok')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sync_meta (key, value) VALUES (?1, '2026-01-02T00:00:00+00:00')",
            params![format!("cursor:{}", cfg.store_id)],
        )
        .unwrap();
        retry_failed_events(&conn, &cfg).unwrap();
        let seen: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_seen", [], |r| r.get(0))
            .unwrap();
        let failed: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_errors", [], |r| r.get(0))
            .unwrap();
        let cursor: String = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = ?1",
                params![format!("cursor:{}", cfg.store_id)],
                |r| r.get(0),
            )
            .unwrap();
        let replay: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_meta WHERE key = ?1 AND value = '1'",
                params![format!("replay_all:{}", cfg.store_id)],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(seen, 0);
        assert_eq!(failed, 0);
        assert_eq!(cursor, "2026-01-01T00:00:00+00:00");
        assert_eq!(replay, 1);
    }

    #[test]
    fn retry_without_server_at_forces_full_pull() {
        let conn = connection();
        let cfg = config();
        conn.execute(
            "INSERT INTO sync_errors (event_id, server_at, message) VALUES ('evt-old', '', 'bentrok')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sync_meta (key, value) VALUES (?1, '2026-01-02T00:00:00+00:00')",
            params![format!("cursor:{}", cfg.store_id)],
        )
        .unwrap();
        retry_failed_events(&conn, &cfg).unwrap();
        let cursor: Option<String> = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = ?1",
                params![format!("cursor:{}", cfg.store_id)],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        assert_eq!(cursor, None);
    }

    #[test]
    fn cursor_keeps_event_id_for_equal_timestamps() {
        let conn = connection();
        let cfg = config();
        let event = |id: &str, name: &str| RemoteEvent {
            id: id.into(),
            entity: "categories".into(),
            op: "upsert".into(),
            payload: json!({ "id": 7, "name": name, "parent_id": null }),
            device_id: "other-device".into(),
            server_at: "2026-01-01T00:00:00+00:00".into(),
        };
        apply_events(&conn, &cfg, &[event("evt-a", "Kategori A")], None).unwrap();
        let cursor: String = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = ?1",
                params![format!("cursor:{}", cfg.store_id)],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cursor, "2026-01-01T00:00:00+00:00|evt-a");

        apply_events(
            &conn,
            &cfg,
            &[event("evt-b", "Kategori B")],
            Some(cursor.clone()),
        )
        .unwrap();
        let cursor: String = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = ?1",
                params![format!("cursor:{}", cfg.store_id)],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cursor, "2026-01-01T00:00:00+00:00|evt-b");
    }
}
