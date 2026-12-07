use crate::auth::{ALL, AppState, MANAGERS, require_role};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tauri::State;

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS customers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            phone TEXT,
            address TEXT NOT NULL DEFAULT '',
            note TEXT NOT NULL DEFAULT '',
            active INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_customers_phone
            ON customers(phone) WHERE phone IS NOT NULL AND phone != '';
        CREATE INDEX IF NOT EXISTS idx_customers_name ON customers(name);",
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub address: String,
    pub note: String,
    pub active: bool,
    pub total_debt: i64,
    pub unpaid_debt_count: i64,
    pub transaction_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerInput {
    pub name: String,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub note: String,
    #[serde(default = "default_true")]
    pub active: bool,
}

fn default_true() -> bool {
    true
}

/// Ringkasan pelanggan beserta total utang dan jumlah transaksi.
const CUSTOMER_SELECT: &str = "SELECT c.id, c.name, c.phone, c.address, c.note, c.active,
    (SELECT COALESCE(SUM(d.amount - d.paid), 0) FROM debts d
        WHERE d.customer_id = c.id AND d.status != 'PAID'),
    (SELECT COUNT(*) FROM debts d
        WHERE d.customer_id = c.id AND d.status != 'PAID'),
    (SELECT COUNT(*) FROM sales s WHERE s.customer_id = c.id)
    FROM customers c";

fn row_to_customer(row: &rusqlite::Row) -> rusqlite::Result<Customer> {
    Ok(Customer {
        id: row.get(0)?,
        name: row.get(1)?,
        phone: row.get(2)?,
        address: row.get(3)?,
        note: row.get(4)?,
        active: row.get::<_, i64>(5)? != 0,
        total_debt: row.get(6)?,
        unpaid_debt_count: row.get(7)?,
        transaction_count: row.get(8)?,
    })
}

fn get_customer(conn: &Connection, id: i64) -> Result<Customer, String> {
    conn.query_row(
        &format!("{CUSTOMER_SELECT} WHERE c.id = ?1"),
        params![id],
        row_to_customer,
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Pelanggan tidak ditemukan.".to_string())
}

fn clean_phone(phone: Option<String>) -> Option<String> {
    let value = phone.unwrap_or_default();
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn insert_customer(conn: &Connection, input: &CustomerInput) -> Result<Customer, String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("Nama pelanggan wajib diisi.".into());
    }
    let phone = clean_phone(input.phone.clone());
    conn.execute(
        "INSERT INTO customers (name, phone, address, note, active) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            name,
            phone,
            input.address.trim(),
            input.note.trim(),
            input.active as i64
        ],
    )
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            "Nomor telepon sudah dipakai pelanggan lain.".to_string()
        } else {
            e.to_string()
        }
    })?;
    get_customer(conn, conn.last_insert_rowid())
}

fn update_customer_row(
    conn: &Connection,
    id: i64,
    input: &CustomerInput,
) -> Result<Customer, String> {
    get_customer(conn, id)?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err("Nama pelanggan wajib diisi.".into());
    }
    let phone = clean_phone(input.phone.clone());
    conn.execute(
        "UPDATE customers SET name = ?1, phone = ?2, address = ?3, note = ?4, active = ?5,
            updated_at = datetime('now', 'localtime') WHERE id = ?6",
        params![
            name,
            phone,
            input.address.trim(),
            input.note.trim(),
            input.active as i64,
            id
        ],
    )
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            "Nomor telepon sudah dipakai pelanggan lain.".to_string()
        } else {
            e.to_string()
        }
    })?;
    get_customer(conn, id)
}

#[tauri::command]
pub fn list_customers(
    state: State<AppState>,
    search: Option<String>,
) -> Result<Vec<Customer>, String> {
    require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let pattern = format!("%{}%", search.unwrap_or_default().trim());
    let mut stmt = conn
        .prepare(&format!(
            "{CUSTOMER_SELECT} WHERE c.name LIKE ?1 OR COALESCE(c.phone, '') LIKE ?1 ORDER BY c.name COLLATE NOCASE"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![pattern], row_to_customer)
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[tauri::command]
pub fn create_customer(state: State<AppState>, input: CustomerInput) -> Result<Customer, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    insert_customer(&conn, &input)
}

#[tauri::command]
pub fn update_customer(
    state: State<AppState>,
    id: i64,
    input: CustomerInput,
) -> Result<Customer, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    update_customer_row(&conn, id, &input)
}

/// Menonaktifkan pelanggan tanpa menghapus riwayat transaksinya.
#[tauri::command]
pub fn deactivate_customer(state: State<AppState>, id: i64) -> Result<(), String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let unpaid: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM debts WHERE customer_id = ?1 AND status != 'PAID'",
            params![id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if unpaid > 0 {
        return Err("Pelanggan masih memiliki utang yang belum lunas.".into());
    }
    let changed = conn
        .execute(
            "UPDATE customers SET active = 0, updated_at = datetime('now', 'localtime') WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("Pelanggan tidak ditemukan.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debts;

    fn test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        debts::init_schema(&conn).unwrap();
        conn.execute_batch(
            "CREATE TABLE sales (id INTEGER PRIMARY KEY AUTOINCREMENT, customer_id INTEGER);",
        )
        .unwrap();
        conn
    }

    fn input(name: &str, phone: Option<&str>) -> CustomerInput {
        CustomerInput {
            name: name.into(),
            phone: phone.map(str::to_string),
            address: "Jl. Merdeka 1".into(),
            note: String::new(),
            active: true,
        }
    }

    #[test]
    fn creates_and_updates_customer() {
        let conn = test_db();
        let customer = insert_customer(&conn, &input("Budi", Some("08123"))).unwrap();
        assert_eq!(customer.name, "Budi");
        assert_eq!(customer.phone.as_deref(), Some("08123"));

        let mut data = input("Budi Santoso", Some("08123"));
        data.note = "Pelanggan langganan".into();
        let updated = update_customer_row(&conn, customer.id, &data).unwrap();
        assert_eq!(updated.name, "Budi Santoso");
        assert_eq!(updated.note, "Pelanggan langganan");
    }

    #[test]
    fn phone_must_be_unique() {
        let conn = test_db();
        insert_customer(&conn, &input("A", Some("0812"))).unwrap();
        let err = insert_customer(&conn, &input("B", Some("0812")))
            .err()
            .unwrap();
        assert!(err.contains("telepon"));
    }

    #[test]
    fn shows_unpaid_debt_summary() {
        let conn = test_db();
        let _customer = insert_customer(&conn, &input("Siti", None)).unwrap();
        conn.execute_batch(
            "INSERT INTO sales (id, customer_id) VALUES (1, 1);
             INSERT INTO debts (transaction_id, customer_id, amount, paid, status)
                VALUES (1, 1, 100000, 40000, 'PARTIAL');",
        )
        .unwrap();
        let list = {
            let mut stmt = conn
                .prepare(&format!("{CUSTOMER_SELECT} ORDER BY c.id"))
                .unwrap();
            stmt.query_map([], row_to_customer)
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        assert_eq!(list[0].total_debt, 60_000);
        assert_eq!(list[0].unpaid_debt_count, 1);
        assert_eq!(list[0].transaction_count, 1);
    }
}
