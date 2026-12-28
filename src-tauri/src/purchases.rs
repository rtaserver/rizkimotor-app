use crate::auth::{AppState, MANAGERS, require_role};
use crate::stock;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use tauri::State;

const MAX_LINES: usize = 500;

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS purchase_orders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            number TEXT NOT NULL UNIQUE,
            supplier_name TEXT NOT NULL DEFAULT '',
            supplier_phone TEXT NOT NULL DEFAULT '',
            supplier_address TEXT NOT NULL DEFAULT '',
            order_date TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ORDERED', 'RECEIVED')),
            total INTEGER NOT NULL DEFAULT 0 CHECK (total >= 0),
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            received_at TEXT
        );
        CREATE TABLE IF NOT EXISTS purchase_order_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            purchase_id INTEGER NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
            product_id INTEGER REFERENCES products(id),
            code TEXT NOT NULL DEFAULT '',
            name TEXT NOT NULL,
            qty INTEGER NOT NULL CHECK (qty > 0),
            cost_price INTEGER NOT NULL DEFAULT 0 CHECK (cost_price >= 0),
            line_total INTEGER NOT NULL CHECK (line_total >= 0)
        );
        CREATE INDEX IF NOT EXISTS idx_purchase_orders_date ON purchase_orders(order_date);
        CREATE INDEX IF NOT EXISTS idx_purchase_order_items_purchase ON purchase_order_items(purchase_id);
        CREATE INDEX IF NOT EXISTS idx_purchase_order_items_product ON purchase_order_items(product_id);",
    )
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseLine {
    pub id: i64,
    pub product_id: Option<i64>,
    pub code: String,
    pub name: String,
    pub qty: i64,
    pub cost_price: i64,
    pub line_total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrder {
    pub id: i64,
    pub number: String,
    pub supplier_name: String,
    pub supplier_phone: String,
    pub supplier_address: String,
    pub order_date: String,
    pub note: String,
    pub status: String,
    pub total: i64,
    pub created_at: String,
    pub updated_at: String,
    pub received_at: Option<String>,
    pub items: Vec<PurchaseLine>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderSummary {
    pub id: i64,
    pub number: String,
    pub supplier_name: String,
    pub order_date: String,
    pub status: String,
    pub total: i64,
    pub created_at: String,
    pub item_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseLineInput {
    #[serde(default)]
    pub product_id: Option<i64>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub code: String,
    pub qty: i64,
    #[serde(default)]
    pub cost_price: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderInput {
    #[serde(default)]
    pub supplier_name: String,
    #[serde(default)]
    pub supplier_phone: String,
    #[serde(default)]
    pub supplier_address: String,
    #[serde(default)]
    pub order_date: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub items: Vec<PurchaseLineInput>,
}

struct PendingLine {
    product_id: Option<i64>,
    code: String,
    name: String,
    qty: i64,
    cost_price: i64,
    line_total: i64,
}

fn normalize_date(conn: &Connection, value: &str) -> Result<String, String> {
    let value = value.trim();
    let date: Option<String> = if value.is_empty() {
        conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
            .map_err(|e| e.to_string())?
    } else {
        conn.query_row("SELECT date(?1)", params![value], |r| r.get(0))
            .map_err(|e| e.to_string())?
    };
    date.filter(|d| !d.is_empty())
        .ok_or_else(|| "Tanggal pesanan tidak valid.".into())
}

fn prepare_line(conn: &Connection, input: PurchaseLineInput) -> Result<PendingLine, String> {
    if input.qty <= 0 {
        return Err("Jumlah barang harus lebih dari nol.".into());
    }
    if input.cost_price.is_some_and(|cost| cost < 0) {
        return Err("Harga estimasi tidak boleh negatif.".into());
    }

    let (product_id, code, name, cost_price) = if let Some(id) = input.product_id {
        let product = conn
            .query_row(
                "SELECT code, name, cost_price, active FROM products WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Produk yang dipilih tidak ditemukan.".to_string())?;
        if product.3 == 0 {
            return Err(format!("Produk {} sedang nonaktif.", product.1));
        }
        (
            Some(id),
            product.0,
            product.1,
            input.cost_price.unwrap_or(product.2),
        )
    } else {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("Nama barang manual wajib diisi.".into());
        }
        (
            None,
            input.code.trim().to_string(),
            name,
            input.cost_price.unwrap_or(0),
        )
    };

    let line_total = input
        .qty
        .checked_mul(cost_price)
        .ok_or_else(|| "Total harga barang terlalu besar.".to_string())?;

    Ok(PendingLine {
        product_id,
        code,
        name,
        qty: input.qty,
        cost_price,
        line_total,
    })
}

fn generate_number(
    conn: &Connection,
    order_date: &str,
    device_code: &str,
) -> Result<String, String> {
    let base = format!("PO-{}-", order_date.replace('-', ""));
    let prefix = if device_code.trim().is_empty() {
        base
    } else {
        format!("{base}{}-", device_code.trim())
    };
    let mut stmt = conn
        .prepare("SELECT number FROM purchase_orders WHERE number LIKE ?1")
        .map_err(|e| e.to_string())?;
    let numbers = stmt
        .query_map(params![format!("{prefix}%")], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut max = 0i64;
    for number in numbers {
        let number = number.map_err(|e| e.to_string())?;
        if let Some(suffix) = number.strip_prefix(&prefix)
            && let Ok(value) = suffix.parse::<i64>()
        {
            max = max.max(value);
        }
    }
    // Pakai nomor urut pertama yang belum terpakai. Nomor hasil sinkron dari
    // perangkat lain bisa saja sudah menempati kandidat berikutnya, sedangkan
    // kolom number bersifat UNIQUE, jadi kandidat diperiksa sebelum dipakai.
    let mut next = max
        .checked_add(1)
        .ok_or_else(|| "Nomor pesanan sudah mencapai batas.".to_string())?;
    loop {
        let candidate = format!("{prefix}{next:04}");
        let used: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM purchase_orders WHERE number = ?1)",
                params![candidate],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if !used {
            return Ok(candidate);
        }
        next = next
            .checked_add(1)
            .ok_or_else(|| "Nomor pesanan sudah mencapai batas.".to_string())?;
    }
}

struct NewOrder<'a> {
    supplier_name: &'a str,
    supplier_phone: &'a str,
    supplier_address: &'a str,
    order_date: &'a str,
    note: &'a str,
    total: i64,
}

/// Menyimpan pesanan baru dengan nomor hasil `next_number`.
///
/// Bila nomor sudah dipakai transaksi lain yang menyimpan hampir bersamaan,
/// nomor dibuat ulang lalu insert dicoba lagi lewat `retry_unique_number`.
/// Kolom `number` adalah satu-satunya batasan unik tabel ini.
fn insert_new_order<F>(
    tx: &Transaction,
    next_number: F,
    order: &NewOrder<'_>,
) -> Result<i64, String>
where
    F: FnMut() -> Result<String, String>,
{
    crate::database::retry_unique_number(
        next_number,
        |number| {
            tx.execute(
                "INSERT INTO purchase_orders
             (number, supplier_name, supplier_phone, supplier_address, order_date, note, total)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    number,
                    order.supplier_name,
                    order.supplier_phone,
                    order.supplier_address,
                    order.order_date,
                    order.note,
                    order.total
                ],
            )
            .map(|_| tx.last_insert_rowid())
        },
        "Nomor pesanan bentrok dengan penyimpanan lain",
    )
    .map(|(_, id)| id)
}

#[cfg(test)]
fn save(
    conn: &mut Connection,
    id: Option<i64>,
    input: PurchaseOrderInput,
) -> Result<PurchaseOrder, String> {
    save_with_suffix(conn, id, input, "")
}

fn save_with_suffix(
    conn: &mut Connection,
    id: Option<i64>,
    input: PurchaseOrderInput,
    device_code: &str,
) -> Result<PurchaseOrder, String> {
    let order_date = normalize_date(conn, &input.order_date)?;
    if input.items.is_empty() {
        return Err("Tambahkan minimal satu barang ke daftar belanja.".into());
    }
    if input.items.len() > MAX_LINES {
        return Err(format!("Maksimal {MAX_LINES} barang per daftar belanja."));
    }

    let mut pending = Vec::with_capacity(input.items.len());
    let mut product_ids = HashSet::new();
    for line in input.items {
        let line = prepare_line(conn, line)?;
        if let Some(product_id) = line.product_id
            && !product_ids.insert(product_id)
        {
            return Err("Produk yang sama tidak boleh ditambahkan dua kali.".into());
        }
        pending.push(line);
    }

    let supplier_name = input.supplier_name.trim().to_string();
    let supplier_phone = input.supplier_phone.trim().to_string();
    let supplier_address = input.supplier_address.trim().to_string();
    let note = input.note.trim().to_string();
    let total = pending.iter().try_fold(0i64, |sum, line| {
        sum.checked_add(line.line_total)
            .ok_or_else(|| "Total harga terlalu besar.".to_string())
    })?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let order_id = if let Some(id) = id {
        let status: Option<String> = tx
            .query_row(
                "SELECT status FROM purchase_orders WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let status = status.ok_or_else(|| "Daftar belanja tidak ditemukan.".to_string())?;
        if status == "RECEIVED" {
            return Err("Daftar belanja yang sudah diterima tidak dapat diubah.".into());
        }
        tx.execute(
            "UPDATE purchase_orders
             SET supplier_name = ?1, supplier_phone = ?2, supplier_address = ?3,
                 order_date = ?4, note = ?5, total = ?6,
                 updated_at = datetime('now', 'localtime')
             WHERE id = ?7",
            params![
                supplier_name,
                supplier_phone,
                supplier_address,
                order_date,
                note,
                total,
                id
            ],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM purchase_order_items WHERE purchase_id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        id
    } else {
        let order = NewOrder {
            supplier_name: &supplier_name,
            supplier_phone: &supplier_phone,
            supplier_address: &supplier_address,
            order_date: &order_date,
            note: &note,
            total,
        };
        insert_new_order(
            &tx,
            || generate_number(&tx, &order_date, device_code),
            &order,
        )?
    };

    for line in pending {
        tx.execute(
            "INSERT INTO purchase_order_items
             (purchase_id, product_id, code, name, qty, cost_price, line_total)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                order_id,
                line.product_id,
                line.code,
                line.name,
                line.qty,
                line.cost_price,
                line.line_total
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;

    get_purchase(conn, order_id)
}

fn load_lines(conn: &Connection, purchase_id: i64) -> Result<Vec<PurchaseLine>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, product_id, code, name, qty, cost_price, line_total
             FROM purchase_order_items WHERE purchase_id = ?1 ORDER BY id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![purchase_id], |row| {
            Ok(PurchaseLine {
                id: row.get(0)?,
                product_id: row.get(1)?,
                code: row.get(2)?,
                name: row.get(3)?,
                qty: row.get(4)?,
                cost_price: row.get(5)?,
                line_total: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

fn get_purchase(conn: &Connection, id: i64) -> Result<PurchaseOrder, String> {
    let mut order = conn
        .query_row(
            "SELECT id, number, supplier_name, supplier_phone, supplier_address,
                    order_date, note, status, total, created_at, updated_at, received_at
             FROM purchase_orders WHERE id = ?1",
            params![id],
            |row| {
                Ok(PurchaseOrder {
                    id: row.get(0)?,
                    number: row.get(1)?,
                    supplier_name: row.get(2)?,
                    supplier_phone: row.get(3)?,
                    supplier_address: row.get(4)?,
                    order_date: row.get(5)?,
                    note: row.get(6)?,
                    status: row.get(7)?,
                    total: row.get(8)?,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                    received_at: row.get(11)?,
                    items: Vec::new(),
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Daftar belanja tidak ditemukan.".to_string())?;
    order.items = load_lines(conn, id)?;
    Ok(order)
}

fn row_to_summary(row: &Row) -> rusqlite::Result<PurchaseOrderSummary> {
    Ok(PurchaseOrderSummary {
        id: row.get(0)?,
        number: row.get(1)?,
        supplier_name: row.get(2)?,
        order_date: row.get(3)?,
        status: row.get(4)?,
        total: row.get(5)?,
        created_at: row.get(6)?,
        item_count: row.get(7)?,
    })
}

fn list(conn: &Connection, search: &str) -> Result<Vec<PurchaseOrderSummary>, String> {
    let search = search.trim();
    let pattern = format!("%{search}%");
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.number, p.supplier_name, p.order_date, p.status, p.total,
                    p.created_at,
                    (SELECT COUNT(*) FROM purchase_order_items i WHERE i.purchase_id = p.id)
             FROM purchase_orders p
             WHERE ?1 = '' OR p.number LIKE ?2 OR p.supplier_name LIKE ?2 OR p.note LIKE ?2
             ORDER BY p.order_date DESC, p.id DESC
             LIMIT 200",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![search, pattern], row_to_summary)
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

fn mark_ordered(conn: &Connection, id: i64) -> Result<PurchaseOrder, String> {
    let status: Option<String> = conn
        .query_row(
            "SELECT status FROM purchase_orders WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let status = status.ok_or_else(|| "Daftar belanja tidak ditemukan.".to_string())?;
    if status == "RECEIVED" {
        return Err("Daftar belanja ini sudah diterima.".into());
    }
    if status == "DRAFT" {
        conn.execute(
            "UPDATE purchase_orders
             SET status = 'ORDERED', updated_at = datetime('now', 'localtime')
             WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
    }
    get_purchase(conn, id)
}

fn receive(conn: &mut Connection, id: i64, user_name: &str) -> Result<PurchaseOrder, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let order: Option<(String, String)> = tx
        .query_row(
            "SELECT number, status FROM purchase_orders WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (number, status) = order.ok_or_else(|| "Daftar belanja tidak ditemukan.".to_string())?;
    if status == "RECEIVED" {
        return Err("Daftar belanja ini sudah diterima.".into());
    }

    let items = load_lines(&tx, id)?;
    for item in items {
        let Some(product_id) = item.product_id else {
            continue;
        };
        stock::apply(
            &tx,
            product_id,
            item.qty,
            &format!("Barang datang dari pesanan {number}"),
            user_name,
        )
        .map_err(|err| err.message(&item.name))?;
    }

    tx.execute(
        "UPDATE purchase_orders
         SET status = 'RECEIVED', received_at = datetime('now', 'localtime'),
             updated_at = datetime('now', 'localtime')
         WHERE id = ?1",
        params![id],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    get_purchase(conn, id)
}

fn remove(conn: &Connection, id: i64) -> Result<(), String> {
    let status: Option<String> = conn
        .query_row(
            "SELECT status FROM purchase_orders WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let status = status.ok_or_else(|| "Daftar belanja tidak ditemukan.".to_string())?;
    if status == "RECEIVED" {
        return Err("Daftar belanja yang sudah diterima tidak dapat dihapus.".into());
    }
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "DELETE FROM purchase_order_items WHERE purchase_id = ?1",
        params![id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM purchase_orders WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn list_purchase_orders(
    state: State<AppState>,
    search: String,
) -> Result<Vec<PurchaseOrderSummary>, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    list(&conn, &search)
}

#[tauri::command]
pub fn get_purchase_order(state: State<AppState>, id: i64) -> Result<PurchaseOrder, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    get_purchase(&conn, id)
}

#[tauri::command]
pub fn save_purchase_order(
    state: State<AppState>,
    id: Option<i64>,
    input: PurchaseOrderInput,
) -> Result<PurchaseOrder, String> {
    require_role(&state, MANAGERS)?;
    let device_code = state
        .database
        .lock()
        .ok()
        .map(|cfg| cfg.document_suffix().to_string())
        .unwrap_or_default();
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    save_with_suffix(&mut conn, id, input, &device_code)
}

#[tauri::command]
pub fn mark_purchase_ordered(state: State<AppState>, id: i64) -> Result<PurchaseOrder, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    mark_ordered(&conn, id)
}

#[tauri::command]
pub fn receive_purchase_order(state: State<AppState>, id: i64) -> Result<PurchaseOrder, String> {
    let user = require_role(&state, MANAGERS)?;
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    receive(&mut conn, id, &user.name)
}

#[tauri::command]
pub fn delete_purchase_order(state: State<AppState>, id: i64) -> Result<(), String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    remove(&conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::products::init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    fn product(conn: &Connection, code: &str, name: &str, cost: i64, stock: i64) -> i64 {
        conn.execute(
            "INSERT INTO products (code, name, cost_price, sell_price, stock, min_stock)
             VALUES (?1, ?2, ?3, ?4, ?5, 2)",
            params![code, name, cost, cost + 5_000, stock],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn product_line(product_id: i64, qty: i64, cost_price: Option<i64>) -> PurchaseLineInput {
        PurchaseLineInput {
            product_id: Some(product_id),
            name: String::new(),
            code: String::new(),
            qty,
            cost_price,
        }
    }

    fn manual_line(name: &str, qty: i64, cost_price: i64) -> PurchaseLineInput {
        PurchaseLineInput {
            product_id: None,
            name: name.into(),
            code: "MANUAL".into(),
            qty,
            cost_price: Some(cost_price),
        }
    }

    fn input(lines: Vec<PurchaseLineInput>) -> PurchaseOrderInput {
        PurchaseOrderInput {
            supplier_name: "CV Sumber Jaya".into(),
            supplier_phone: "0812-3456-7890".into(),
            supplier_address: "Jl. Raya Parts No. 12".into(),
            order_date: "2026-12-03".into(),
            note: "Mohon dikirim pagi.".into(),
            items: lines,
        }
    }

    #[test]
    fn saves_updates_and_searches_orders() {
        let mut conn = setup();
        let product_id = product(&conn, "RM-0001", "Kampas Rem", 20_000, 1);

        let saved = save(
            &mut conn,
            None,
            input(vec![
                product_line(product_id, 3, None),
                manual_line("Oli 1L", 2, 5_000),
            ]),
        )
        .unwrap();
        assert_eq!(saved.total, 70_000);
        assert_eq!(saved.status, "DRAFT");
        assert_eq!(saved.items.len(), 2);
        assert_eq!(saved.items[0].code, "RM-0001");
        assert_eq!(saved.items[0].name, "Kampas Rem");
        assert_eq!(saved.items[0].line_total, 60_000);
        assert_eq!(saved.items[1].product_id, None);
        assert!(saved.items.iter().all(|item| item.id > 0));

        let updated = save(
            &mut conn,
            Some(saved.id),
            input(vec![product_line(product_id, 4, Some(25_000))]),
        )
        .unwrap();
        assert_eq!(updated.id, saved.id);
        assert_eq!(updated.number, saved.number);
        assert_eq!(updated.total, 100_000);
        assert_eq!(updated.items.len(), 1);
        assert_eq!(updated.items[0].cost_price, 25_000);

        let rows = list(&conn, "sumber").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].item_count, 1);
        assert_eq!(rows[0].total, 100_000);
        assert_eq!(list(&conn, "tidak-ada").unwrap().len(), 0);
    }

    #[test]
    fn receives_stock_only_once() {
        let mut conn = setup();
        let product_id = product(&conn, "RM-0001", "Kampas Rem", 20_000, 1);
        let saved = save(
            &mut conn,
            None,
            input(vec![product_line(product_id, 3, None)]),
        )
        .unwrap();
        assert_eq!(mark_ordered(&conn, saved.id).unwrap().status, "ORDERED");

        let received = receive(&mut conn, saved.id, "Owner").unwrap();
        assert_eq!(received.status, "RECEIVED");
        assert!(received.received_at.is_some());
        let stock: i64 = conn
            .query_row(
                "SELECT stock FROM products WHERE id = ?1",
                params![product_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stock, 4);
        let movements: i64 = conn
            .query_row("SELECT COUNT(*) FROM stock_movements", [], |r| r.get(0))
            .unwrap();
        assert_eq!(movements, 1);

        assert!(receive(&mut conn, saved.id, "Owner").is_err());
        let stock: i64 = conn
            .query_row(
                "SELECT stock FROM products WHERE id = ?1",
                params![product_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stock, 4);
        assert!(remove(&conn, saved.id).is_err());
        assert!(
            save(
                &mut conn,
                Some(saved.id),
                input(vec![product_line(product_id, 1, None)])
            )
            .is_err()
        );
    }

    #[test]
    fn deletes_draft_and_validates_lines() {
        let mut conn = setup();
        let product_id = product(&conn, "RM-0001", "Kampas Rem", 20_000, 1);
        let saved = save(
            &mut conn,
            None,
            input(vec![product_line(product_id, 1, None)]),
        )
        .unwrap();
        remove(&conn, saved.id).unwrap();
        assert_eq!(list(&conn, "").unwrap().len(), 0);

        assert!(save(&mut conn, None, input(vec![])).is_err());
        assert!(
            save(
                &mut conn,
                None,
                input(vec![product_line(product_id, 0, None)]),
            )
            .is_err()
        );
        assert!(
            save(
                &mut conn,
                None,
                input(vec![
                    product_line(product_id, 1, None),
                    product_line(product_id, 2, None),
                ]),
            )
            .is_err()
        );
        assert!(save(&mut conn, None, input(vec![manual_line("   ", 1, 1_000)]),).is_err());
    }

    #[test]
    fn numbers_skip_numbers_already_used() {
        let mut conn = setup();
        let product_id = product(&conn, "RM-0001", "Kampas Rem", 20_000, 1);
        // Nomor yang sudah terpakai, mis. sisa data setelah riwayat dihapus
        // atau hasil sinkron dari perangkat lain.
        conn.execute(
            "INSERT INTO purchase_orders (number, order_date) VALUES ('PO-20261203-0001', '2026-12-03')",
            [],
        )
        .unwrap();

        let first = save(
            &mut conn,
            None,
            input(vec![product_line(product_id, 1, None)]),
        )
        .unwrap();
        assert_eq!(first.number, "PO-20261203-0002");

        let second = save(
            &mut conn,
            None,
            input(vec![product_line(product_id, 1, None)]),
        )
        .unwrap();
        assert_eq!(second.number, "PO-20261203-0003");
    }

    #[test]
    fn numbers_with_device_code_do_not_reuse_twin_device_numbers() {
        let mut conn = setup();
        let product_id = product(&conn, "RM-0001", "Kampas Rem", 20_000, 1);
        // Perangkat lain di toko yang sama memakai kode perangkat identik.
        conn.execute(
            "INSERT INTO purchase_orders (number, order_date) VALUES ('PO-20261203-001-0001', '2026-12-03')",
            [],
        )
        .unwrap();

        let saved = save_with_suffix(
            &mut conn,
            None,
            input(vec![product_line(product_id, 1, None)]),
            "001",
        )
        .unwrap();
        assert_eq!(saved.number, "PO-20261203-001-0002");

        let legacy = save(
            &mut conn,
            None,
            input(vec![product_line(product_id, 1, None)]),
        )
        .unwrap();
        assert_eq!(legacy.number, "PO-20261203-0001");
    }

    fn new_order() -> NewOrder<'static> {
        NewOrder {
            supplier_name: "CV Sumber Jaya",
            supplier_phone: "",
            supplier_address: "",
            order_date: "2026-12-03",
            note: "",
            total: 0,
        }
    }

    #[test]
    fn retries_when_number_is_taken_by_concurrent_save() {
        let mut conn = setup();
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO purchase_orders (number, order_date) VALUES ('PO-20261203-0001', '2026-12-03')",
            [],
        )
        .unwrap();

        // Percobaan pertama memakai nomor yang baru saja dipakai transaksi
        // lain, percobaan kedua memakai nomor hasil penomoran ulang.
        let mut numbers = ["PO-20261203-0001", "PO-20261203-0002"].into_iter();
        let id = insert_new_order(
            &tx,
            || Ok(numbers.next().unwrap().to_string()),
            &new_order(),
        )
        .unwrap();
        tx.commit().unwrap();

        let number: String = conn
            .query_row(
                "SELECT number FROM purchase_orders WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(number, "PO-20261203-0002");
    }

    #[test]
    fn reports_clear_error_when_number_keeps_colliding() {
        let mut conn = setup();
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO purchase_orders (number, order_date) VALUES ('PO-20261203-0001', '2026-12-03')",
            [],
        )
        .unwrap();

        let error =
            insert_new_order(&tx, || Ok("PO-20261203-0001".to_string()), &new_order()).unwrap_err();
        assert!(
            error.contains("Coba simpan lagi"),
            "pesan tidak jelas: {error}"
        );
        let rows: i64 = tx
            .query_row("SELECT COUNT(*) FROM purchase_orders", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1);
    }
}
