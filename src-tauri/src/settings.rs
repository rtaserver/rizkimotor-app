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
        );",
    )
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
            store_name: "Rizki Motor".into(),
            store_address: String::new(),
            store_phone: String::new(),
            receipt_footer: "Terima kasih atas kunjungan Anda".into(),
            printer_mode: if cfg!(mobile) { "network" } else { "windows" }.into(),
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

pub fn load(conn: &Connection) -> Settings {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![KEY],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
    .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
    .unwrap_or_default()
}

fn save(conn: &Connection, settings: &Settings) -> Result<(), String> {
    let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![KEY, json],
    )
    .map_err(|e| e.to_string())?;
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

    #[test]
    fn defaults_when_nothing_saved() {
        let conn = test_db();
        let s = load(&conn);
        assert_eq!(s.store_name, "Rizki Motor");
        assert_eq!(s.paper_width, 58);
    }

    #[test]
    fn settings_roundtrip_and_overwrite() {
        let conn = test_db();
        let s = Settings {
            store_name: "Rizki Motor Cabang 2".into(),
            printer_mode: "network".into(),
            printer_ip: "10.0.0.9".into(),
            ..Default::default()
        };
        save(&conn, &s).unwrap();
        let loaded = load(&conn);
        assert_eq!(loaded.store_name, "Rizki Motor Cabang 2");
        assert_eq!(loaded.printer_ip, "10.0.0.9");
        save(&conn, &Settings::default()).unwrap();
        assert_eq!(load(&conn).store_name, "Rizki Motor");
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
