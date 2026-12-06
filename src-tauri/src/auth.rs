use argon2::{
    password_hash::{PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use argon2::password_hash::PasswordHash;
use rand_core::{OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Admin,
    Pegawai,
}

impl Role {
    fn as_db(self) -> &'static str {
        match self {
            Role::Owner => "owner",
            Role::Admin => "admin",
            Role::Pegawai => "pegawai",
        }
    }

    fn from_db(value: &str) -> Option<Role> {
        match value {
            "owner" => Some(Role::Owner),
            "admin" => Some(Role::Admin),
            "pegawai" => Some(Role::Pegawai),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub name: String,
    pub role: Role,
    pub active: bool,
    /// Foto profil sebagai data URL (JPEG/PNG base64). Kosong berarti inisial.
    pub avatar: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub needs_setup: bool,
    pub requires_sync: bool,
    pub user: Option<AuthUser>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewUser {
    pub name: String,
    pub username: String,
    pub password: String,
    pub role: Role,
}

pub(crate) type SyncWake = Arc<(Mutex<bool>, Condvar)>;

/// Bangunkan thread sinkronisasi agar outbox dikirim tanpa menunggu interval
/// polling. Dipakai oleh trigger SQLite lokal dan notifikasi Realtime.
pub(crate) fn signal_sync(wake: &SyncWake) {
    let (lock, cvar) = &**wake;
    let mut pending = match lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if !*pending {
        *pending = true;
        cvar.notify_one();
    }
}

pub struct AppState {
    pub(crate) db: Mutex<Connection>,
    pub(crate) session: Mutex<Option<AuthUser>>,
    pub(crate) database: Mutex<crate::database::DatabaseConfig>,
    pub(crate) sync: Mutex<crate::sync::SyncStatus>,
    pub(crate) sync_lock: Mutex<()>,
    pub(crate) sync_wake: SyncWake,
    pub(crate) config_path: PathBuf,
    token: Mutex<Option<String>>,
    token_file: PathBuf,
}

impl AppState {
    pub(crate) fn wake_sync(&self) {
        signal_sync(&self.sync_wake);
    }
}

impl AppState {
    pub fn open(app: &AppHandle) -> Result<AppState, Box<dyn std::error::Error>> {
        let dir = app.path().app_data_dir()?;
        std::fs::create_dir_all(&dir)?;
        let mut conn = Connection::open(dir.join("rizkimotor.db"))?;
        // WAL + synchronous=NORMAL: pada Android (flash storage) ini mengurangi
        // jumlah penulisan fsync secara drastis sehingga transaksi penjualan lebih
        // cepat DAN tetap tahan terhadap proses yang dihentikan mendadak.
        // busy_timeout mencegah error "database is locked" saat thread sinkron
        // dan command UI mengakses DB bersamaan.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        init_schema(&conn)?;
        crate::products::init_schema(&conn)?;
        crate::settings::init_schema(&conn)?;
        crate::customers::init_schema(&conn)?;
        crate::debts::init_schema(&conn)?;
        crate::sales::init_schema(&conn)?;
        crate::purchases::init_schema(&conn)?;
        let has_users: bool =
            conn.query_row("SELECT EXISTS(SELECT 1 FROM users)", [], |row| row.get(0))?;
        let config_path = dir.join("database.json");
        let config = crate::database::load_or_create(&config_path, has_users)?;
        crate::sync::init_schema(&conn)?;
        crate::sync::prepare(&conn, &config).map_err(std::io::Error::other)?;
        // Jika aplikasi berhenti sebelum snapshot pertama selesai, ulangi snapshot
        // sebelum thread sinkronisasi mengirim outbox secara bertahap.
        if config.is_online() {
            crate::sync::seed_snapshot(&mut conn, &config).map_err(std::io::Error::other)?;
        }
        let mut sync_status = crate::sync::SyncStatus::default();
        if config.is_online() {
            // Mode online belum tentu sudah menyelesaikan putaran pertama.
            sync_status.state = "idle".into();
        }
        let sync_wake: SyncWake = Arc::new((Mutex::new(false), Condvar::new()));
        let hook_wake = sync_wake.clone();
        conn.update_hook(Some(
            move |action: rusqlite::hooks::Action, _db: &str, table: &str, _rowid: i64| {
                // Trigger lokal menulis ke sync_outbox. Segera bangunkan pengirim
                // agar perubahan lokal tidak menunggu jendela polling 4 detik.
                if table == "sync_outbox"
                    && matches!(
                        action,
                        rusqlite::hooks::Action::SQLITE_INSERT
                            | rusqlite::hooks::Action::SQLITE_UPDATE
                    )
                {
                    signal_sync(&hook_wake);
                }
            },
        ))?;
        Ok(AppState {
            db: Mutex::new(conn),
            session: Mutex::new(None),
            database: Mutex::new(config),
            sync: Mutex::new(sync_status),
            sync_lock: Mutex::new(()),
            sync_wake,
            config_path,
            token: Mutex::new(None),
            token_file: dir.join("session.token"),
        })
    }
}

/// Membuat tabel dasar dan menambah kolom baru pada database lama.
pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL UNIQUE COLLATE NOCASE,
            name TEXT NOT NULL,
            password_hash TEXT NOT NULL,
            role TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'pegawai')),
            active INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE TABLE IF NOT EXISTS sessions (
            token TEXT PRIMARY KEY,
            user_id INTEGER NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );",
    )?;
    let has_avatar = conn
        .prepare("PRAGMA table_info(users)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(Result::ok)
        .any(|column| column == "avatar");
    if !has_avatar {
        conn.execute("ALTER TABLE users ADD COLUMN avatar TEXT", [])?;
    }
    Ok(())
}

fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Gagal menyimpan password: {e}"))
}

