use crate::auth::{AppState, Role};
use crate::sync;
use base64::Engine;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DatabaseConfig {
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default)]
    pub supabase_url: String,
    #[serde(default)]
    pub supabase_key: String,
    /// URL Web App Apps Script (`.../exec`).
    #[serde(default)]
    pub sheets_url: String,
    /// Token rahasia yang sama dengan Script Property `TOKEN`.
    #[serde(default)]
    pub sheets_token: String,
    /// Project ID Firebase untuk mode `firestore`.
    #[serde(default)]
    pub firebase_project: String,
    /// Web API key Firebase, dipakai untuk login email/password.
    #[serde(default)]
    pub firebase_api_key: String,
    /// Email akun Firebase yang dipakai semua perangkat toko ini.
    #[serde(default)]
    pub firebase_email: String,
    /// Password akun Firebase. Tidak pernah ditampilkan di status.
    #[serde(default)]
    pub firebase_password: String,
    #[serde(default)]
    pub store_id: String,
    #[serde(default)]
    pub store_name: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub device_code: String,
    #[serde(default)]
    pub configured: bool,
    /// Perangkat ini bergabung ke toko yang sudah ada, bukan membuat toko baru.
    #[serde(default)]
    pub joined: bool,
}

fn default_mode() -> String {
    "local".into()
}

impl DatabaseConfig {
    pub fn is_online(&self) -> bool {
        matches!(self.mode.as_str(), "supabase" | "sheets" | "firestore")
    }

    pub fn is_sheets(&self) -> bool {
        self.mode == "sheets"
    }

    /// Firestore lewat REST tidak punya websocket, jadi realtime selalu mati.
    pub fn is_firestore(&self) -> bool {
        self.mode == "firestore"
    }

    /// Akhiran kode perangkat untuk nomor dokumen otomatis (invoice, kode
    /// produk, nomor pesanan). Kosong bila toko belum tersambung, sehingga
    /// mode lokal tetap memakai nomor tanpa kode perangkat.
    pub fn document_suffix(&self) -> &str {
        if self.store_id.is_empty() {
            ""
        } else {
            &self.device_code
        }
    }

    pub fn blank() -> Self {
        Self {
            mode: default_mode(),
            supabase_url: String::new(),
            supabase_key: String::new(),
            sheets_url: String::new(),
            sheets_token: String::new(),
            firebase_project: String::new(),
            firebase_api_key: String::new(),
            firebase_email: String::new(),
            firebase_password: String::new(),
            store_id: String::new(),
            store_name: String::new(),
            device_id: uuid::Uuid::new_v4().to_string(),
            device_name: detected_device_name().unwrap_or_else(|| "Perangkat ini".into()),
            device_code: format!("{:03}", random_slot()),
            configured: false,
            joined: false,
        }
    }

    pub fn normalize(&mut self) {
        self.normalize_with_device_name(detected_device_name());
    }

    fn normalize_with_device_name(&mut self, detected_name: Option<String>) {
        self.mode = match self.mode.as_str() {
            "supabase" => "supabase".into(),
            "sheets" => "sheets".into(),
            "firestore" => "firestore".into(),
            _ => "local".into(),
        };
        self.supabase_url = self.supabase_url.trim().trim_end_matches('/').to_string();
        self.supabase_key = self.supabase_key.trim().to_string();
        self.sheets_url = self.sheets_url.trim().trim_end_matches('/').to_string();
        self.sheets_token = self.sheets_token.trim().to_string();
        self.firebase_project = self.firebase_project.trim().to_lowercase();
        self.firebase_api_key = self.firebase_api_key.trim().to_string();
        self.firebase_email = self.firebase_email.trim().to_string();
        self.firebase_password = self.firebase_password.trim().to_string();
        self.store_id = self.store_id.trim().to_lowercase();
        if let Ok(id) = uuid::Uuid::parse_str(&self.store_id) {
            self.store_id = id.to_string();
        }
        self.store_name = self.store_name.trim().to_string();
        if self.device_id.trim().is_empty() {
            self.device_id = uuid::Uuid::new_v4().to_string();
        }
        if let Some(name) = detected_name {
            self.device_name = name;
        } else if self.device_name.trim().is_empty() {
            self.device_name = "Perangkat ini".into();
        }
        if self.device_code.trim().is_empty() {
            self.device_code = format!("{:03}", random_slot());
        }
    }
}

fn format_device_name(
    manufacturer: Option<&str>,
    model: Option<&str>,
    hostname: Option<&str>,
) -> Option<String> {
    let manufacturer = manufacturer
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let model = model.map(str::trim).filter(|value| !value.is_empty());
    let hostname = hostname.map(str::trim).filter(|value| !value.is_empty());

    match (manufacturer, model) {
        (Some(manufacturer), Some(model)) => Some(format!("{manufacturer} {model}")),
        (Some(manufacturer), None) => Some(manufacturer.to_string()),
        (None, Some(model)) => Some(model.to_string()),
        (None, None) => hostname.map(str::to_string),
    }
}

fn command_output(command: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(command).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!value.is_empty()).then_some(value)
}

#[cfg(target_os = "android")]
fn detected_device_name() -> Option<String> {
    let manufacturer = command_output("/system/bin/getprop", &["ro.product.manufacturer"]);
    let model = command_output("/system/bin/getprop", &["ro.product.model"]);
    format_device_name(manufacturer.as_deref(), model.as_deref(), None)
}

#[cfg(not(target_os = "android"))]
fn detected_device_name() -> Option<String> {
    let hostname = std::env::var("COMPUTERNAME")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            std::env::var("HOSTNAME")
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .or_else(|| command_output("hostname", &[]));
    format_device_name(None, None, hostname.as_deref())
}

fn random_slot() -> u16 {
    use rand_core::RngCore;
    (rand_core::OsRng.next_u32() & 0x0fff) as u16
}

/// Batas percobaan ulang saat nomor unik sudah dipakai penulis lain.
pub const MAX_UNIQUE_ATTEMPTS: usize = 4;

pub fn is_unique_violation(err: &rusqlite::Error) -> bool {
    matches!(
        err,
        rusqlite::Error::SqliteFailure(e, _)
            if e.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
    )
}

