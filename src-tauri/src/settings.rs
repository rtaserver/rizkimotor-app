use crate::auth::{ALL, AppState, MANAGERS, require_role};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

const KEY: &str = "app";

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS store_profile (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            store_name TEXT NOT NULL DEFAULT 'RIZKI MOTOR',
            store_address TEXT NOT NULL DEFAULT '',
            store_phone TEXT NOT NULL DEFAULT '',
            receipt_footer TEXT NOT NULL DEFAULT 'Terima kasih atas kunjungan Anda'
        );",
    )?;
    migrate_store_profile(conn)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub store_name: String,
    pub store_address: String,
    pub store_phone: String,
    pub receipt_footer: String,
    /// "windows" untuk printer terpasang di Windows, "network" untuk printer IP, "bluetooth" untuk printer Bluetooth (Android).
    pub printer_mode: String,
    pub printer_name: String,
    pub printer_ip: String,
    pub printer_port: u16,
    pub printer_bluetooth_address: String,
    pub printer_bluetooth_name: String,
    /// Lebar kertas dalam milimeter: 58 atau 80.
    pub paper_width: u16,
    pub auto_print: bool,
    /// Cetak logo toko di bagian atas struk.
    pub receipt_logo: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            store_name: "RIZKI MOTOR".into(),
            store_address: String::new(),
            store_phone: String::new(),
            receipt_footer: "Terima kasih atas kunjungan Anda".into(),
            // Cetak langsung lewat spooler hanya ada di Windows. Di macOS,
            // Linux, dan Android bawaan yang masuk akal adalah printer jaringan.
            printer_mode: if cfg!(mobile) || !cfg!(target_os = "windows") {
                "network".into()
            } else {
                "windows".into()
            },
            printer_name: String::new(),
            printer_ip: "192.168.1.100".into(),
            printer_port: 9100,
            printer_bluetooth_address: String::new(),
            printer_bluetooth_name: String::new(),
            paper_width: 58,
            auto_print: true,
            receipt_logo: true,
        }
    }
}

fn has_custom_store_info(settings: &Settings) -> bool {
    let defaults = Settings::default();
    !settings
        .store_name
        .trim()
        .eq_ignore_ascii_case(&defaults.store_name)
        || !settings.store_address.trim().is_empty()
        || !settings.store_phone.trim().is_empty()
        || settings.receipt_footer.trim() != defaults.receipt_footer
}

fn migrate_store_profile(conn: &Connection) -> rusqlite::Result<()> {
    let legacy: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![KEY],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(json) = legacy
        && let Ok(settings) = serde_json::from_str::<Settings>(&json)
        && has_custom_store_info(&settings)
    {
        conn.execute(
            "INSERT OR IGNORE INTO store_profile
             (id, store_name, store_address, store_phone, receipt_footer)
             VALUES (1, ?1, ?2, ?3, ?4)",
            params![
                settings.store_name,
                settings.store_address,
                settings.store_phone,
                settings.receipt_footer
            ],
        )?;
    }
    Ok(())
}

pub fn load(conn: &Connection) -> Settings {
    let mut settings = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![KEY],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
        .unwrap_or_default();
    let profile = conn
        .query_row(
            "SELECT store_name, store_address, store_phone, receipt_footer
             FROM store_profile WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )
        .optional()
        .ok()
        .flatten();
    if let Some((store_name, store_address, store_phone, receipt_footer)) = profile {
        settings.store_name = store_name;
        settings.store_address = store_address;
        settings.store_phone = store_phone;
        settings.receipt_footer = receipt_footer;
    }
    settings
}