fn verify_password(password: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

fn validate_input(name: &str, username: &str, password: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Nama wajib diisi.".into());
    }
    let username_ok = (3..=32).contains(&username.len())
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    if !username_ok {
        return Err("Username 3-32 karakter, hanya huruf, angka, titik, atau underscore.".into());
    }
    if password.chars().count() < 6 {
        return Err("Password minimal 6 karakter.".into());
    }
    Ok(())
}

fn row_to_user(row: &rusqlite::Row) -> rusqlite::Result<AuthUser> {
    let role: String = row.get(3)?;
    Ok(AuthUser {
        id: row.get(0)?,
        username: row.get(1)?,
        name: row.get(2)?,
        role: Role::from_db(&role).unwrap_or(Role::Pegawai),
        active: row.get::<_, i64>(4)? != 0,
        avatar: row.get(5)?,
    })
}

fn insert_user(conn: &Connection, input: &NewUser) -> Result<AuthUser, String> {
    validate_input(&input.name, &input.username, &input.password)?;
    let username = input.username.trim();
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE username = ?1)",
            params![username],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists {
        return Err("Username sudah dipakai.".into());
    }
    let hash = hash_password(&input.password)?;
    conn.execute(
        "INSERT INTO users (username, name, password_hash, role, active) VALUES (?1, ?2, ?3, ?4, 1)",
        params![username, input.name.trim(), hash, input.role.as_db()],
    )
    .map_err(|e| e.to_string())?;
    Ok(AuthUser {
        id: conn.last_insert_rowid(),
        username: username.to_string(),
        name: input.name.trim().to_string(),
        role: input.role,
        active: true,
        avatar: None,
    })
}

/// Mengembalikan user yang sedang login jika role-nya termasuk `allowed`.
pub(crate) fn require_role(state: &State<AppState>, allowed: &[Role]) -> Result<AuthUser, String> {
    let session = state.session.lock().map_err(|_| "Sesi tidak tersedia.")?;
    match session.as_ref() {
        Some(user) if allowed.contains(&user.role) => Ok(user.clone()),
        Some(_) => Err("Anda tidak memiliki akses ke fitur ini.".into()),
        None => Err("Silakan login terlebih dahulu.".into()),
    }
}

fn require_owner(state: &State<AppState>) -> Result<AuthUser, String> {
    require_role(state, &[Role::Owner]).map_err(|e| {
        if e.starts_with("Anda") {
            "Hanya Owner yang dapat melakukan aksi ini.".into()
        } else {
            e
        }
    })
}