/// Membuat nomor lalu menyisipkannya, dan mengulang dengan nomor baru bila
/// insert ditolak karena nomor itu sudah dipakai transaksi lain.
///
/// Dua perangkat dapat menghitung nomor yang sama sebelum salah satunya masuk,
/// sedangkan kolom nomor dokumen bersifat UNIQUE. Galat UNIQUE di SQLite hanya
/// membatalkan statement, bukan transaksi, sehingga nomor berikutnya masih bisa
/// dicoba di transaksi yang sama; pembacaan ulang setelah kegagalan juga sudah
/// melihat baris yang baru di-commit penulis lain karena setiap statement di
/// luar transaksi membaca snapshot terbaru. Pengembaliannya nomor yang akhirnya
/// dipakai beserta nilai insert.
pub fn retry_unique_number<T, G, I>(
    mut next_number: G,
    mut insert: I,
    conflict: &str,
) -> Result<(String, T), String>
where
    G: FnMut() -> Result<String, String>,
    I: FnMut(&str) -> rusqlite::Result<T>,
{
    for _ in 0..MAX_UNIQUE_ATTEMPTS {
        let number = next_number()?;
        match insert(&number) {
            Ok(value) => return Ok((number, value)),
            Err(err) if is_unique_violation(&err) => continue,
            Err(err) => return Err(err.to_string()),
        }
    }
    Err(format!(
        "{conflict} setelah {MAX_UNIQUE_ATTEMPTS} percobaan. Coba simpan lagi."
    ))
}