fn save(conn: &Connection, settings: &Settings) -> Result<(), String> {
    let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![KEY, json],
    )
    .map_err(|e| e.to_string())?;
    let has_shared_profile: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM store_profile WHERE id = 1)",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if has_shared_profile || has_custom_store_info(settings) {
        conn.execute(
            "INSERT INTO store_profile
             (id, store_name, store_address, store_phone, receipt_footer)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                 store_name = excluded.store_name,
                 store_address = excluded.store_address,
                 store_phone = excluded.store_phone,
                 receipt_footer = excluded.receipt_footer",
            params![
                settings.store_name,
                settings.store_address,
                settings.store_phone,
                settings.receipt_footer
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn validate(settings: &Settings) -> Result<(), String> {
    if settings.store_name.trim().is_empty() {
        return Err("Nama toko wajib diisi.".into());
    }
    if !matches!(
        settings.printer_mode.as_str(),
        "windows" | "network" | "bluetooth"
    ) {
        return Err("Mode printer tidak dikenal.".into());
    }
    if !matches!(settings.paper_width, 58 | 80) {
        return Err("Lebar kertas harus 58 atau 80 mm.".into());
    }
    if settings.printer_mode == "network" {
        if settings.printer_ip.trim().is_empty() {
            return Err("Alamat IP printer wajib diisi.".into());
        }
        if settings.printer_port == 0 {
            return Err("Port printer tidak valid.".into());
        }
    }
    if settings.printer_mode == "windows" && settings.printer_name.trim().is_empty() {
        return Err("Pilih printer Windows terlebih dahulu.".into());
    }
    if settings.printer_mode == "bluetooth" && settings.printer_bluetooth_address.trim().is_empty()
    {
        return Err("Pilih printer Bluetooth terlebih dahulu.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Result<Settings, String> {
    require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    Ok(load(&conn))
}

#[tauri::command]
pub fn save_settings(state: State<AppState>, settings: Settings) -> Result<Settings, String> {
    let mut incoming = settings;
    require_role(&state, MANAGERS)?;
    incoming.store_name = incoming.store_name.trim().to_string();
    incoming.printer_name = incoming.printer_name.trim().to_string();
    incoming.printer_ip = incoming.printer_ip.trim().to_string();
    incoming.printer_bluetooth_address = incoming.printer_bluetooth_address.trim().to_string();
    validate(&incoming)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    save(&conn, &incoming)?;
    Ok(incoming)
}

#[tauri::command]
pub fn list_printers(state: State<AppState>) -> Result<Vec<crate::printer::PrinterInfo>, String> {
    require_role(&state, MANAGERS)?;
    crate::printer::list_printers()
}

#[tauri::command]
pub async fn list_bluetooth_printers(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<crate::bluetooth::BluetoothDevice>, String> {
    require_role(&state, MANAGERS)?;
    crate::bluetooth::paired_devices(&app).await
}

#[tauri::command]
pub async fn test_print(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    require_role(&state, MANAGERS)?;
    let settings = {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        load(&conn)
    };
    let receipt = crate::printer::sample_receipt(&settings);
    let bytes = crate::printer::render(&receipt);
    crate::printer::print(&app, &settings, &bytes).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    fn sync_test_db() -> (Connection, crate::database::DatabaseConfig) {
        let conn = Connection::open_in_memory().unwrap();
        crate::auth::init_schema(&conn).unwrap();
        crate::products::init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();
        crate::customers::init_schema(&conn).unwrap();
        crate::sales::init_schema(&conn).unwrap();
        crate::debts::init_schema(&conn).unwrap();
        crate::purchases::init_schema(&conn).unwrap();
        crate::sync::init_schema(&conn).unwrap();

        let cfg = crate::database::DatabaseConfig {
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
        };
        (conn, cfg)
    }

    #[test]
    fn defaults_when_nothing_saved() {
        let conn = test_db();
        let s = load(&conn);
        assert_eq!(s.store_name, "RIZKI MOTOR");
        assert_eq!(s.paper_width, 58);
    }

    #[test]
    fn settings_roundtrip_and_overwrite() {
        let conn = test_db();
        let s = Settings {
            store_name: "Toko Uji".into(),
            printer_mode: "network".into(),
            printer_ip: "10.0.0.9".into(),
            ..Default::default()
        };
        save(&conn, &s).unwrap();
        let loaded = load(&conn);
        assert_eq!(loaded.store_name, "Toko Uji");
        assert_eq!(loaded.printer_ip, "10.0.0.9");
        save(&conn, &Settings::default()).unwrap();
        assert_eq!(load(&conn).store_name, Settings::default().store_name);
    }

    #[test]
    fn existing_store_info_is_migrated_to_shared_profile() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
        )
        .unwrap();
        let legacy = Settings {
            store_name: "Toko Uji".into(),
            store_address: "Jl. Contoh 1".into(),
            store_phone: "0800000000".into(),
            ..Default::default()
        };
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)",
            params![KEY, serde_json::to_string(&legacy).unwrap()],
        )
        .unwrap();

        init_schema(&conn).unwrap();

        let loaded = load(&conn);
        assert_eq!(loaded.store_name, "Toko Uji");
        assert_eq!(loaded.store_address, "Jl. Contoh 1");
        assert_eq!(loaded.store_phone, "0800000000");
    }

    #[test]
    fn existing_default_store_name_is_not_migrated_as_custom_info() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
        )
        .unwrap();
        let legacy = Settings {
            store_name: "Rizki Motor".into(),
            ..Default::default()
        };
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)",
            params![KEY, serde_json::to_string(&legacy).unwrap()],
        )
        .unwrap();

        init_schema(&conn).unwrap();

        let profile_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM store_profile", [], |row| row.get(0))
            .unwrap();
        assert_eq!(profile_count, 0);
    }

    #[test]
    fn saving_store_information_creates_sync_event() {
        let (conn, cfg) = sync_test_db();
        crate::sync::prepare(&conn, &cfg).unwrap();
        let settings = Settings {
            store_name: "Toko Uji".into(),
            store_address: "Jl. Contoh 1".into(),
            store_phone: "0800000000".into(),
            ..Default::default()
        };

        save(&conn, &settings).unwrap();

        let event: Option<(String, String)> = conn
            .query_row(
                "SELECT entity, payload FROM sync_outbox LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .unwrap();
        let (entity, payload) = event.expect("saving store information should queue a sync event");
        assert_eq!(entity, "store_profile");
        assert!(payload.contains("\"store_name\":\"Toko Uji\""));
        assert!(payload.contains("\"store_address\":\"Jl. Contoh 1\""));
        assert!(payload.contains("\"store_phone\":\"0800000000\""));
    }

    #[test]
    fn saving_default_store_info_does_not_create_sync_event() {
        let (conn, cfg) = sync_test_db();
        crate::sync::prepare(&conn, &cfg).unwrap();

        save(&conn, &Settings::default()).unwrap();

        let profile_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM store_profile", [], |row| row.get(0))
            .unwrap();
        let outbox_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |row| row.get(0))
            .unwrap();
        assert_eq!(profile_count, 0);
        assert_eq!(outbox_count, 0);
    }

    #[test]
    fn validates_input() {
        let mut s = Settings {
            printer_name: "Thermal 58".into(),
            ..Default::default()
        };
        assert!(validate(&s).is_ok());
        s.store_name = "  ".into();
        assert!(validate(&s).is_err());
        s.store_name = "Toko".into();
        s.paper_width = 90;
        assert!(validate(&s).is_err());
        s.paper_width = 80;
        s.printer_mode = "network".into();
        s.printer_ip = String::new();
        assert!(validate(&s).is_err());
    }
}