#[tauri::command]
pub fn auth_status(state: State<AppState>) -> Result<AuthStatus, String> {
    let cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let mut session = state.session.lock().map_err(|_| "Sesi tidak tersedia.")?;
    if count > 0
        && session.is_none()
        && let Some(user) = restore_session(&conn, &state)?
    {
        *session = Some(user);
    }
    let initial_sync: bool = if count == 0 && cfg.is_online() {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sync_meta WHERE key = ?1 AND value = '1')",
            params![format!("initial_sync_ok:{}", cfg.store_id)],
            |r| r.get(0),
        )
        .unwrap_or(false)
    } else {
        true
    };
    Ok(AuthStatus {
        needs_setup: count == 0,
        requires_sync: count == 0 && cfg.is_online() && (cfg.joined || !initial_sync),
        user: session.clone(),
    })
}

/// Token acak 32 byte untuk sesi "ingat saya".
fn new_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Membaca token tersimpan dan memulihkan sesi saat aplikasi dibuka.
fn restore_session(conn: &Connection, state: &State<AppState>) -> Result<Option<AuthUser>, String> {
    let token = match std::fs::read_to_string(&state.token_file) {
        Ok(value) => value.trim().to_string(),
        Err(_) => return Ok(None),
    };
    if token.is_empty() {
        return Ok(None);
    }
    let user = conn
        .query_row(
            "SELECT u.id, u.username, u.name, u.role, u.active, u.avatar
             FROM users u JOIN sessions s ON s.user_id = u.id
             WHERE s.token = ?1 AND u.active = 1",
            params![token],
            row_to_user,
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match user {
        Some(user) => {
            *state.token.lock().map_err(|_| "Sesi tidak tersedia.")? = Some(token);
            Ok(Some(user))
        }
        None => {
            let _ = std::fs::remove_file(&state.token_file);
            Ok(None)
        }
    }
}

fn remember_login(state: &State<AppState>, user: &AuthUser) -> Result<(), String> {
    let token = new_token();
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user.id])
        .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO sessions (token, user_id) VALUES (?1, ?2)",
        params![token, user.id],
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(&state.token_file, &token).map_err(|e| e.to_string())?;
    *state.token.lock().map_err(|_| "Sesi tidak tersedia.")? = Some(token);
    Ok(())
}

fn forget_login(state: &State<AppState>) -> Result<(), String> {
    let token = state
        .token
        .lock()
        .map_err(|_| "Sesi tidak tersedia.")?
        .clone();
    {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        if let Some(token) = token {
            conn.execute("DELETE FROM sessions WHERE token = ?1", params![token])
                .map_err(|e| e.to_string())?;
        }
    }
    *state.token.lock().map_err(|_| "Sesi tidak tersedia.")? = None;
    let _ = std::fs::remove_file(&state.token_file);
    Ok(())
}

#[tauri::command]
pub fn setup_owner(
    state: State<AppState>,
    name: String,
    username: String,
    password: String,
) -> Result<AuthUser, String> {
    let cfg = state
        .database
        .lock()
        .map_err(|_| "Konfigurasi database tidak tersedia.")?
        .clone();
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if count > 0 {
        return Err("Setup sudah selesai. Silakan login.".into());
    }
    if cfg.is_online() {
        let initial_sync: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sync_meta WHERE key = ?1 AND value = '1')",
                params![format!("initial_sync_ok:{}", cfg.store_id)],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if cfg.joined || !initial_sync {
            return Err("Tunggu sinkronisasi data toko selesai sebelum membuat akun Owner.".into());
        }
    }
    let user = insert_user(
        &conn,
        &NewUser {
            name,
            username,
            password,
            role: Role::Owner,
        },
    )?;
    *state.session.lock().map_err(|_| "Sesi tidak tersedia.")? = Some(user.clone());
    Ok(user)
}

