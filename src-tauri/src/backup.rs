//! Cadangan database otomatis.
//!
//! `VACUUM INTO` menulis satu berkas SQLite yang konsisten tanpa menghentikan
//! pemakaian database. Aplikasi menyimpan beberapa cadangan terakhir di folder
//! `Cadangan` di samping `rizkimotor.db`, membuat satu cadangan otomatis setiap
//! 24 jam, dan dapat memulihkan data dari salah satunya.

use crate::auth::{AppState, OWNER};
use chrono::{DateTime, Local};
use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags, params};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager, State};

/// Jumlah cadangan terakhir yang disimpan. Cadangan paling lama dihapus.
pub const KEEP: usize = 5;

/// Jeda minimum antara dua cadangan otomatis.
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Awalan nama berkas cadangan. Hanya berkas dengan awalan ini yang dihitung
/// dan boleh dipulihkan.
const PREFIX: &str = "rizkimotor-";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub name: String,
    pub created_at: String,
    pub size_bytes: u64,
}

struct Found {
    entry: BackupEntry,
    modified: SystemTime,
}

fn backup_dir(state: &AppState) -> Result<PathBuf, String> {
    let dir = state
        .config_path
        .parent()
        .ok_or("Folder data aplikasi tidak ditemukan.")?
        .join("Cadangan");
    fs::create_dir_all(&dir).map_err(|e| format!("Folder cadangan tidak dapat dibuat: {e}"))?;
    Ok(dir)
}

fn base_name(stamp: &str, suffix: &str) -> String {
    format!("{PREFIX}{stamp}{suffix}.db")
}

fn stamp_now() -> String {
    Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn created_at(modified: SystemTime) -> String {
    DateTime::<Local>::from(modified).to_rfc3339()
}

/// Nama berkas unik. `VACUUM INTO` menolak menimpa berkas yang sudah ada.
fn unique_path(dir: &Path, stamp: &str, suffix: &str) -> PathBuf {
    let first = dir.join(base_name(stamp, suffix));
    let mut index = 2;
    let mut candidate = first;
    while candidate.exists() {
        candidate = dir.join(base_name(stamp, &format!("{suffix}-{index}")));
        index += 1;
    }
    candidate
}

/// Daftar cadangan, terbaru lebih dahulu.
fn scan(dir: &Path) -> Vec<Found> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<Found> = read
        .filter_map(Result::ok)
        .filter_map(|item| {
            let path = item.path();
            let name = path.file_name()?.to_str()?.to_string();
            if !name.starts_with(PREFIX) || !name.ends_with(".db") {
                return None;
            }
            let meta = item.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            Some(Found {
                entry: BackupEntry {
                    name,
                    created_at: created_at(modified),
                    size_bytes: meta.len(),
                },
                modified,
            })
        })
        .collect();
    found.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| b.entry.name.cmp(&a.entry.name))
    });
    found
}

/// Hapus cadangan lama, hanya sisakan `keep` berkas terbaru.
fn prune(dir: &Path, keep: usize) {
    for found in scan(dir).into_iter().skip(keep) {
        let _ = fs::remove_file(dir.join(&found.entry.name));
    }
}

/// Menulis salinan database saat ini ke folder cadangan.
fn write_backup(conn: &Connection, dir: &Path, suffix: &str) -> Result<BackupEntry, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Folder cadangan tidak dapat dibuat: {e}"))?;
    let target = unique_path(dir, &stamp_now(), suffix);
    let path = target.to_string_lossy().to_string();
    conn.execute("VACUUM INTO ?1", params![path])
        .map_err(|e| format!("Cadangan gagal dibuat: {e}"))?;
    prune(dir, KEEP);
    let meta = fs::metadata(&target).map_err(|e| format!("Cadangan tidak terbaca: {e}"))?;
    Ok(BackupEntry {
        name: target
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
        created_at: created_at(meta.modified().unwrap_or(SystemTime::now())),
        size_bytes: meta.len(),
    })
}

/// Nama berkas yang diminta pengguna harus berada langsung di folder cadangan.
fn backup_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let plain = Path::new(name).file_name().and_then(|part| part.to_str()) == Some(name);
    if !plain || !name.starts_with(PREFIX) || !name.ends_with(".db") {
        return Err("Nama berkas cadangan tidak valid.".into());
    }
    let path = dir.join(name);
    if !path.is_file() {
        return Err("Berkas cadangan tidak ditemukan.".into());
    }
    Ok(path)
}

/// Menyalin isi berkas cadangan ke database yang sedang dipakai aplikasi.
fn restore_from(path: &Path, conn: &mut Connection) -> Result<(), String> {
    let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Cadangan tidak dapat dibuka: {e}"))?;
    let check: String = source
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|e| format!("Cadangan tidak dapat diperiksa: {e}"))?;
    if check != "ok" {
        return Err("Berkas cadangan rusak. Pilih cadangan lain.".into());
    }
    let is_app_database: bool = source
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'users')",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("Cadangan tidak dapat diperiksa: {e}"))?;
    if !is_app_database {
        return Err("Berkas cadangan bukan database RIZKI MOTOR.".into());
    }
    {
        let backup = Backup::new(&source, conn)
            .map_err(|e| format!("Pemulihan tidak dapat dimulai: {e}"))?;
        backup
            .run_to_completion(64, Duration::from_millis(5), None)
            .map_err(|e| format!("Pemulihan gagal: {e}"))?;
    }
    // Salinan penuh mengganti seluruh isi berkas, termasuk mode jurnal.
    crate::database::configure(conn)
        .map_err(|e| format!("Pengaturan database gagal dipasang: {e}"))?;
    Ok(())
}