/// Batas tunggu saat berkas database sedang dikunci koneksi lain.
pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Menyiapkan koneksi SQLite milik aplikasi.
///
/// SQLite sendiri mematikan penegakan foreign key (`PRAGMA foreign_keys` = 0),
/// tetapi build `rusqlite` bundled mengompilasi `SQLITE_DEFAULT_FOREIGN_KEYS=1`
/// sehingga di build ini kolom `REFERENCES` sudah ditegakkan. Tetap dipasang
/// eksplisit agar tidak bergantung pada opsi kompilasi SQLite. Pengaturan ini
/// berlaku per koneksi dan tidak tersimpan di berkas, jadi harus dipasang
/// setiap kali koneksi dibuka. Tanpa `busy_timeout`, penulisan kedua langsung
/// gagal dengan "database is locked".
pub fn configure(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(BUSY_TIMEOUT)?;
    conn.pragma_update(None, "foreign_keys", true)?;
    // WAL bertahan di berkas, jadi cukup dipasang sekali, tetapi PRAGMA ini
    // mengembalikan satu baris dan bisa ditolak folder jaringan. Aplikasi lebih
    // baik tetap terbuka dengan mode jurnal lama daripada gagal start.
    let _ = conn.query_row("PRAGMA journal_mode = WAL", [], |row| {
        row.get::<_, String>(0)
    });
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

/// Membuka database aplikasi dengan pengaturan di atas.
pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<rusqlite::Connection> {
    let conn = rusqlite::Connection::open(path)?;
    configure(&conn)?;
    Ok(conn)
}

/// Memuat konfigurasi database. Instalasi lama otomatis memakai mode lokal.
pub fn load_or_create(path: &Path, has_users: bool) -> Result<DatabaseConfig, String> {
    let existed = path.exists();
    let mut cfg = if existed {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str::<DatabaseConfig>(&raw)
            .map_err(|e| format!("Konfigurasi database rusak: {e}"))?
    } else {
        DatabaseConfig::blank()
    };
    let original = if existed {
        Some(serde_json::to_value(&cfg).map_err(|e| e.to_string())?)
    } else {
        None
    };
    cfg.normalize();
    if has_users && !cfg.configured {
        cfg.configured = true;
        if !cfg.is_online() {
            cfg.mode = "local".into();
        }
    }
    if let Some(original) = original {
        let normalized = serde_json::to_value(&cfg).map_err(|e| e.to_string())?;
        if original != normalized {
            save_to_path(path, &cfg)?;
        }
    }
    if !existed {
        save_to_path(path, &cfg)?;
    }
    Ok(cfg)
}

pub fn save_to_path(path: &Path, cfg: &DatabaseConfig) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, raw).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStatus {
    pub configured: bool,
    pub mode: String,
    pub store_id: String,
    pub store_name: String,
    pub device_id: String,
    pub device_name: String,
    pub device_code: String,
    pub supabase_url: String,
    pub has_key: bool,
    pub sheets_url: String,
    pub has_sheets_token: bool,
    pub firebase_project: String,
    pub firebase_email: String,
    pub has_firebase_api_key: bool,
    pub joined: bool,
    pub sync: sync::SyncStatus,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseConfigView {
    pub mode: String,
    pub supabase_url: String,
    pub supabase_key: String,
    pub sheets_url: String,
    pub sheets_token: String,
    pub firebase_project: String,
    pub firebase_api_key: String,
    pub firebase_email: String,
    pub firebase_password: String,
    pub store_id: String,
    pub store_name: String,
    pub device_id: String,
    pub device_name: String,
}

fn status_from(state: &AppState) -> Result<DatabaseStatus, String> {
    let cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    let sync = state
        .sync
        .lock()
        .map_err(|_| "Status sinkronisasi tidak tersedia.")?
        .clone();
    let (pending, failed) = state
        .db
        .lock()
        .ok()
        .map(|conn| {
            let pending = conn
                .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap_or(0);
            let failed = conn
                .query_row("SELECT COUNT(*) FROM sync_errors", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap_or(0);
            (pending, failed)
        })
        .unwrap_or((0, 0));
    Ok(DatabaseStatus {
        configured: cfg.configured,
        mode: cfg.mode,
        store_id: cfg.store_id,
        store_name: cfg.store_name,
        device_id: cfg.device_id,
        device_name: cfg.device_name,
        device_code: cfg.device_code,
        supabase_url: cfg.supabase_url,
        has_key: !cfg.supabase_key.is_empty(),
        sheets_url: cfg.sheets_url,
        has_sheets_token: !cfg.sheets_token.is_empty(),
        firebase_project: cfg.firebase_project,
        firebase_email: cfg.firebase_email,
        has_firebase_api_key: !cfg.firebase_api_key.is_empty(),
        joined: cfg.joined,
        sync: sync::SyncStatus {
            pending,
            failed,
            ..sync
        },
    })
}

#[tauri::command]
pub fn database_status(state: State<AppState>) -> Result<DatabaseStatus, String> {
    let mut status = status_from(&state)?;
    if is_setup_or_owner(&state).is_err() {
        // ID toko adalah kunci akses data. Jangan tampilkan ke sesi non-Owner.
        status.store_id.clear();
    }
    Ok(status)
}

#[tauri::command]
pub fn database_schema_sql() -> String {
    include_str!("../../supabase/schema.sql").to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseTestInput {
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub supabase_url: String,
    #[serde(default)]
    pub supabase_key: String,
    #[serde(default)]
    pub sheets_url: String,
    #[serde(default)]
    pub sheets_token: String,
    #[serde(default)]
    pub firebase_project: String,
    #[serde(default)]
    pub firebase_api_key: String,
    #[serde(default)]
    pub firebase_email: String,
    #[serde(default)]
    pub firebase_password: String,
    pub store_id: Option<String>,
    #[serde(default)]
    pub allow_empty: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseTestResult {
    pub ok: bool,
    pub schema_ready: bool,
    pub message: String,
    pub project_ref: String,
    pub store_id: String,
}

pub fn validate_url(raw: &str) -> Result<String, String> {
    let value = raw.trim().trim_end_matches('/');
    let parsed = url::Url::parse(value).map_err(|_| "URL Supabase tidak valid.".to_string())?;
    match parsed.scheme() {
        "https" => {}
        "http" if matches!(parsed.host_str(), Some("localhost") | Some("127.0.0.1")) => {}
        _ => return Err("URL harus memakai https.".into()),
    }
    if parsed.host_str().unwrap_or_default().is_empty() {
        return Err("URL Supabase tidak valid.".into());
    }
    if parsed.path() != "/" {
        return Err("URL hanya sampai alamat proyek, tanpa /rest/v1 atau path lain.".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("URL proyek tidak boleh memuat query atau fragment.".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL proyek tidak boleh memuat username/password.".into());
    }
    Ok(value.to_string())
}

/// URL Web App Apps Script. Path `/exec` wajib ada karena alamat `/dev`
/// hanya bisa dibuka pemilik skrip.
pub fn validate_sheets_url(raw: &str) -> Result<String, String> {
    let value = raw.trim().trim_end_matches('/');
    let parsed = url::Url::parse(value).map_err(|_| "URL Apps Script tidak valid.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("URL Apps Script harus memakai https.".into());
    }
    let host = parsed.host_str().unwrap_or_default();
    if host != "script.google.com" {
        return Err("URL harus alamat Web App dari script.google.com.".into());
    }
    if !parsed.path().ends_with("/exec") {
        return Err("URL harus alamat /exec hasil deploy, bukan /dev.".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("URL Apps Script tidak boleh memuat query atau fragment.".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL Apps Script tidak boleh memuat username/password.".into());
    }
    Ok(value.to_string())
}

fn project_ref(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.split('.').next().unwrap_or(h).to_string())
        })
        .unwrap_or_default()
}

/// Publishable/secret key baru bukan JWT, jadi hanya boleh dikirim lewat
/// header apikey. Anon/service_role JWT lama tetap memakai Bearer.
pub(crate) fn with_key_headers(
    request: reqwest::blocking::RequestBuilder,
    key: &str,
) -> reqwest::blocking::RequestBuilder {
    let request = request.header("apikey", key);
    if key.starts_with("sb_") {
        request
    } else {
        request.header("Authorization", format!("Bearer {key}"))
    }
}

pub(crate) fn looks_like_service_role(key: &str) -> bool {
    if key.starts_with("sb_secret_") {
        return true;
    }
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() == 3 {
        let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(parts[1])
            .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(parts[1]))
            .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(parts[1]))
            .or_else(|_| base64::engine::general_purpose::STANDARD.decode(parts[1]));
        if let Ok(bytes) = decoded
            && let Ok(v) = serde_json::from_slice::<Value>(&bytes)
        {
            return v.get("role").and_then(Value::as_str) == Some("service_role");
        }
    }
    false
}

pub fn test_connection(
    url: &str,
    key: &str,
    store_id: &str,
    allow_empty: bool,
) -> DatabaseTestResult {
    // ID toko yang diuji selalu dikembalikan agar UI bisa menolak hasil tes basi.
    let mut result = probe(url, key, store_id, allow_empty);
    if let Ok(id) = uuid::Uuid::parse_str(store_id.trim()) {
        result.store_id = id.to_string();
    }
    result
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SheetsPing {
    ok: bool,
    #[serde(default)]
    message: String,
    #[serde(default)]
    schema_ready: bool,
    #[serde(default)]
    has_users: bool,
}

fn sheets_result(
    message: String,
    ok: bool,
    schema_ready: bool,
    store: String,
) -> DatabaseTestResult {
    DatabaseTestResult {
        ok,
        schema_ready,
        message,
        project_ref: String::new(),
        store_id: store,
    }
}

/// Menguji Web App Apps Script: URL, token, dan isi spreadsheet.
fn test_sheets_connection(
    url: &str,
    token: &str,
    store_id: &str,
    allow_empty: bool,
) -> DatabaseTestResult {
    let store = store_id.trim().to_lowercase();
    let url = match validate_sheets_url(url) {
        Ok(value) => value,
        Err(message) => return sheets_result(message, false, false, store),
    };
    let token = token.trim();
    if token.is_empty() {
        return sheets_result("Token Apps Script wajib diisi.".into(), false, false, store);
    }
    let checking_store = !store.is_empty();
    if checking_store && uuid::Uuid::parse_str(&store).is_err() {
        return sheets_result(
            "ID toko harus berupa UUID yang valid.".into(),
            false,
            false,
            store,
        );
    }
    let client = match Client::builder().timeout(Duration::from_secs(20)).build() {
        Ok(client) => client,
        Err(error) => return sheets_result(error.to_string(), false, false, store),
    };
    let response = client
        .post(&url)
        .json(&serde_json::json!({
            "token": token,
            "action": "ping",
            "storeId": store,
        }))
        .send();
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            return sheets_result(
                format!("Tidak dapat menghubungi Apps Script: {error}"),
                false,
                false,
                store,
            );
        }
    };
    let code = response.status().as_u16();
    let body = response.text().unwrap_or_default();
    if !(200..300).contains(&code) {
        let short: String = body.chars().take(180).collect();
        return sheets_result(
            format!("Apps Script membalas HTTP {code}. {short}"),
            false,
            false,
            store,
        );
    }
    let ping: SheetsPing = match serde_json::from_str(&body) {
        Ok(ping) => ping,
        Err(_) => {
            return sheets_result(
                "Balasan bukan JSON. Pastikan skrip memakai doPost dan deploy sebagai Web App."
                    .into(),
                false,
                false,
                store,
            );
        }
    };
    if !ping.ok {
        let message = if ping.message.is_empty() {
            "Apps Script menolak permintaan.".to_string()
        } else {
            ping.message
        };
        return sheets_result(message, false, false, store);
    }
    if !ping.schema_ready {
        return sheets_result(
            "Spreadsheet belum punya sheet events. Jalankan fungsi siapkan() di editor Apps Script."
                .into(),
            false,
            false,
            store,
        );
    }
    if checking_store && !ping.has_users && !allow_empty {
        return sheets_result(
            "Sheet siap, tetapi akun pengguna toko ini belum tersinkron. Pastikan perangkat pertama sudah membuat Owner dan sinkronisasi awalnya selesai."
                .into(),
            false,
            true,
            store,
        );
    }
    let message = if checking_store && !ping.has_users {
        "Sheet siap. Spreadsheet ini belum punya data untuk toko tersebut.".to_string()
    } else {
        "Terhubung. Spreadsheet siap menerima data.".to_string()
    };
    sheets_result(message, true, true, store)
}

fn firestore_result(
    project: String,
    message: String,
    ok: bool,
    schema_ready: bool,
    store: String,
) -> DatabaseTestResult {
    DatabaseTestResult {
        ok,
        schema_ready,
        message,
        project_ref: project,
        store_id: store,
    }
}

/// Menguji login Firebase lalu membaca koleksi event toko.
fn test_firestore_connection(
    project: &str,
    api_key: &str,
    email: &str,
    password: &str,
    store_id: &str,
    allow_empty: bool,
) -> DatabaseTestResult {
    let store = store_id.trim().to_lowercase();
    let project = match crate::firebase::validate_project_id(project) {
        Ok(value) => value,
        Err(message) => return firestore_result(String::new(), message, false, false, store),
    };
    let api_key = api_key.trim();
    let email = email.trim();
    if api_key.is_empty() {
        return firestore_result(
            project,
            "Web API key Firebase wajib diisi.".into(),
            false,
            false,
            store,
        );
    }
    if email.is_empty() || password.is_empty() {
        return firestore_result(
            project,
            "Email dan password akun Firebase wajib diisi.".into(),
            false,
            false,
            store,
        );
    }
    let checking_store = !store.is_empty();
    if checking_store && uuid::Uuid::parse_str(&store).is_err() {
        return firestore_result(
            project,
            "ID toko harus berupa UUID yang valid.".into(),
            false,
            false,
            store,
        );
    }
    let client = match Client::builder().timeout(Duration::from_secs(20)).build() {
        Ok(client) => client,
        Err(error) => {
            return firestore_result(project, error.to_string(), false, false, store);
        }
    };
    let token = match crate::firebase::id_token(&client, api_key, email, password) {
        Ok(token) => token,
        Err(message) => return firestore_result(project, message, false, false, store),
    };
    let base = crate::firebase::documents_base(&project);
    // Toko baru belum punya ID. Koleksi `_probe` hanya dibaca, tidak ditulis.
    let probe = if checking_store {
        store.clone()
    } else {
        "_probe".to_string()
    };
    let url = format!("{base}:runQuery");
    let query = crate::firebase::run_query_body(
        &project,
        &probe,
        crate::firebase::events_query(None, None, 1),
    );
    let resp = client.post(&url).bearer_auth(&token).json(&query).send();
    let resp = match resp {
        Ok(resp) => resp,
        Err(error) => {
            return firestore_result(
                project,
                format!("Tidak dapat menghubungi Firestore: {error}"),
                false,
                false,
                store,
            );
        }
    };
    let code = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if !(200..300).contains(&code) {
        if crate::firebase::token_rejected(&body, code) {
            crate::firebase::forget_token();
        }
        return firestore_result(
            project,
            crate::firebase::firestore_error(&body, code),
            false,
            false,
            store,
        );
    }
    if !checking_store || allow_empty {
        return firestore_result(
            project,
            "Terhubung. Firestore siap menerima data.".into(),
            true,
            true,
            store,
        );
    }
    // Bergabung hanya boleh jika akun pengguna toko sudah tersinkron.
    let users_query = crate::firebase::run_query_body(
        &project,
        &probe,
        crate::firebase::events_query(Some("users"), None, 1),
    );
    let resp = client
        .post(&url)
        .bearer_auth(&token)
        .json(&users_query)
        .send();
    let resp = match resp {
        Ok(resp) => resp,
        Err(error) => {
            return firestore_result(
                project,
                format!("Tidak dapat menghubungi Firestore: {error}"),
                false,
                false,
                store,
            );
        }
    };
    let code = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if !(200..300).contains(&code) {
        return firestore_result(
            project,
            crate::firebase::firestore_error(&body, code),
            false,
            false,
            store,
        );
    }
    let has_users = crate::firebase::parse_events(&body)
        .map(|events| !events.is_empty())
        .unwrap_or(false);
    if !has_users {
        return firestore_result(
            project,
            "Firestore siap, tetapi akun pengguna toko ini belum tersinkron. Pastikan perangkat pertama sudah membuat Owner dan sinkronisasi awalnya selesai.".into(),
            false,
            true,
            store,
        );
    }
    firestore_result(
        project,
        "Terhubung. Firestore siap menerima data.".into(),
        true,
        true,
        store,
    )
}

fn probe(url: &str, key: &str, store_id: &str, allow_empty: bool) -> DatabaseTestResult {
    let url = match validate_url(url) {
        Ok(v) => v,
        Err(message) => {
            return DatabaseTestResult {
                ok: false,
                schema_ready: false,
                message,
                project_ref: String::new(),
                store_id: String::new(),
            };
        }
    };
    let key = key.trim();
    if key.is_empty() {
        return DatabaseTestResult {
            ok: false,
            schema_ready: false,
            message: "Publishable/anon key wajib diisi.".into(),
            project_ref: project_ref(&url),
            store_id: store_id.trim().to_string(),
        };
    }
    if looks_like_service_role(key) {
        return DatabaseTestResult {
            ok: false,
            schema_ready: false,
            message:
                "Jangan memakai service_role/secret key di aplikasi. Gunakan publishable/anon key."
                    .into(),
            project_ref: project_ref(&url),
            store_id: store_id.trim().to_string(),
        };
    }
    let client = match Client::builder().timeout(Duration::from_secs(15)).build() {
        Ok(c) => c,
        Err(e) => {
            return DatabaseTestResult {
                ok: false,
                schema_ready: false,
                message: e.to_string(),
                project_ref: project_ref(&url),
                store_id: store_id.trim().to_string(),
            };
        }
    };
    let mut request = with_key_headers(
        client
            .get(format!("{url}/rest/v1/rizkimotor_events"))
            .query(&[("select", "id"), ("limit", "1")]),
        key,
    );
    let store = if store_id.trim().is_empty() {
        String::new()
    } else {
        match uuid::Uuid::parse_str(store_id.trim()) {
            Ok(id) => id.to_string(),
            Err(_) => {
                return DatabaseTestResult {
                    ok: false,
                    schema_ready: false,
                    message: "ID toko harus berupa UUID yang valid.".into(),
                    project_ref: project_ref(&url),
                    store_id: store_id.trim().to_string(),
                };
            }
        }
    };
    let checking_store = !store.is_empty();
    if checking_store {
        request = request
            .query(&[("store_id", format!("eq.{store}"))])
            .header("x-store-id", store);
        if !allow_empty {
            // Bergabung hanya boleh jika akun pengguna sudah pernah tersinkron,
            // bukan sekadar ada produk/transaksi lama.
            request = request.query(&[("entity", "eq.users"), ("op", "eq.upsert")]);
        }
    }
    match request.send() {
        Ok(resp) => {
            let code = resp.status().as_u16();
            if (200..300).contains(&code) {
                let body = resp.text().unwrap_or_default();
                let has_event = serde_json::from_str::<Vec<serde_json::Value>>(&body)
                    .map(|rows| !rows.is_empty())
                    .unwrap_or(false);
                if checking_store && !has_event && !allow_empty {
                    DatabaseTestResult {
                        ok: false,
                        schema_ready: true,
                        message: "Tabel siap, tetapi akun pengguna toko ini belum tersinkron. Pastikan perangkat pertama sudah membuat Owner dan sinkronisasi awalnya selesai.".into(),
                        project_ref: project_ref(&url),
                        store_id: store_id.trim().to_string(),
                    }
                } else if checking_store && !has_event {
                    DatabaseTestResult {
                        ok: true,
                        schema_ready: true,
                        message: "Tabel siap. Proyek ini belum punya data untuk toko tersebut."
                            .into(),
                        project_ref: project_ref(&url),
                        store_id: store_id.trim().to_string(),
                    }
                } else {
                    DatabaseTestResult {
                        ok: true,
                        schema_ready: true,
                        message: "Terhubung. Tabel sinkronisasi siap.".into(),
                        project_ref: project_ref(&url),
                        store_id: store_id.trim().to_string(),
                    }
                }
            } else if code == 404 || code == 400 {
                DatabaseTestResult { ok: true, schema_ready: false, message: "Proyek terhubung, tetapi tabel sinkronisasi belum dibuat. Jalankan SQL skema di Supabase SQL Editor.".into(), project_ref: project_ref(&url), store_id: store_id.trim().to_string() }
            } else if code == 401 || code == 403 {
                DatabaseTestResult {
                    ok: false,
                    schema_ready: false,
                    message:
                        "Key ditolak Supabase. Pastikan memakai publishable/anon key yang benar."
                            .into(),
                    project_ref: project_ref(&url),
                    store_id: store_id.trim().to_string(),
                }
            } else {
                let body = resp.text().unwrap_or_default();
                DatabaseTestResult {
                    ok: false,
                    schema_ready: false,
                    message: format!(
                        "Supabase membalas HTTP {code}. {}",
                        body.chars().take(180).collect::<String>()
                    ),
                    project_ref: project_ref(&url),
                    store_id: store_id.trim().to_string(),
                }
            }
        }
        Err(e) => DatabaseTestResult {
            ok: false,
            schema_ready: false,
            message: format!("Tidak dapat terhubung: {e}"),
            project_ref: project_ref(&url),
            store_id: store_id.trim().to_string(),
        },
    }
}

#[tauri::command(async)]
pub fn database_test(
    state: State<AppState>,
    input: DatabaseTestInput,
) -> Result<DatabaseTestResult, String> {
    is_setup_or_owner(&state)?;
    if input.mode == "sheets" {
        return Ok(test_sheets_connection(
            &input.sheets_url,
            &input.sheets_token,
            input.store_id.as_deref().unwrap_or_default(),
            input.allow_empty,
        ));
    }
    if input.mode == "firestore" {
        return Ok(test_firestore_connection(
            &input.firebase_project,
            &input.firebase_api_key,
            &input.firebase_email,
            &input.firebase_password,
            input.store_id.as_deref().unwrap_or_default(),
            input.allow_empty,
        ));
    }
    Ok(test_connection(
        &input.supabase_url,
        &input.supabase_key,
        input.store_id.as_deref().unwrap_or_default(),
        input.allow_empty,
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseSaveInput {
    pub mode: String,
    pub supabase_url: Option<String>,
    pub supabase_key: Option<String>,
    pub sheets_url: Option<String>,
    pub sheets_token: Option<String>,
    pub firebase_project: Option<String>,
    pub firebase_api_key: Option<String>,
    pub firebase_email: Option<String>,
    pub firebase_password: Option<String>,
    pub store_id: Option<String>,
    pub store_name: Option<String>,
}

fn is_setup_or_owner(state: &AppState) -> Result<(), String> {
    let count: i64 = state
        .db
        .lock()
        .map_err(|_| "Database tidak tersedia.")?
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if count == 0 {
        return Ok(());
    }
    let session = state.session.lock().map_err(|_| "Sesi tidak tersedia.")?;
    match session.as_ref() {
        Some(user) if user.role == Role::Owner => Ok(()),
        _ => Err("Hanya Owner yang dapat mengubah koneksi database.".into()),
    }
}

fn has_business_data(conn: &rusqlite::Connection) -> bool {
    ["sales", "products", "customers", "purchase_orders"]
        .iter()
        .any(|table| {
            conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0)
                > 0
        })
}

/// Sinkronisasi hanya boleh berjalan satu per satu. Tolak permintaan baru
/// selama putaran sebelumnya belum selesai.
fn begin_sync(state: &AppState) -> Result<std::sync::MutexGuard<'_, ()>, String> {
    state
        .sync_lock
        .try_lock()
        .map_err(|_| "Sinkronisasi sedang berjalan. Coba lagi setelah selesai.".to_string())
}

/// Menentukan ID toko untuk mode online. Toko hanya boleh diganti bila
/// perangkat belum punya data; perangkat yang sudah berisi data hanya boleh
/// bergabung lewat instalasi baru.
fn resolve_online_store(
    cfg: &DatabaseConfig,
    conn: &rusqlite::Connection,
    requested: &str,
) -> Result<(String, bool), String> {
    let requested_store = match requested.trim() {
        "" => String::new(),
        value => uuid::Uuid::parse_str(value)
            .map(|id| id.to_string())
            .map_err(|_| "ID toko harus berupa UUID yang valid.".to_string())?,
    };
    let next_store = if requested_store.is_empty() {
        if cfg.store_id.is_empty() {
            uuid::Uuid::new_v4().to_string()
        } else {
            cfg.store_id.clone()
        }
    } else {
        requested_store.clone()
    };
    if cfg.store_id != next_store {
        let local_users: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .unwrap_or(0);
        let has_data = local_users > 0 || has_business_data(conn);
        if has_data && !cfg.store_id.is_empty() {
            return Err("Toko tidak bisa diganti karena perangkat ini sudah punya data. Buat cadangan/reset terlebih dahulu.".into());
        }
        if has_data && cfg.store_id.is_empty() && !requested_store.is_empty() {
            return Err("Perangkat ini sudah punya data lokal. Untuk bergabung ke toko online yang sudah ada, gunakan instalasi baru; atau kosongkan ID toko untuk membuat toko online baru dari data ini.".into());
        }
    }
    Ok((next_store, !requested_store.is_empty()))
}

#[tauri::command(async)]
pub fn database_save(
    state: State<AppState>,
    input: DatabaseSaveInput,
) -> Result<DatabaseStatus, String> {
    is_setup_or_owner(&state)?;
    let mut cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    let previous_store = cfg.store_id.clone();
    let mode = match input.mode.as_str() {
        "supabase" => "supabase",
        "sheets" => "sheets",
        "firestore" => "firestore",
        _ => "local",
    };
    let mut project_changed = false;
    if mode != "local" {
        if mode == "supabase" {
            let url = validate_url(input.supabase_url.as_deref().unwrap_or(&cfg.supabase_url))?;
            let supplied_key = input.supabase_key.as_deref().unwrap_or("").trim();
            if !supplied_key.is_empty() {
                if looks_like_service_role(supplied_key) {
                    return Err("Jangan memakai service_role/secret key di aplikasi. Gunakan publishable/anon key.".into());
                }
                cfg.supabase_key = supplied_key.to_string();
            }
            if cfg.supabase_key.is_empty() {
                return Err("Publishable/anon key wajib diisi.".into());
            }
            project_changed = !cfg.supabase_url.is_empty() && cfg.supabase_url != url;
            cfg.supabase_url = url;
        } else if mode == "sheets" {
            let url = validate_sheets_url(input.sheets_url.as_deref().unwrap_or(&cfg.sheets_url))?;
            let supplied_token = input.sheets_token.as_deref().unwrap_or("").trim();
            if !supplied_token.is_empty() {
                cfg.sheets_token = supplied_token.to_string();
            }
            if cfg.sheets_token.is_empty() {
                return Err("Token Apps Script wajib diisi.".into());
            }
            project_changed = !cfg.sheets_url.is_empty() && cfg.sheets_url != url;
            cfg.sheets_url = url;
        } else {
            let project = crate::firebase::validate_project_id(
                input
                    .firebase_project
                    .as_deref()
                    .unwrap_or(&cfg.firebase_project),
            )?;
            let supplied_key = input.firebase_api_key.as_deref().unwrap_or("").trim();
            if !supplied_key.is_empty() {
                cfg.firebase_api_key = supplied_key.to_string();
            }
            if cfg.firebase_api_key.is_empty() {
                return Err("Web API key Firebase wajib diisi.".into());
            }
            let email = input
                .firebase_email
                .as_deref()
                .unwrap_or(&cfg.firebase_email)
                .trim();
            if email.is_empty() {
                return Err("Email akun Firebase wajib diisi.".into());
            }
            cfg.firebase_email = email.to_string();
            let supplied_password = input.firebase_password.as_deref().unwrap_or("").trim();
            if !supplied_password.is_empty() {
                cfg.firebase_password = supplied_password.to_string();
            }
            if cfg.firebase_password.is_empty() {
                return Err("Password akun Firebase wajib diisi.".into());
            }
            project_changed = !cfg.firebase_project.is_empty() && cfg.firebase_project != project;
            cfg.firebase_project = project;
        }
        let requested = input.store_id.as_deref().unwrap_or("");
        let (next_store, joined) = {
            let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
            resolve_online_store(&cfg, &conn, requested)?
        };
        if cfg.store_id.is_empty() || cfg.store_id != next_store {
            cfg.joined = joined;
        }
        cfg.store_id = next_store;
        cfg.store_name = input
            .store_name
            .as_deref()
            .unwrap_or(&cfg.store_name)
            .trim()
            .to_string();
        cfg.mode = mode.to_string();
    } else {
        cfg.mode = "local".into();
    }
    cfg.configured = true;
    cfg.normalize();
    // Tahan sync lock agar event proyek/store lama tidak masuk saat konfigurasi
    // sedang direset dan snapshot baru sedang dibuat.
    let sync_guard = begin_sync(&state)?;
    if cfg.is_online() && (project_changed || previous_store != cfg.store_id) {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        sync::reset_remote_state(&conn, &cfg.store_id)?;
    }
    save_to_path(&state.config_path, &cfg)?;
    {
        let mut guard = state
            .database
            .lock()
            .map_err(|_| "Konfigurasi database tidak tersedia.")?;
        *guard = cfg.clone();
    }
    {
        let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        sync::bootstrap(&mut conn, &cfg)?;
    }
    {
        let mut status = state
            .sync
            .lock()
            .map_err(|_| "Status sinkronisasi tidak tersedia.")?;
        status.state = if cfg.is_online() {
            "idle".into()
        } else {
            "local".into()
        };
        status.last_error = None;
        // Google Sheets tidak punya websocket; perubahan diambil lewat polling.
        status.realtime = if cfg.is_online() && !cfg.is_sheets() && !cfg.is_firestore() {
            "connecting".into()
        } else {
            "off".into()
        };
        status.realtime_error = None;
    }
    drop(sync_guard);
    // Konfigurasi berubah: segera bangunkan pengirim dan klien Realtime.
    state.wake_sync();
    // Sinkronisasi awal dijalankan thread latar belakang agar penyimpanan
    // konfigurasi tidak menunggu unggahan data besar.
    status_from(&state)
}

#[tauri::command]
pub fn database_config(state: State<AppState>) -> Result<DatabaseConfigView, String> {
    is_setup_or_owner(&state)?;
    let cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    Ok(DatabaseConfigView {
        mode: cfg.mode,
        supabase_url: cfg.supabase_url,
        supabase_key: cfg.supabase_key,
        sheets_url: cfg.sheets_url,
        sheets_token: cfg.sheets_token,
        firebase_project: cfg.firebase_project,
        firebase_api_key: cfg.firebase_api_key,
        firebase_email: cfg.firebase_email,
        firebase_password: cfg.firebase_password,
        store_id: cfg.store_id,
        store_name: cfg.store_name,
        device_id: cfg.device_id,
        device_name: cfg.device_name,
    })
}

#[tauri::command(async)]
pub fn database_retry_failed(state: State<AppState>) -> Result<DatabaseStatus, String> {
    is_setup_or_owner(&state)?;
    let cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    if !cfg.is_online() {
        return Err("Mode database masih lokal.".into());
    }
    let sync_guard = begin_sync(&state)?;
    {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        sync::retry_failed_events(&conn, &cfg)?;
    }
    drop(sync_guard);
    sync::sync_once(&state, &cfg)?;
    status_from(&state)
}

#[tauri::command(async)]
pub fn database_sync_now(state: State<AppState>) -> Result<DatabaseStatus, String> {
    is_setup_or_owner(&state)?;
    let cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    if !cfg.is_online() {
        return Err("Mode database masih lokal.".into());
    }
    sync::sync_once(&state, &cfg)?;
    status_from(&state)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFailureSummary {
    pub message: String,
    pub count: i64,
}

fn sync_failure_summaries(
    conn: &rusqlite::Connection,
) -> rusqlite::Result<Vec<SyncFailureSummary>> {
    let mut statement = conn.prepare(
        "SELECT message, COUNT(*) FROM sync_errors GROUP BY message ORDER BY COUNT(*) DESC, message ASC",
    )?;
    statement
        .query_map([], |row| {
            Ok(SyncFailureSummary {
                message: row.get(0)?,
                count: row.get(1)?,
            })
        })?
        .collect()
}

#[tauri::command]
pub fn database_sync_failures(state: State<AppState>) -> Result<Vec<SyncFailureSummary>, String> {
    is_setup_or_owner(&state)?;
    let cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    if !cfg.is_online() {
        return Err("Mode database masih lokal.".into());
    }
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    sync_failure_summaries(&conn).map_err(|e| e.to_string())
}

/// Menjalankan sinkronisasi latar belakang tanpa memblokir UI.
pub fn start_sync(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            let state = app.state::<AppState>();
            let cfg = match state.database.lock() {
                Ok(guard) => guard.clone(),
                Err(_) => {
                    std::thread::sleep(Duration::from_secs(4));
                    continue;
                }
            };
            if cfg.is_online() && cfg.configured {
                if crate::database::looks_like_service_role(&cfg.supabase_key) {
                    // Pesan jelas di Pengaturan; tidak mencoba terus-menerus.
                    if let Ok(mut status) = state.sync.lock() {
                        status.state = "error".into();
                        status.last_error = Some(
                            "Kunci database tidak valid. Gunakan publishable/anon key, bukan service_role."
                                .into(),
                        );
                    }
                } else {
                    let _ = sync::sync_once(&state, &cfg);
                }
            }
            // Polling 4 detik tetap menjadi fallback. Notifikasi Realtime atau
            // tulisan lokal ke sync_outbox dapat membangunkan lebih cepat.
            let (lock, cvar) = &*state.sync_wake;
            let mut pending = match lock.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            if !*pending {
                let result = match cvar.wait_timeout(pending, Duration::from_secs(4)) {
                    Ok(result) => result,
                    Err(poisoned) => poisoned.into_inner(),
                };
                pending = result.0;
            }
            *pending = false;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    fn unique_error() -> rusqlite::Error {
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE),
            None,
        )
    }

    #[test]
    fn document_suffix_only_applies_when_store_is_online() {
        let mut cfg = DatabaseConfig::blank();
        cfg.device_code = "007".into();
        assert_eq!(cfg.document_suffix(), "");
        cfg.store_id = "11111111-1111-4111-8111-111111111111".into();
        assert_eq!(cfg.document_suffix(), "007");
    }

    #[test]
    fn retries_unique_number_with_fresh_number() {
        let mut numbers = ["INV-1", "INV-2"].into_iter();
        let mut inserted = Vec::new();
        let (number, _) = retry_unique_number(
            || Ok(numbers.next().unwrap().to_string()),
            |value| {
                if value == "INV-1" {
                    return Err(unique_error());
                }
                inserted.push(value.to_string());
                Ok(())
            },
            "Nomor bentrok",
        )
        .unwrap();

        assert_eq!(number, "INV-2");
        assert_eq!(inserted, ["INV-2"]);
    }

    #[test]
    fn reports_clear_conflict_after_max_attempts() {
        let error = retry_unique_number(
            || Ok("INV-1".to_string()),
            |_| Err::<(), _>(unique_error()),
            "Nomor bentrok dengan penyimpanan lain",
        )
        .unwrap_err();

        assert!(
            error.starts_with("Nomor bentrok dengan penyimpanan lain setelah 4 percobaan."),
            "pesan: {error}"
        );
        assert!(error.contains("Coba simpan lagi"), "pesan: {error}");
    }

    #[test]
    fn passes_through_errors_other_than_unique() {
        let error = retry_unique_number(
            || Ok("INV-1".to_string()),
            |_| Err::<(), _>(rusqlite::Error::QueryReturnedNoRows),
            "Nomor bentrok",
        )
        .unwrap_err();

        assert!(!error.contains("Coba simpan lagi"), "pesan: {error}");
        assert!(error.contains("no rows"), "pesan: {error}");
    }

    fn child_table(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
        conn.execute_batch(
            "CREATE TABLE parent (id INTEGER PRIMARY KEY);
             CREATE TABLE child (
                 id INTEGER PRIMARY KEY,
                 parent_id INTEGER NOT NULL REFERENCES parent(id)
             );",
        )
    }

    fn foreign_key_denied(error: &rusqlite::Error) -> bool {
        matches!(
            error,
            rusqlite::Error::SqliteFailure(e, _)
                if e.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY
        )
    }

    #[test]
    fn bundled_sqlite_already_enforces_foreign_keys_by_default() {
        // Koneksi polos (tanpa `configure`) sudah menolak baris yatim karena
        // libsqlite3-sys bundled memakai SQLITE_DEFAULT_FOREIGN_KEYS=1.
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        child_table(&conn).unwrap();
        let enabled: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(enabled, 1);
        let error = conn
            .execute("INSERT INTO child (id, parent_id) VALUES (1, 99)", [])
            .unwrap_err();
        assert!(foreign_key_denied(&error), "galat: {error}");
    }

    #[test]
    fn configure_enables_foreign_keys_even_when_the_default_is_off() {
        // Meniru build SQLite yang default-nya 0: pragma harus dipasang sendiri,
        // bukan bergantung pada bawaan koneksi.
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        child_table(&conn).unwrap();
        conn.execute("INSERT INTO child (id, parent_id) VALUES (1, 99)", [])
            .unwrap();

        configure(&conn).unwrap();

        let error = conn
            .execute("INSERT INTO child (id, parent_id) VALUES (2, 99)", [])
            .unwrap_err();
        assert!(foreign_key_denied(&error), "galat: {error}");
    }

    #[test]
    fn open_enables_foreign_keys_busy_timeout_and_wal() {
        let dir = std::env::temp_dir().join(format!("rizkimotor-pragma-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let conn = open(dir.join("rizkimotor.db")).unwrap();

        let foreign_keys: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);
        let journal: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(journal.to_lowercase(), "wal");
        let busy_timeout: i64 = conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(busy_timeout, BUSY_TIMEOUT.as_millis() as i64);

        child_table(&conn).unwrap();
        let error = conn
            .execute("INSERT INTO child (id, parent_id) VALUES (1, 99)", [])
            .unwrap_err();
        assert!(foreign_key_denied(&error), "galat: {error}");

        // Baris yang orang tuanya ada tetap diterima.
        conn.execute("INSERT INTO parent (id) VALUES (99)", [])
            .unwrap();
        conn.execute("INSERT INTO child (id, parent_id) VALUES (1, 99)", [])
            .unwrap();

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_failure_summaries_group_messages_without_event_details() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        sync::init_schema(&conn).unwrap();
        conn.execute(
            "INSERT INTO sync_errors (event_id, message) VALUES
                ('evt-1', 'UNIQUE constraint failed: products.code'),
                ('evt-2', 'UNIQUE constraint failed: products.code'),
                ('evt-3', 'UNIQUE constraint failed: customers.phone')",
            [],
        )
        .unwrap();

        let summaries = sync_failure_summaries(&conn).unwrap();

        assert_eq!(summaries.len(), 2);
        assert_eq!(
            summaries[0].message,
            "UNIQUE constraint failed: products.code"
        );
        assert_eq!(summaries[0].count, 2);
        assert_eq!(
            summaries[1].message,
            "UNIQUE constraint failed: customers.phone"
        );
        assert_eq!(summaries[1].count, 1);
    }

    #[test]
    fn validates_urls() {
        assert_eq!(
            validate_url("https://example.supabase.co/").unwrap(),
            "https://example.supabase.co"
        );
        assert!(validate_url("http://localhost:54321").is_ok());
        assert!(validate_url("http://example.com").is_err());
        assert!(validate_url("not a url").is_err());
        assert!(validate_url("https://example.supabase.co/rest/v1").is_err());
        assert!(validate_url("https://example.supabase.co?x=1").is_err());
        assert!(validate_url("https://user:pass@example.supabase.co").is_err());
    }

    #[test]
    fn rejects_service_role_keys() {
        assert!(looks_like_service_role("sb_secret_abc"));
        let payload =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"role":"service_role"}"#);
        assert!(looks_like_service_role(&format!("aaa.{payload}.bbb")));
        let anon = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"role":"anon"}"#);
        assert!(!looks_like_service_role(&format!("aaa.{anon}.bbb")));
        let padded = base64::engine::general_purpose::STANDARD.encode(r#"{"role":"service_role"}"#);
        assert!(looks_like_service_role(&format!("aaa.{padded}.bbb")));
    }

    #[test]
    fn publishable_key_avoids_bearer_header() {
        let client = Client::builder().build().unwrap();
        let request = with_key_headers(
            client.get("https://example.supabase.co/rest/v1/rizkimotor_events"),
            "sb_publishable_test",
        )
        .build()
        .unwrap();
        assert_eq!(
            request.headers().get("apikey").unwrap(),
            "sb_publishable_test"
        );
        assert!(
            request
                .headers()
                .get(reqwest::header::AUTHORIZATION)
                .is_none()
        );

        let request = with_key_headers(
            client.get("https://example.supabase.co/rest/v1/rizkimotor_events"),
            "eyJhbGciOiJIUzI1NiJ9.eyJyb2xlIjoiYW5vbiJ9.signature",
        )
        .build()
        .unwrap();
        assert_eq!(
            request
                .headers()
                .get(reqwest::header::AUTHORIZATION)
                .unwrap(),
            "Bearer eyJhbGciOiJIUzI1NiJ9.eyJyb2xlIjoiYW5vbiJ9.signature"
        );
    }

    #[test]
    fn legacy_install_becomes_local() {
        let path =
            std::env::temp_dir().join(format!("rizkimotor-db-{}.json", uuid::Uuid::new_v4()));
        let cfg = load_or_create(&path, true).unwrap();
        assert!(cfg.configured);
        assert_eq!(cfg.mode, "local");
        assert!(path.exists());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn fresh_install_needs_setup() {
        let path =
            std::env::temp_dir().join(format!("rizkimotor-db-{}.json", uuid::Uuid::new_v4()));
        let first = load_or_create(&path, false).unwrap();
        assert!(!first.configured);
        assert_eq!(first.mode, "local");
        assert!(path.exists());

        let second = load_or_create(&path, false).unwrap();
        assert_eq!(second.device_id, first.device_id);
        assert_eq!(second.device_code, first.device_code);
        assert_eq!(second.device_name, first.device_name);

        let after_setup = load_or_create(&path, true).unwrap();
        assert!(after_setup.configured);
        assert_eq!(after_setup.device_id, first.device_id);
        assert_eq!(after_setup.device_code, first.device_code);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn device_name_uses_manufacturer_and_model_or_hostname() {
        assert_eq!(
            format_device_name(Some(" Samsung "), Some(" SM-A546E "), Some("old-host")),
            Some("Samsung SM-A546E".into())
        );
        assert_eq!(
            format_device_name(None, None, Some(" DESKTOP-01 ")),
            Some("DESKTOP-01".into())
        );
        assert_eq!(format_device_name(None, None, Some("  ")), None);
    }

    #[test]
    fn refreshing_detected_name_preserves_device_code() {
        let mut cfg = DatabaseConfig::blank();
        cfg.device_name = "old-host".into();
        cfg.device_code = "072".into();

        cfg.normalize_with_device_name(Some("Samsung SM-A546E".into()));

        assert_eq!(cfg.device_name, "Samsung SM-A546E");
        assert_eq!(cfg.device_code, "072");
    }

    #[test]
    fn generated_device_identity_is_persisted_for_existing_config() {
        let path =
            std::env::temp_dir().join(format!("rizkimotor-db-{}.json", uuid::Uuid::new_v4()));
        std::fs::write(
            &path,
            serde_json::json!({
                "mode": "local",
                "device_id": "",
                "device_name": "",
                "device_code": "",
            })
            .to_string(),
        )
        .unwrap();

        let first = load_or_create(&path, false).unwrap();
        let persisted: DatabaseConfig =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

        assert_eq!(persisted.device_id, first.device_id);
        assert_eq!(persisted.device_name, first.device_name);
        assert_eq!(persisted.device_code, first.device_code);

        let second = load_or_create(&path, false).unwrap();
        assert_eq!(second.device_code, first.device_code);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn store_id_is_canonical_uuid() {
        let mut cfg = DatabaseConfig::blank();
        cfg.store_id = "  AABBCCDDEEFF00112233445566778899  ".into();
        cfg.normalize();
        assert_eq!(cfg.store_id, "aabbccdd-eeff-0011-2233-445566778899");
    }

    #[test]
    fn rejects_invalid_connection_input() {
        let result = test_connection("not a url", "anon", "", false);
        assert!(!result.ok);
        let result = test_connection("https://example.supabase.co", "sb_secret_x", "", false);
        assert!(!result.ok);
    }

    #[test]
    fn sheets_mode_is_online_and_normalizes_url() {
        let mut cfg = DatabaseConfig::blank();
        cfg.mode = "sheets".into();
        cfg.sheets_url = "  https://script.google.com/macros/s/ABC/exec/  ".into();
        cfg.sheets_token = "  rahasia  ".into();
        cfg.normalize();
        assert_eq!(cfg.mode, "sheets");
        assert!(cfg.is_online());
        assert!(cfg.is_sheets());
        assert_eq!(
            cfg.sheets_url,
            "https://script.google.com/macros/s/ABC/exec"
        );
        assert_eq!(cfg.sheets_token, "rahasia");
    }

    #[test]
    fn sheets_url_requires_exec_deployment() {
        assert!(validate_sheets_url("https://script.google.com/macros/s/ABC/exec").is_ok());
        assert!(validate_sheets_url("https://script.google.com/macros/s/ABC/dev").is_err());
        assert!(validate_sheets_url("http://script.google.com/macros/s/ABC/exec").is_err());
        assert!(validate_sheets_url("not a url").is_err());
        let result = test_sheets_connection(
            "https://script.google.com/macros/s/ABC/exec",
            " ",
            "",
            false,
        );
        assert!(!result.ok);
        assert!(result.message.contains("Token"));
    }
}