#[tauri::command]
pub fn login(
    state: State<AppState>,
    username: String,
    password: String,
    remember: Option<bool>,
) -> Result<AuthUser, String> {
    let user = {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        let row = conn
            .query_row(
                "SELECT id, username, name, role, active, avatar, password_hash FROM users WHERE username = ?1",
                params![username.trim()],
                |r| Ok((row_to_user(r)?, r.get::<_, String>(6)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match row {
            Some((user, hash)) if verify_password(&password, &hash) => user,
            _ => return Err("Username atau password salah.".into()),
        }
    };
    if !user.active {
        return Err("Akun ini nonaktif. Hubungi Owner.".into());
    }
    if remember.unwrap_or(false) {
        remember_login(&state, &user)?;
    } else {
        forget_login(&state)?;
    }
    *state.session.lock().map_err(|_| "Sesi tidak tersedia.")? = Some(user.clone());
    Ok(user)
}

/// Menyimpan atau menghapus foto profil pengguna yang sedang login.
#[tauri::command]
pub fn update_my_avatar(state: State<AppState>, avatar: Option<String>) -> Result<AuthUser, String> {
    let me = require_role(&state, &[Role::Owner, Role::Admin, Role::Pegawai])?;
    let avatar = match avatar {
        Some(data) => {
            let data = data.trim().to_string();
            if !data.starts_with("data:image/") {
                return Err("Format foto tidak didukung.".into());
            }
            if data.len() > 900_000 {
                return Err("Ukuran foto terlalu besar.".into());
            }
            Some(data)
        }
        None => None,
    };
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    conn.execute("UPDATE users SET avatar = ?1 WHERE id = ?2", params![avatar, me.id])
        .map_err(|e| e.to_string())?;
    let user = conn
        .query_row(
            "SELECT id, username, name, role, active, avatar FROM users WHERE id = ?1",
            params![me.id],
            row_to_user,
        )
        .map_err(|e| e.to_string())?;
    *state.session.lock().map_err(|_| "Sesi tidak tersedia.")? = Some(user.clone());
    Ok(user)
}

#[tauri::command]
pub fn logout(state: State<AppState>) -> Result<(), String> {
    forget_login(&state)?;
    *state.session.lock().map_err(|_| "Sesi tidak tersedia.")? = None;
    Ok(())
}

#[tauri::command]
pub fn list_users(state: State<AppState>) -> Result<Vec<AuthUser>, String> {
    require_owner(&state)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let mut stmt = conn
        .prepare(
            "SELECT id, username, name, role, active, avatar FROM users ORDER BY role = 'owner' DESC, name",
        )
        .map_err(|e| e.to_string())?;
    let users = stmt
        .query_map([], row_to_user)
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(users)
}

#[tauri::command]
pub fn create_user(state: State<AppState>, input: NewUser) -> Result<AuthUser, String> {
    require_owner(&state)?;
    if input.role == Role::Owner {
        return Err("Akun Owner tidak dapat dibuat dari menu ini.".into());
    }
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    insert_user(&conn, &input)
}

#[tauri::command]
pub fn set_user_active(state: State<AppState>, id: i64, active: bool) -> Result<(), String> {
    let owner = require_owner(&state)?;
    if owner.id == id {
        return Err("Anda tidak dapat menonaktifkan akun sendiri.".into());
    }
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let changed = conn
        .execute(
            "UPDATE users SET active = ?1 WHERE id = ?2 AND role != 'owner'",
            params![active as i64, id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("Pengguna tidak ditemukan.".into());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUser {
    pub name: String,
    pub username: String,
    pub role: Role,
    /// Kosongkan bila password tidak diganti.
    #[serde(default)]
    pub password: String,
}

fn update_user_row(conn: &Connection, id: i64, input: &UpdateUser) -> Result<AuthUser, String> {
    let current = conn
        .query_row(
            "SELECT role FROM users WHERE id = ?1",
            params![id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Pengguna tidak ditemukan.".to_string())?;
    let name = input.name.trim();
    let username = input.username.trim();
    if name.is_empty() || username.is_empty() {
        return Err("Nama dan username wajib diisi.".into());
    }
    if current == "owner" && input.role != Role::Owner {
        return Err("Peran akun Owner tidak dapat diubah.".into());
    }
    if input.role == Role::Owner && current != "owner" {
        return Err("Akun Owner tidak dapat dibuat dari menu ini.".into());
    }
    let replace_password = !input.password.trim().is_empty();
    if replace_password && input.password.chars().count() < 6 {
        return Err("Password minimal 6 karakter.".into());
    }
    let result = if replace_password {
        let hash = hash_password(&input.password)?;
        conn.execute(
            "UPDATE users SET name = ?1, username = ?2, role = ?3, password_hash = ?4 WHERE id = ?5",
            params![name, username, input.role.as_db(), hash, id],
        )
    } else {
        conn.execute(
            "UPDATE users SET name = ?1, username = ?2, role = ?3 WHERE id = ?4",
            params![name, username, input.role.as_db(), id],
        )
    };
    result.map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            "Username sudah dipakai.".to_string()
        } else {
            e.to_string()
        }
    })?;
    conn.query_row(
        "SELECT id, username, name, role, active, avatar FROM users WHERE id = ?1",
        params![id],
        row_to_user,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_user(state: State<AppState>, id: i64, input: UpdateUser) -> Result<AuthUser, String> {
    let me = require_owner(&state)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    if me.id == id && input.role != Role::Owner {
        return Err("Peran akun Anda sendiri tidak dapat diubah.".into());
    }
    update_user_row(&conn, id, &input)
}

#[tauri::command]
pub fn change_my_password(
    state: State<AppState>,
    old_password: String,
    new_password: String,
) -> Result<(), String> {
    let me = require_role(&state, &[Role::Owner, Role::Admin, Role::Pegawai])?;
    if new_password.chars().count() < 6 {
        return Err("Password baru minimal 6 karakter.".into());
    }
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let hash: String = conn
        .query_row(
            "SELECT password_hash FROM users WHERE id = ?1",
            params![me.id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !verify_password(&old_password, &hash) {
        return Err("Password lama tidak sesuai.".into());
    }
    conn.execute(
        "UPDATE users SET password_hash = ?1 WHERE id = ?2",
        params![hash_password(&new_password)?, me.id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    #[test]
    fn keeps_avatar_per_user() {
        let conn = test_db();
        let user = insert_user(&conn, &new_user("kasir1", Role::Pegawai)).unwrap();
        assert!(user.avatar.is_none());
        let photo = "data:image/jpeg;base64,AAAA".to_string();
        conn.execute(
            "UPDATE users SET avatar = ?1 WHERE id = ?2",
            params![photo, user.id],
        )
        .unwrap();
        let stored: Option<String> = conn
            .query_row(
                "SELECT avatar FROM users WHERE id = ?1",
                params![user.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored.as_deref(), Some(photo.as_str()));
    }

    fn new_user(username: &str, role: Role) -> NewUser {
        NewUser {
            name: "Test".into(),
            username: username.into(),
            password: "rahasia123".into(),
            role,
        }
    }

    #[test]
    fn stores_hashed_password_and_verifies_it() {
        let conn = test_db();
        insert_user(&conn, &new_user("owner1", Role::Owner)).unwrap();
        let hash: String = conn
            .query_row("SELECT password_hash FROM users", [], |r| r.get(0))
            .unwrap();
        assert_ne!(hash, "rahasia123");
        assert!(verify_password("rahasia123", &hash));
        assert!(!verify_password("salah", &hash));
    }

    #[test]
    fn rejects_duplicate_username_case_insensitive() {
        let conn = test_db();
        insert_user(&conn, &new_user("kasir", Role::Pegawai)).unwrap();
        let err = insert_user(&conn, &new_user("KASIR", Role::Admin)).unwrap_err();
        assert_eq!(err, "Username sudah dipakai.");
    }

    #[test]
    fn validates_input() {
        assert!(validate_input("", "user1", "rahasia").is_err());
        assert!(validate_input("A", "ab", "rahasia").is_err());
        assert!(validate_input("A", "user name", "rahasia").is_err());
        assert!(validate_input("A", "user1", "12345").is_err());
        assert!(validate_input("A", "user.1_x", "123456").is_ok());
    }

    #[test]
    fn role_roundtrip() {
        for role in [Role::Owner, Role::Admin, Role::Pegawai] {
            assert_eq!(Role::from_db(role.as_db()), Some(role));
        }
        assert_eq!(Role::from_db("kasir"), None);
    }
}