fn restore(state: &AppState, name: &str) -> Result<(), String> {
    let dir = backup_dir(state)?;
    let path = backup_path(&dir, name)?;
    // Tahan kunci sinkronisasi selama pemulihan agar event dari perangkat lain
    // tidak ditulis di tengah salinan database diganti.
    let _sync_guard = state
        .sync_lock
        .lock()
        .map_err(|_| "Sinkronisasi tidak tersedia.".to_string())?;
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    // Cadangan pengaman: pemulihan bisa dibatalkan dengan berkas ini.
    write_backup(&conn, &dir, "-sebelum-pulih")?;
    restore_from(&path, &mut conn)?;
    drop(conn);
    // Pengguna pada cadangan bisa berbeda dari sesi sekarang.
    state.forget_session();
    Ok(())
}

fn is_due(dir: &Path) -> bool {
    match scan(dir).first() {
        Some(found) => SystemTime::now()
            .duration_since(found.modified)
            .map(|age| age >= INTERVAL)
            .unwrap_or(true),
        None => true,
    }
}

/// Membuat satu cadangan setiap 24 jam selama aplikasi terbuka.
///
/// Cadangan gagal tidak menghentikan aplikasi; percobaan berikutnya berjalan
/// satu jam kemudian.
pub fn start_daily(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            {
                let state = app.state::<AppState>();
                if let Ok(dir) = backup_dir(&state)
                    && is_due(&dir)
                    && let Ok(conn) = state.db.lock()
                {
                    let _ = write_backup(&conn, &dir, "");
                }
            }
            std::thread::sleep(Duration::from_secs(60 * 60));
        }
    });
}

#[tauri::command]
pub fn backup_list(state: State<AppState>) -> Result<Vec<BackupEntry>, String> {
    crate::auth::require_role(&state, OWNER)?;
    let dir = backup_dir(&state)?;
    Ok(scan(&dir).into_iter().map(|found| found.entry).collect())
}

#[tauri::command(async)]
pub fn backup_create(state: State<AppState>) -> Result<BackupEntry, String> {
    crate::auth::require_role(&state, OWNER)?;
    let dir = backup_dir(&state)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    write_backup(&conn, &dir, "")
}

#[tauri::command(async)]
pub fn backup_restore(state: State<AppState>, name: String) -> Result<(), String> {
    crate::auth::require_role(&state, OWNER)?;
    restore(&state, &name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rizkimotor-cadangan-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seed(dir: &Path) -> Connection {
        let conn = crate::database::open(dir.join("rizkimotor.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE users (id INTEGER PRIMARY KEY, username TEXT NOT NULL);
             INSERT INTO users (username) VALUES ('lama');",
        )
        .unwrap();
        conn
    }

    #[test]
    fn backup_writes_readable_copy() {
        let dir = temp_dir();
        let conn = seed(&dir);
        let backups = dir.join("Cadangan");
        let entry = write_backup(&conn, &backups, "").unwrap();
        assert!(entry.name.starts_with(PREFIX));
        assert!(entry.size_bytes > 0);
        let copy = Connection::open(backups.join(&entry.name)).unwrap();
        let name: String = copy
            .query_row("SELECT username FROM users", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "lama");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_keeps_only_the_newest_copies() {
        let dir = temp_dir();
        let conn = seed(&dir);
        let backups = dir.join("Cadangan");
        for _ in 0..KEEP + 2 {
            write_backup(&conn, &backups, "").unwrap();
        }
        assert_eq!(scan(&backups).len(), KEEP);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_brings_back_the_saved_rows() {
        let dir = temp_dir();
        let mut conn = seed(&dir);
        let backups = dir.join("Cadangan");
        write_backup(&conn, &backups, "").unwrap();
        conn.execute("UPDATE users SET username = 'baru'", [])
            .unwrap();
        let name = scan(&backups)[0].entry.name.clone();
        restore_from(&backups.join(&name), &mut conn).unwrap();
        let name: String = conn
            .query_row("SELECT username FROM users", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "lama");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_rejects_files_outside_the_backup_folder() {
        let dir = temp_dir();
        let backups = dir.join("Cadangan");
        fs::create_dir_all(&backups).unwrap();
        assert!(backup_path(&backups, "../rizkimotor.db").is_err());
        assert!(backup_path(&backups, "lain.db").is_err());
        assert!(backup_path(&backups, "rizkimotor-hilang.db").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_rejects_files_that_are_not_app_databases() {
        let dir = temp_dir();
        let mut conn = seed(&dir);
        let backups = dir.join("Cadangan");
        fs::create_dir_all(&backups).unwrap();
        let fake = backups.join("rizkimotor-palsu.db");
        fs::write(&fake, b"bukan database").unwrap();
        let error = restore_from(&fake, &mut conn).unwrap_err();
        assert!(error.contains("tidak dapat") || error.contains("rusak"));
        let _ = fs::remove_dir_all(&dir);
    }
}
