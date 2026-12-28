use crate::auth::{ALL, AppState, AuthUser, MANAGERS, Role, require_role};
use crate::printer::{self, Receipt, ReceiptItem};
use crate::settings;
use crate::stock;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

/// Batas masukan keranjang agar perkalian dan penjumlahan nominal tidak pernah
/// meluap, sama dengan batas draft transaksi.
const MAX_ITEMS: usize = 500;
const MAX_QTY: i64 = 1_000_000;
const MAX_PRICE: i64 = 1_000_000_000;
const MAX_NAME_CHARS: usize = 160;
const MAX_CODE_CHARS: usize = 80;

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sales (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            invoice TEXT NOT NULL UNIQUE,
            cashier_id INTEGER NOT NULL,
            cashier_name TEXT NOT NULL,
            customer_id INTEGER,
            subtotal INTEGER NOT NULL CHECK (subtotal >= 0),
            discount INTEGER NOT NULL DEFAULT 0 CHECK (discount >= 0),
            total INTEGER NOT NULL CHECK (total >= 0),
            paid INTEGER NOT NULL,
            change INTEGER NOT NULL,
            method TEXT NOT NULL DEFAULT 'tunai' CHECK (method IN ('tunai', 'transfer', 'qris')),
            payment_method TEXT NOT NULL DEFAULT 'tunai',
            price_type TEXT NOT NULL DEFAULT 'normal',
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE TABLE IF NOT EXISTS sale_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            sale_id INTEGER NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
            product_id INTEGER NOT NULL,
            code TEXT NOT NULL,
            name TEXT NOT NULL,
            price INTEGER NOT NULL,
            qty INTEGER NOT NULL CHECK (qty > 0),
            line_total INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_sales_created ON sales(created_at);
        CREATE INDEX IF NOT EXISTS idx_sales_customer ON sales(customer_id);
        CREATE INDEX IF NOT EXISTS idx_sales_cashier ON sales(cashier_id);
        CREATE INDEX IF NOT EXISTS idx_sale_items_sale ON sale_items(sale_id);
        CREATE TABLE IF NOT EXISTS sale_drafts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cashier_id INTEGER NOT NULL,
            cashier_name TEXT NOT NULL,
            title TEXT NOT NULL,
            discount INTEGER NOT NULL DEFAULT 0 CHECK (discount >= 0),
            items_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE INDEX IF NOT EXISTS idx_sale_drafts_updated ON sale_drafts(updated_at DESC);",
    )?;
    let migrations: [(&str, &str); 4] = [
        (
            "price_type",
            "ALTER TABLE sales ADD COLUMN price_type TEXT NOT NULL DEFAULT 'normal'",
        ),
        (
            "payment_method",
            "ALTER TABLE sales ADD COLUMN payment_method TEXT NOT NULL DEFAULT 'tunai'",
        ),
        (
            "customer_id",
            "ALTER TABLE sales ADD COLUMN customer_id INTEGER",
        ),
        (
            "discount",
            "ALTER TABLE sales ADD COLUMN discount INTEGER NOT NULL DEFAULT 0",
        ),
    ];
    for (column, ddl) in migrations {
        crate::products::ensure_column(conn, "sales", column, ddl)?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CartLine {
    #[serde(default)]
    pub product_id: Option<i64>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub price: Option<i64>,
    pub qty: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutInput {
    pub items: Vec<CartLine>,
    #[serde(default)]
    pub discount: i64,
    #[serde(default)]
    pub paid: i64,
    pub method: String,
    #[serde(default)]
    pub customer_id: Option<i64>,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftItem {
    #[serde(default)]
    pub product_id: Option<i64>,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub name: String,
    pub price: i64,
    pub qty: i64,
    #[serde(default)]
    pub stock: i64,
    #[serde(default)]
    pub reseller: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDraftInput {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub discount: i64,
    pub items: Vec<DraftItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleDraft {
    pub id: i64,
    pub title: String,
    pub cashier_name: String,
    pub discount: i64,
    pub subtotal: i64,
    pub total: i64,
    pub item_count: i64,
    pub items: Vec<DraftItem>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItem {
    pub product_id: i64,
    pub code: String,
    pub name: String,
    pub price: i64,
    pub qty: i64,
    pub line_total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sale {
    pub id: i64,
    pub invoice: String,
    pub cashier_name: String,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub subtotal: i64,
    pub discount: i64,
    pub total: i64,
    pub paid: i64,
    pub change: i64,
    pub method: String,
    pub price_type: String,
    pub note: String,
    pub created_at: String,
    pub items: Vec<SaleItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleSummary {
    pub id: i64,
    pub invoice: String,
    pub cashier_name: String,
    pub customer_name: Option<String>,
    pub total: i64,
    pub method: String,
    pub price_type: String,
    pub created_at: String,
    pub item_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodaySummary {
    pub count: i64,
    pub total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LowStockItem {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub stock: i64,
    pub min_stock: i64,
    pub category_name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopProduct {
    pub name: String,
    pub qty: i64,
    pub revenue: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyPoint {
    pub date: String,
    pub revenue: i64,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardStats {
    pub today_revenue: i64,
    pub today_count: i64,
    pub month_revenue: i64,
    pub month_count: i64,
    pub total_revenue: i64,
    pub total_transactions: i64,
    pub product_count: i64,
    pub category_count: i64,
    pub customer_count: i64,
    pub low_stock: Vec<LowStockItem>,
    pub top_products: Vec<TopProduct>,
    pub recent: Vec<SaleSummary>,
    pub daily: Vec<DailyPoint>,
}

fn method_label(method: &str) -> &str {
    match method {
        "transfer" => "Transfer",
        "qris" => "QRIS",
        "kartu" => "Kartu",
        "utang" => "Utang",
        _ => "Tunai",
    }
}

fn row_to_sale(row: &Row) -> rusqlite::Result<Sale> {
    Ok(Sale {
        id: row.get(0)?,
        invoice: row.get(1)?,
        cashier_name: row.get(2)?,
        customer_id: row.get(3)?,
        customer_name: row.get(4)?,
        customer_phone: row.get(5)?,
        subtotal: row.get(6)?,
        discount: row.get(7)?,
        total: row.get(8)?,
        paid: row.get(9)?,
        change: row.get(10)?,
        method: row.get(11)?,
        price_type: row.get(12)?,
        note: row.get(13)?,
        created_at: row.get(14)?,
        items: Vec::new(),
    })
}

fn get_sale(conn: &Connection, id: i64) -> Result<Sale, String> {
    let mut sale = conn
        .query_row(
            "SELECT s.id, s.invoice, s.cashier_name, s.customer_id, c.name, c.phone,
                    s.subtotal, s.discount, s.total, s.paid, s.change, s.payment_method,
                    s.price_type, s.note, s.created_at
             FROM sales s LEFT JOIN customers c ON c.id = s.customer_id
             WHERE s.id = ?1",
            params![id],
            row_to_sale,
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Transaksi tidak ditemukan.".to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT product_id, code, name, price, qty, line_total FROM sale_items
             WHERE sale_id = ?1 ORDER BY id",
        )
        .map_err(|e| e.to_string())?;
    sale.items = stmt
        .query_map(params![id], |r| {
            Ok(SaleItem {
                product_id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                price: r.get(3)?,
                qty: r.get(4)?,
                line_total: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(sale)
}

struct PendingItem {
    product_id: i64,
    code: String,
    name: String,
    price: i64,
    qty: i64,
    line_total: i64,
}

#[cfg_attr(not(test), allow(dead_code))]
fn create_sale(
    conn: &mut Connection,
    user: &AuthUser,
    input: CheckoutInput,
) -> Result<Sale, String> {
    create_sale_with_device(conn, user, input, "")
}

struct SaleRow<'a> {
    cashier_id: i64,
    cashier_name: &'a str,
    customer_id: Option<i64>,
    subtotal: i64,
    discount: i64,
    total: i64,
    paid: i64,
    change: i64,
    method: &'a str,
    payment_method: &'a str,
    price_type: &'a str,
    note: &'a str,
}

/// Menyimpan baris penjualan dengan nomor invoice hasil `next_invoice`.
///
/// Bila nomor sudah dipakai transaksi lain yang menyimpan hampir bersamaan,
/// nomor dibuat ulang lalu insert dicoba lagi lewat `retry_unique_number`.
fn insert_sale_row<F>(
    tx: &Transaction,
    next_invoice: F,
    row: &SaleRow<'_>,
) -> Result<(String, i64), String>
where
    F: FnMut() -> Result<String, String>,
{
    crate::database::retry_unique_number(
        next_invoice,
        |invoice| {
            tx.execute(
                "INSERT INTO sales (invoice, cashier_id, cashier_name, customer_id, subtotal, discount,
                total, paid, change, method, payment_method, price_type, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    invoice,
                    row.cashier_id,
                    row.cashier_name,
                    row.customer_id,
                    row.subtotal,
                    row.discount,
                    row.total,
                    row.paid,
                    row.change,
                    row.method,
                    row.payment_method,
                    row.price_type,
                    row.note
                ],
            )
            .map(|_| tx.last_insert_rowid())
        },
        "Nomor invoice bentrok dengan penyimpanan lain",
    )
}

fn create_sale_with_device(
    conn: &mut Connection,
    user: &AuthUser,
    input: CheckoutInput,
    device_code: &str,
) -> Result<Sale, String> {
    if input.items.is_empty() {
        return Err("Keranjang masih kosong.".into());
    }
    if input.items.len() > MAX_ITEMS {
        return Err(format!("Keranjang maksimal berisi {MAX_ITEMS} baris item."));
    }
    let method = input.method.trim().to_lowercase();
    if !matches!(
        method.as_str(),
        "tunai" | "qris" | "transfer" | "kartu" | "utang"
    ) {
        return Err("Metode pembayaran tidak dikenal.".into());
    }
    if method == "utang" && input.customer_id.is_none() {
        return Err("Pelanggan wajib dipilih untuk transaksi utang.".into());
    }
    if input.discount < 0 {
        return Err("Diskon tidak boleh negatif.".into());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;

    if let Some(customer_id) = input.customer_id {
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM customers WHERE id = ?1)",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if !exists {
            return Err("Pelanggan tidak ditemukan.".into());
        }
    }

    let mut pending: Vec<PendingItem> = Vec::new();
    let mut used_reseller = false;

    for line in &input.items {
        if line.qty <= 0 {
            return Err("Jumlah item harus lebih dari nol.".into());
        }
        if line.qty > MAX_QTY {
            return Err("Jumlah item terlalu besar.".into());
        }
        match line.product_id {
            Some(product_id) => {
                let row: Option<(String, String, i64, Option<i64>, i64, i64)> = tx
                    .query_row(
                        "SELECT code, name, sell_price, reseller_price, stock, active
                         FROM products WHERE id = ?1",
                        params![product_id],
                        |r| {
                            Ok((
                                r.get(0)?,
                                r.get(1)?,
                                r.get(2)?,
                                r.get(3)?,
                                r.get(4)?,
                                r.get(5)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(|e| e.to_string())?;
                let (code, name, sell_price, reseller_price, stock, active) =
                    row.ok_or_else(|| "Produk tidak ditemukan.".to_string())?;
                if active == 0 {
                    return Err(format!("Produk {name} sedang nonaktif."));
                }
                let normal = sell_price;
                let reseller = reseller_price.unwrap_or(-1);
                let price = line.price.unwrap_or(normal);
                if price != normal && price != reseller {
                    return Err(format!(
                        "Harga {name} tidak valid. Normal: {normal}, reseller: {}",
                        if reseller >= 0 {
                            reseller.to_string()
                        } else {
                            "tidak ada".into()
                        }
                    ));
                }
                if price <= 0 {
                    return Err(format!("Harga jual {name} belum diisi."));
                }
                if reseller >= 0 && price == reseller && price != normal {
                    used_reseller = true;
                }
                if pending.iter().any(|p| p.product_id == product_id) {
                    return Err("Produk yang sama tidak boleh muncul lebih dari sekali.".into());
                }
                if stock < line.qty {
                    return Err(format!("Stok {name} tidak cukup (tersisa {stock})."));
                }
                let line_total = price
                    .checked_mul(line.qty)
                    .ok_or_else(|| "Total item terlalu besar.".to_string())?;
                pending.push(PendingItem {
                    product_id,
                    code,
                    name,
                    price,
                    qty: line.qty,
                    line_total,
                });
            }
            None => {
                let name = line.name.clone().unwrap_or_default().trim().to_string();
                if name.is_empty() {
                    return Err("Nama item manual wajib diisi.".into());
                }
                if name.chars().count() > MAX_NAME_CHARS {
                    return Err("Nama item terlalu panjang.".into());
                }
                let price = line.price.unwrap_or(0);
                if price <= 0 {
                    return Err("Harga item manual harus lebih dari nol.".into());
                }
                if price > MAX_PRICE {
                    return Err("Harga item manual terlalu besar.".into());
                }
                let code = line.code.clone().unwrap_or_default().trim().to_string();
                if code.chars().count() > MAX_CODE_CHARS {
                    return Err("Kode item terlalu panjang.".into());
                }
                let line_total = price
                    .checked_mul(line.qty)
                    .ok_or_else(|| "Total item terlalu besar.".to_string())?;
                pending.push(PendingItem {
                    product_id: 0,
                    code: if code.is_empty() { "-".into() } else { code },
                    name,
                    price,
                    qty: line.qty,
                    line_total,
                });
            }
        }
    }

    let subtotal = pending.iter().try_fold(0i64, |sum, item| {
        sum.checked_add(item.line_total)
            .ok_or_else(|| "Total transaksi terlalu besar.".to_string())
    })?;
    if input.discount > subtotal {
        return Err("Diskon melebihi subtotal.".into());
    }
    let total = subtotal - input.discount;
    let paid = if method == "utang" {
        input.paid.max(0).min(total)
    } else {
        input.paid
    };
    if method != "utang" && paid < total {
        return Err("Uang yang dibayarkan kurang dari total.".into());
    }
    if method == "utang" && total - paid <= 0 {
        return Err("Sisa tagihan utang harus lebih dari nol. Gunakan metode pembayaran lain bila transaksi sudah lunas.".into());
    }
    let change = if method == "utang" { 0 } else { paid - total };

    let (day, start): (String, i64) = tx
        .query_row(
            "SELECT strftime('%Y%m%d', 'now', 'localtime'), COUNT(*) + 1
             FROM sales
             WHERE created_at >= date('now', 'localtime')
               AND created_at < date('now', 'localtime', '+1 day')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    // Pakai nomor urut pertama yang belum terpakai. COUNT(*) + 1 saja bisa
    // menghasilkan invoice yang sudah ada (mis. setelah riwayat direset atau
    // saat event perangkat lain tiba), padahal kolom invoice bersifat UNIQUE.
    let mut seq = start;
    let next_invoice = || -> Result<String, String> {
        loop {
            let candidate = if device_code.is_empty() {
                format!("INV-{day}-{seq:04}")
            } else {
                format!("INV-{day}-{seq:04}-{device_code}")
            };
            let used: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sales WHERE invoice = ?1)",
                    params![candidate],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if !used {
                return Ok(candidate);
            }
            seq += 1;
        }
    };
    let legacy_method = match method.as_str() {
        "transfer" => "transfer",
        "qris" => "qris",
        _ => "tunai",
    };
    let price_type = if used_reseller { "reseller" } else { "normal" };
    let row = SaleRow {
        cashier_id: user.id,
        cashier_name: user.name.as_str(),
        customer_id: input.customer_id,
        subtotal,
        discount: input.discount,
        total,
        paid,
        change,
        method: legacy_method,
        payment_method: method.as_str(),
        price_type,
        note: input.note.trim(),
    };
    let (invoice, sale_id) = insert_sale_row(&tx, next_invoice, &row)?;

    for item in &pending {
        tx.execute(
            "INSERT INTO sale_items (sale_id, product_id, code, name, price, qty, line_total)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                sale_id,
                item.product_id,
                item.code,
                item.name,
                item.price,
                item.qty,
                item.line_total
            ],
        )
        .map_err(|e| e.to_string())?;

        if item.product_id > 0 {
            stock::apply(
                &tx,
                item.product_id,
                -item.qty,
                &format!("Penjualan {invoice}"),
                &user.name,
            )
            .map_err(|err| match err {
                // Sudah divalidasi di atas, jadi kegagalan di sini berarti stok
                // berubah di antara pembacaan dan penulisan.
                stock::StockError::Insufficient { .. } => {
                    format!("Stok {} berubah saat transaksi. Silakan ulangi.", item.name)
                }
                other => other.message(&item.name),
            })?;
        }
    }

    let remaining = total - paid;
    if method == "utang" && remaining > 0 {
        let customer_id = input.customer_id.unwrap();
        tx.execute(
            "INSERT INTO debts (transaction_id, customer_id, amount, paid, status)
             VALUES (?1, ?2, ?3, 0, 'UNPAID')",
            params![sale_id, customer_id, remaining],
        )
        .map_err(|e| e.to_string())?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    get_sale(conn, sale_id)
}
fn row_to_summary(row: &Row) -> rusqlite::Result<SaleSummary> {
    Ok(SaleSummary {
        id: row.get(0)?,
        invoice: row.get(1)?,
        cashier_name: row.get(2)?,
        customer_name: row.get(3)?,
        total: row.get(4)?,
        method: row.get(5)?,
        price_type: row.get(6)?,
        created_at: row.get(7)?,
        item_count: row.get(8)?,
    })
}

fn list_sales_rows(
    conn: &Connection,
    user: &AuthUser,
    search: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
    limit: i64,
) -> Result<Vec<SaleSummary>, String> {
    let mut sql = String::from(
        "SELECT s.id, s.invoice, s.cashier_name, c.name, s.total, s.payment_method,
                s.price_type, s.created_at,
                (SELECT COALESCE(SUM(qty), 0) FROM sale_items i WHERE i.sale_id = s.id)
         FROM sales s LEFT JOIN customers c ON c.id = s.customer_id
         WHERE 1 = 1",
    );
    let mut args: Vec<String> = Vec::new();
    if user.role == Role::Pegawai {
        sql.push_str(&format!(" AND s.cashier_id = {}", user.id));
    }
    if let Some(query) = search.filter(|s| !s.trim().is_empty()) {
        sql.push_str(" AND (s.invoice LIKE ? OR c.name LIKE ? OR s.cashier_name LIKE ?)");
        let pattern = format!("%{}%", query.trim());
        args.push(pattern.clone());
        args.push(pattern.clone());
        args.push(pattern);
    }
    if let Some(from) = from.filter(|s| !s.trim().is_empty()) {
        // Perbandingan rentang mengharapkan teks tanggal baku agar bisa memakai
        // indeks created_at.
        sql.push_str(" AND s.created_at >= ?");
        args.push(crate::reports::clean_date(from)?);
    }
    if let Some(to) = to.filter(|s| !s.trim().is_empty()) {
        sql.push_str(" AND s.created_at < date(?, '+1 day')");
        args.push(crate::reports::clean_date(to)?);
    }
    sql.push_str(&format!(" ORDER BY s.id DESC LIMIT {limit}"));

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let refs: Vec<&dyn rusqlite::ToSql> = args
        .iter()
        .map(|value| value as &dyn rusqlite::ToSql)
        .collect();
    stmt.query_map(refs.as_slice(), row_to_summary)
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn checkout(state: State<AppState>, input: CheckoutInput) -> Result<Sale, String> {
    let user = require_role(&state, ALL)?;
    let device_code = state
        .database
        .lock()
        .map(|cfg| cfg.document_suffix().to_string())
        .unwrap_or_default();
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    create_sale_with_device(&mut conn, &user, input, &device_code)
}

#[tauri::command]
pub fn list_sales(
    state: State<AppState>,
    search: Option<String>,
    from: Option<String>,
    to: Option<String>,
) -> Result<Vec<SaleSummary>, String> {
    let user = require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    list_sales_rows(
        &conn,
        &user,
        search.as_deref(),
        from.as_deref(),
        to.as_deref(),
        200,
    )
}

/// Pegawai hanya boleh membuka transaksi miliknya sendiri; manajer melihat semua.
fn ensure_sale_visible(conn: &Connection, user: &AuthUser, sale_id: i64) -> Result<(), String> {
    if user.role != Role::Pegawai {
        return Ok(());
    }
    let cashier: i64 = conn
        .query_row(
            "SELECT cashier_id FROM sales WHERE id = ?1",
            params![sale_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Transaksi tidak ditemukan.".to_string())?;
    if cashier != user.id {
        return Err("Anda tidak berhak melihat transaksi ini.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn get_sale_detail(state: State<AppState>, id: i64) -> Result<Sale, String> {
    let user = require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    ensure_sale_visible(&conn, &user, id)?;
    get_sale(&conn, id)
}

#[tauri::command]
pub fn today_summary(state: State<AppState>) -> Result<TodaySummary, String> {
    let user = require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let filter = if user.role == Role::Pegawai {
        format!(" AND cashier_id = {}", user.id)
    } else {
        String::new()
    };
    conn.query_row(
        &format!(
            "SELECT COUNT(*), COALESCE(SUM(total), 0) FROM sales
             WHERE created_at >= date('now', 'localtime')
               AND created_at < date('now', 'localtime', '+1 day'){filter}"
        ),
        [],
        |r| {
            Ok(TodaySummary {
                count: r.get(0)?,
                total: r.get(1)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn dashboard_stats(state: State<AppState>) -> Result<DashboardStats, String> {
    let user = require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    load_dashboard_stats(&conn, &user)
}

fn load_dashboard_stats(conn: &Connection, user: &AuthUser) -> Result<DashboardStats, String> {
    let (today_revenue, today_count): (i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(total), 0), COUNT(*) FROM sales
             WHERE created_at >= date('now', 'localtime')
               AND created_at < date('now', 'localtime', '+1 day')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let (month_revenue, month_count): (i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(total), 0), COUNT(*) FROM sales
             WHERE created_at >= date('now', 'localtime', 'start of month')
               AND created_at < date('now', 'localtime', 'start of month', '+1 month')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let (total_revenue, total_transactions): (i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(total), 0), COUNT(*) FROM sales",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let product_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM products WHERE active = 1", [], |r| {
            r.get(0)
        })
        .map_err(|e| e.to_string())?;
    let category_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let customer_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM customers WHERE active = 1", [], |r| {
            r.get(0)
        })
        .map_err(|e| e.to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.code, p.name, p.stock, p.min_stock, c.name
             FROM products p LEFT JOIN categories c ON c.id = p.category_id
             WHERE p.active = 1 AND p.stock <= p.min_stock
             ORDER BY p.stock ASC, p.name COLLATE NOCASE LIMIT 6",
        )
        .map_err(|e| e.to_string())?;
    let low_stock = stmt
        .query_map([], |r| {
            Ok(LowStockItem {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                stock: r.get(3)?,
                min_stock: r.get(4)?,
                category_name: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT name, SUM(qty), SUM(line_total) FROM sale_items
             GROUP BY name ORDER BY SUM(qty) DESC, SUM(line_total) DESC LIMIT 5",
        )
        .map_err(|e| e.to_string())?;
    let top_products = stmt
        .query_map([], |r| {
            Ok(TopProduct {
                name: r.get(0)?,
                qty: r.get(1)?,
                revenue: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let recent = list_sales_rows(conn, user, None, None, None, 6)?;

    let mut daily = Vec::new();
    for offset in (0..7).rev() {
        let shift = format!("-{offset} days");
        let (revenue, count): (i64, i64) = conn
            .query_row(
                "SELECT COALESCE(SUM(total), 0), COUNT(*) FROM sales
                 WHERE created_at >= date('now', 'localtime', ?1)
                   AND created_at < date('now', 'localtime', ?1, '+1 day')",
                params![shift],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        let date: String = conn
            .query_row("SELECT date('now', 'localtime', ?1)", params![shift], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;
        daily.push(DailyPoint {
            date,
            revenue,
            count,
        });
    }

    Ok(DashboardStats {
        today_revenue,
        today_count,
        month_revenue,
        month_count,
        total_revenue,
        total_transactions,
        product_count,
        category_count,
        customer_count,
        low_stock,
        top_products,
        recent,
        daily,
    })
}

fn receipt_for(sale: &Sale, profile: &settings::Settings) -> Receipt {
    Receipt {
        logo: profile.receipt_logo,
        store_name: profile.store_name.clone(),
        store_address: profile.store_address.clone(),
        store_phone: profile.store_phone.clone(),
        footer: profile.receipt_footer.clone(),
        invoice: sale.invoice.clone(),
        date: sale.created_at.clone(),
        cashier: sale.cashier_name.clone(),
        customer: sale.customer_name.clone().unwrap_or_default(),
        method: method_label(&sale.method).to_string(),
        price_type: if sale.price_type == "reseller" {
            "Reseller".to_string()
        } else {
            String::new()
        },
        items: sale
            .items
            .iter()
            .map(|item| ReceiptItem {
                name: item.name.clone(),
                qty: item.qty,
                price: item.price,
                total: item.line_total,
            })
            .collect(),
        subtotal: sale.subtotal,
        discount: sale.discount,
        total: sale.total,
        paid: sale.paid,
        change: sale.change,
        debt: None,
        width: printer::char_width(profile.paper_width),
    }
}

fn default_draft_title(items: &[DraftItem]) -> String {
    let first = items
        .first()
        .map(|item| item.name.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or("Draft transaksi");
    let base: String = first.chars().take(60).collect();
    let extra = items.len().saturating_sub(1);
    if extra > 0 {
        format!("{base} +{extra} item")
    } else {
        base
    }
}

fn normalize_draft(input: &SaveDraftInput) -> Result<(String, i64, String), String> {
    if input.items.is_empty() {
        return Err("Keranjang masih kosong.".into());
    }
    if input.items.len() > 100 {
        return Err("Draft maksimal berisi 100 baris item.".into());
    }
    if input.discount < 0 {
        return Err("Diskon tidak boleh negatif.".into());
    }

    let mut subtotal = 0i64;
    for item in &input.items {
        let name = item.name.trim();
        if name.is_empty() {
            return Err("Nama item wajib diisi.".into());
        }
        if name.chars().count() > 160 {
            return Err("Nama item terlalu panjang.".into());
        }
        if item.code.chars().count() > 80 {
            return Err("Kode item terlalu panjang.".into());
        }
        if item.product_id.is_some_and(|id| id <= 0) {
            return Err("Produk draft tidak valid.".into());
        }
        if item.qty <= 0 || item.qty > 1_000_000 {
            return Err("Jumlah item draft tidak valid.".into());
        }
        if item.price < 0 || item.price > 1_000_000_000 {
            return Err("Harga item draft tidak valid.".into());
        }
        if item.stock < 0 {
            return Err("Stok item draft tidak valid.".into());
        }
        let line_total = item
            .price
            .checked_mul(item.qty)
            .ok_or_else(|| "Total item draft terlalu besar.".to_string())?;
        subtotal = subtotal
            .checked_add(line_total)
            .ok_or_else(|| "Total draft terlalu besar.".to_string())?;
    }

    let title = if input.title.trim().is_empty() {
        default_draft_title(&input.items)
    } else {
        input.title.trim().chars().take(80).collect()
    };
    let discount = input.discount.min(subtotal);
    let items_json = serde_json::to_string(&input.items).map_err(|e| e.to_string())?;
    Ok((title, discount, items_json))
}

fn row_to_draft(row: &Row) -> rusqlite::Result<SaleDraft> {
    let items_json: String = row.get(4)?;
    let items: Vec<DraftItem> = serde_json::from_str(&items_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let discount: i64 = row.get(3)?;
    let subtotal = items.iter().fold(0i64, |total, item| {
        total.saturating_add(item.price.saturating_mul(item.qty))
    });
    Ok(SaleDraft {
        id: row.get(0)?,
        title: row.get(1)?,
        cashier_name: row.get(2)?,
        discount: discount.min(subtotal),
        subtotal,
        total: subtotal.saturating_sub(discount.min(subtotal)),
        item_count: items
            .iter()
            .fold(0i64, |total, item| total.saturating_add(item.qty)),
        items,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn get_draft(conn: &Connection, id: i64) -> Result<SaleDraft, String> {
    conn.query_row(
        "SELECT id, title, cashier_name, discount, items_json, created_at, updated_at
         FROM sale_drafts WHERE id = ?1",
        params![id],
        row_to_draft,
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Draft tidak ditemukan.".to_string())
}

fn save_draft_row(
    conn: &Connection,
    user: &AuthUser,
    input: &SaveDraftInput,
) -> Result<SaleDraft, String> {
    let (title, discount, items_json) = normalize_draft(input)?;
    conn.execute(
        "INSERT INTO sale_drafts (cashier_id, cashier_name, title, discount, items_json)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![user.id, user.name, title, discount, items_json],
    )
    .map_err(|e| e.to_string())?;
    get_draft(conn, conn.last_insert_rowid())
}

fn list_draft_rows(conn: &Connection) -> Result<Vec<SaleDraft>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, cashier_name, discount, items_json, created_at, updated_at
             FROM sale_drafts ORDER BY updated_at DESC, id DESC LIMIT 100",
        )
        .map_err(|e| e.to_string())?;
    stmt.query_map([], row_to_draft)
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

fn delete_draft_row(conn: &Connection, id: i64, user: &AuthUser) -> Result<(), String> {
    // Draft berisi pesanan yang belum dibayar. Kasir hanya boleh menghapus
    // draftnya sendiri; manajer boleh merapikan draft kasir lain.
    if user.role == Role::Pegawai {
        let owner: Option<i64> = conn
            .query_row(
                "SELECT cashier_id FROM sale_drafts WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match owner {
            None => return Err("Draft tidak ditemukan.".into()),
            Some(owner) if owner != user.id => {
                return Err(
                    "Draft ini milik kasir lain sehingga hanya bisa dihapus pemiliknya atau manajer."
                        .into(),
                );
            }
            Some(_) => {}
        }
    }
    let changed = conn
        .execute("DELETE FROM sale_drafts WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("Draft tidak ditemukan.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn save_sale_draft(state: State<AppState>, input: SaveDraftInput) -> Result<SaleDraft, String> {
    let user = require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    save_draft_row(&conn, &user, &input)
}

#[tauri::command]
pub fn list_sale_drafts(state: State<AppState>) -> Result<Vec<SaleDraft>, String> {
    require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    list_draft_rows(&conn)
}

#[tauri::command]
pub fn delete_sale_draft(state: State<AppState>, id: i64) -> Result<(), String> {
    let user = require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    delete_draft_row(&conn, id, &user)
}

#[tauri::command]
pub async fn print_receipt(
    app: AppHandle,
    state: State<'_, AppState>,
    sale_id: i64,
) -> Result<(), String> {
    let user = require_role(&state, ALL)?;
    // Database dikunci hanya saat membaca data, agar tidak tertahan selama mencetak.
    let (profile, bytes) = {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        ensure_sale_visible(&conn, &user, sale_id)?;
        let sale = get_sale(&conn, sale_id)?;
        let profile = settings::load(&conn);
        let receipt = receipt_for(&sale, &profile);
        (profile, printer::render(&receipt))
    };
    printer::print(&app, &profile, &bytes).await.map(|_| ())
}
#[cfg(test)]
mod tests {
    use super::*;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::products::init_schema(&conn).unwrap();
        crate::customers::init_schema(&conn).unwrap();
        crate::debts::init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO products (code, name, sell_price, reseller_price, cost_price, stock, min_stock, active) VALUES
                ('KR-01', 'Kampas Rem', 35000, NULL, 20000, 5, 1, 1),
                ('OL-01', 'Oli Mesin', 55000, 45000, 30000, 2, 1, 1),
                ('PR-01', 'Produk Nonaktif', 10000, NULL, 5000, 5, 1, 0);
             INSERT INTO customers (name, phone) VALUES ('Budi', '0812');",
        )
        .unwrap();
        conn
    }

    fn user() -> AuthUser {
        AuthUser {
            id: 1,
            username: "kasir".into(),
            name: "Budi".into(),
            role: Role::Pegawai,
            active: true,
            avatar: None,
            modules: crate::auth::modules_for(Role::Pegawai),
        }
    }

    fn line(product_id: i64, qty: i64, price: Option<i64>) -> CartLine {
        CartLine {
            product_id: Some(product_id),
            name: None,
            code: None,
            price,
            qty,
        }
    }

    fn manual(name: &str, price: i64, qty: i64) -> CartLine {
        CartLine {
            product_id: None,
            name: Some(name.into()),
            code: None,
            price: Some(price),
            qty,
        }
    }

    fn input(
        items: Vec<CartLine>,
        discount: i64,
        paid: i64,
        method: &str,
        customer_id: Option<i64>,
    ) -> CheckoutInput {
        CheckoutInput {
            items,
            discount,
            paid,
            method: method.into(),
            customer_id,
            note: String::new(),
        }
    }

    fn stock_of(conn: &Connection, code: &str) -> i64 {
        conn.query_row(
            "SELECT stock FROM products WHERE code = ?1",
            params![code],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn checkout_computes_totals_and_reduces_stock() {
        let mut conn = test_conn();
        let sale = create_sale(
            &mut conn,
            &user(),
            input(
                vec![line(1, 2, None), line(2, 1, None)],
                5000,
                150000,
                "tunai",
                None,
            ),
        )
        .unwrap();

        assert_eq!(sale.subtotal, 125_000);
        assert_eq!(sale.total, 120_000);
        assert_eq!(sale.change, 30_000);
        assert_eq!(sale.cashier_name, "Budi");
        assert_eq!(sale.method, "tunai");
        assert!(sale.invoice.starts_with("INV-"));
        assert_eq!(sale.items.len(), 2);
        assert_eq!(stock_of(&conn, "KR-01"), 3);
        assert_eq!(stock_of(&conn, "OL-01"), 1);

        let movement: (i64, String) = conn
            .query_row(
                "SELECT change, note FROM stock_movements WHERE product_id = 1 ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(movement.0, -2);
        assert!(movement.1.contains(&sale.invoice));
    }

    #[test]
    fn reseller_price_must_match_and_marks_sale() {
        let mut conn = test_conn();
        let sale = create_sale(
            &mut conn,
            &user(),
            input(vec![line(2, 1, Some(45_000))], 0, 45_000, "qris", None),
        )
        .unwrap();
        assert_eq!(sale.items[0].price, 45_000);
        assert_eq!(sale.price_type, "reseller");

        let err = create_sale(
            &mut conn,
            &user(),
            input(vec![line(1, 1, Some(1_000))], 0, 1_000, "qris", None),
        )
        .err()
        .unwrap();
        assert!(err.contains("tidak valid"));
    }

    #[test]
    fn manual_item_does_not_change_stock() {
        let mut conn = test_conn();
        let sale = create_sale(
            &mut conn,
            &user(),
            input(
                vec![manual("Jasa Pasang", 20_000, 1)],
                0,
                20_000,
                "tunai",
                None,
            ),
        )
        .unwrap();
        assert_eq!(sale.items[0].product_id, 0);
        assert_eq!(sale.items[0].name, "Jasa Pasang");
        assert_eq!(stock_of(&conn, "KR-01"), 5);
        let movements: i64 = conn
            .query_row("SELECT COUNT(*) FROM stock_movements", [], |r| r.get(0))
            .unwrap();
        assert_eq!(movements, 0);
    }

    #[test]
    fn debt_requires_customer_and_creates_record() {
        let mut conn = test_conn();
        let err = create_sale(
            &mut conn,
            &user(),
            input(vec![line(1, 1, None)], 0, 0, "utang", None),
        )
        .err()
        .unwrap();
        assert!(err.contains("Pelanggan"));

        let sale = create_sale(
            &mut conn,
            &user(),
            input(vec![line(1, 2, None)], 0, 20_000, "utang", Some(1)),
        )
        .unwrap();
        assert_eq!(sale.customer_name.as_deref(), Some("Budi"));
        assert_eq!(sale.total, 70_000);
        let (amount, paid, status): (i64, i64, String) = conn
            .query_row(
                "SELECT amount, paid, status FROM debts WHERE transaction_id = ?1",
                params![sale.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(amount, 50_000);
        assert_eq!(paid, 0);
        assert_eq!(status, "UNPAID");
    }

    #[test]
    fn dashboard_counts_only_rows_inside_the_expected_day() {
        let conn = test_conn();
        conn.execute_batch(
            "INSERT INTO sales (invoice, cashier_id, cashier_name, subtotal, total, paid, change, method, payment_method, created_at) VALUES
                ('INV-TODAY', 1, 'Budi', 2000, 2000, 2000, 0, 'tunai', 'tunai', datetime('now', 'localtime')),
                ('INV-YESTERDAY', 1, 'Budi', 1000, 1000, 1000, 0, 'tunai', 'tunai', datetime('now', 'localtime', '-1 day')),
                ('INV-OLD', 1, 'Budi', 100, 100, 100, 0, 'tunai', 'tunai', '2020-01-01 10:00:00');
             INSERT INTO sale_items (sale_id, product_id, code, name, price, qty, line_total) VALUES
                (1, 1, 'KR-01', 'Kampas Rem', 1000, 2, 2000);",
        )
        .unwrap();

        let admin = AuthUser {
            id: 9,
            username: "admin".into(),
            name: "Admin".into(),
            role: Role::Admin,
            active: true,
            avatar: None,
            modules: crate::auth::modules_for(Role::Admin),
        };
        let stats = load_dashboard_stats(&conn, &admin).unwrap();
        let today: String = conn
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
            .unwrap();
        let yesterday: String = conn
            .query_row("SELECT date('now', 'localtime', '-1 day')", [], |r| {
                r.get(0)
            })
            .unwrap();

        assert_eq!(stats.daily.len(), 7);
        assert_eq!(stats.daily[6].date, today);
        assert_eq!(stats.daily[6].revenue, 2000);
        assert_eq!(stats.daily[6].count, 1);
        assert_eq!(stats.today_revenue, 2000);
        assert_eq!(stats.today_count, 1);
        assert_eq!(stats.daily[5].date, yesterday);
        assert_eq!(stats.daily[5].revenue, 1000);
        assert_eq!(stats.daily[5].count, 1);
        assert_eq!(stats.total_transactions, 3);
        assert_eq!(stats.total_revenue, 3100);
        assert_eq!(stats.recent.len(), 3);
        assert_eq!(stats.top_products[0].name, "Kampas Rem");
        assert_eq!(stats.top_products[0].qty, 2);
    }

    #[test]
    fn debt_requires_a_remaining_amount() {
        let mut conn = test_conn();
        let err = create_sale(
            &mut conn,
            &user(),
            input(vec![line(1, 1, None)], 0, 35_000, "utang", Some(1)),
        )
        .err()
        .unwrap();
        assert!(
            err.contains("Sisa tagihan utang harus lebih dari nol"),
            "pesan: {err}"
        );
        let sales: i64 = conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sales, 0);

        // Uang muka yang lebih besar dari total dijepit ke total, lalu ditolak
        // karena tidak menyisakan utang.
        let err = create_sale(
            &mut conn,
            &user(),
            input(vec![line(1, 1, None)], 0, 40_000, "utang", Some(1)),
        )
        .err()
        .unwrap();
        assert!(
            err.contains("Sisa tagihan utang harus lebih dari nol"),
            "pesan: {err}"
        );
    }

    #[test]
    fn manual_debt_creates_invoice_without_stock_change() {
        let mut conn = test_conn();
        let sale = create_sale(
            &mut conn,
            &user(),
            input(
                vec![manual("Servis bulan lalu", 125_000, 1)],
                0,
                0,
                "utang",
                Some(1),
            ),
        )
        .unwrap();

        assert_eq!(sale.method, "utang");
        assert_eq!(sale.total, 125_000);
        assert_eq!(stock_of(&conn, "KR-01"), 5);
        let movements: i64 = conn
            .query_row("SELECT COUNT(*) FROM stock_movements", [], |r| r.get(0))
            .unwrap();
        assert_eq!(movements, 0);

        let (amount, paid, status): (i64, i64, String) = conn
            .query_row(
                "SELECT amount, paid, status FROM debts WHERE transaction_id = ?1",
                params![sale.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(amount, 125_000);
        assert_eq!(paid, 0);
        assert_eq!(status, "UNPAID");
    }

    fn draft_item(name: &str, price: i64, qty: i64) -> DraftItem {
        DraftItem {
            product_id: None,
            code: "-".into(),
            name: name.into(),
            price,
            qty,
            stock: i64::MAX,
            reseller: false,
        }
    }

    #[test]
    fn draft_can_be_saved_resumed_and_deleted() {
        let conn = test_conn();
        let saved = save_draft_row(
            &conn,
            &user(),
            &SaveDraftInput {
                title: "Servis Beat".into(),
                discount: 5_000,
                items: vec![
                    draft_item("Jasa servis", 50_000, 1),
                    draft_item("Oli mesin", 55_000, 2),
                ],
            },
        )
        .unwrap();

        assert_eq!(saved.title, "Servis Beat");
        assert_eq!(saved.subtotal, 160_000);
        assert_eq!(saved.total, 155_000);
        assert_eq!(saved.item_count, 3);
        assert_eq!(saved.items.len(), 2);

        let drafts = list_draft_rows(&conn).unwrap();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].id, saved.id);
        assert_eq!(drafts[0].discount, 5_000);

        delete_draft_row(&conn, saved.id, &user()).unwrap();
        assert!(list_draft_rows(&conn).unwrap().is_empty());
    }

    #[test]
    fn cashier_cannot_delete_another_cashiers_draft() {
        let conn = test_conn();
        let saved = save_draft_row(
            &conn,
            &user(),
            &SaveDraftInput {
                title: "Servis Beat".into(),
                discount: 0,
                items: vec![draft_item("Jasa servis", 50_000, 1)],
            },
        )
        .unwrap();

        let mut other = user();
        other.id = 99;
        let err = delete_draft_row(&conn, saved.id, &other).unwrap_err();
        assert!(err.contains("kasir lain"), "pesan: {err}");
        assert_eq!(list_draft_rows(&conn).unwrap().len(), 1);

        // Manajer tetap boleh merapikan draft kasir lain.
        let mut manager = user();
        manager.role = Role::Admin;
        delete_draft_row(&conn, saved.id, &manager).unwrap();
        assert!(list_draft_rows(&conn).unwrap().is_empty());
    }

    #[test]
    fn retries_when_invoice_is_taken_by_concurrent_save() {
        let mut conn = test_conn();
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO sales (invoice, cashier_id, cashier_name, subtotal, discount,
                    total, paid, change, method, payment_method)
             VALUES ('INV-20261203-0001', 1, 'Budi', 1000, 0, 1000, 1000, 0, 'tunai', 'tunai')",
            [],
        )
        .unwrap();

        // Percobaan pertama memakai invoice yang baru saja dipakai transaksi
        // lain, percobaan kedua memakai nomor hasil penomoran ulang.
        let row = SaleRow {
            cashier_id: 1,
            cashier_name: "Budi",
            customer_id: None,
            subtotal: 1_000,
            discount: 0,
            total: 1_000,
            paid: 1_000,
            change: 0,
            method: "tunai",
            payment_method: "tunai",
            price_type: "normal",
            note: "",
        };
        let mut numbers = ["INV-20261203-0001", "INV-20261203-0002"].into_iter();
        let (invoice, id) =
            insert_sale_row(&tx, || Ok(numbers.next().unwrap().to_string()), &row).unwrap();
        assert_eq!(invoice, "INV-20261203-0002");
        tx.commit().unwrap();

        let stored: String = conn
            .query_row(
                "SELECT invoice FROM sales WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, "INV-20261203-0002");
    }

    #[test]
    fn invoice_skips_numbers_already_used_today() {
        let mut conn = test_conn();
        let day: String = conn
            .query_row("SELECT strftime('%Y%m%d', 'now', 'localtime')", [], |r| {
                r.get(0)
            })
            .unwrap();
        // Invoice bernomor 0001 sudah terpakai (mis. sisa data setelah reset).
        conn.execute(
            "INSERT INTO sales (invoice, cashier_id, cashier_name, subtotal, discount,
                    total, paid, change, method, payment_method)
             VALUES (?1, 1, 'Budi', 1000, 0, 1000, 1000, 0, 'tunai', 'tunai')",
            params![format!("INV-{day}-0001")],
        )
        .unwrap();

        let sale = create_sale(
            &mut conn,
            &user(),
            input(vec![line(1, 1, None)], 0, 35_000, "tunai", None),
        )
        .unwrap();
        assert_eq!(sale.invoice, format!("INV-{day}-0002"));
    }

    #[test]
    fn draft_title_is_generated_and_discount_is_capped() {
        let conn = test_conn();
        let saved = save_draft_row(
            &conn,
            &user(),
            &SaveDraftInput {
                title: "  ".into(),
                discount: 500_000,
                items: vec![
                    draft_item("Kampas rem", 35_000, 2),
                    draft_item("Jasa pasang", 20_000, 1),
                ],
            },
        )
        .unwrap();

        assert_eq!(saved.title, "Kampas rem +1 item");
        assert_eq!(saved.discount, 90_000);
        assert_eq!(saved.total, 0);
    }

    #[test]
    fn draft_rejects_empty_or_invalid_items() {
        let conn = test_conn();
        let empty = save_draft_row(
            &conn,
            &user(),
            &SaveDraftInput {
                title: String::new(),
                discount: 0,
                items: Vec::new(),
            },
        )
        .err()
        .unwrap();
        assert!(empty.contains("kosong"));

        let invalid = save_draft_row(
            &conn,
            &user(),
            &SaveDraftInput {
                title: String::new(),
                discount: 0,
                items: vec![draft_item("", 10_000, 1)],
            },
        )
        .err()
        .unwrap();
        assert!(invalid.contains("Nama item"));
    }

    #[test]
    fn insufficient_stock_rolls_back_everything() {
        let mut conn = test_conn();
        let err = create_sale(
            &mut conn,
            &user(),
            input(
                vec![line(1, 2, None), line(2, 3, None)],
                0,
                500_000,
                "tunai",
                None,
            ),
        )
        .err()
        .unwrap();
        assert!(err.contains("Oli Mesin"));
        assert_eq!(stock_of(&conn, "KR-01"), 5);
        let sales: i64 = conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sales, 0);
    }

    #[test]
    fn list_sales_filters_by_local_date_range() {
        let conn = test_conn();
        conn.execute_batch(
            "INSERT INTO sales (invoice, cashier_id, cashier_name, subtotal, total, paid, change, method, payment_method, created_at) VALUES
                ('INV-1', 1, 'Budi', 1000, 1000, 1000, 0, 'tunai', 'tunai', '2026-01-01 00:00:00'),
                ('INV-2', 1, 'Budi', 2000, 2000, 2000, 0, 'tunai', 'tunai', '2026-01-02 23:59:59'),
                ('INV-3', 1, 'Budi', 3000, 3000, 3000, 0, 'tunai', 'tunai', '2026-01-03 00:00:00');",
        )
        .unwrap();

        let rows = list_sales_rows(
            &conn,
            &user(),
            None,
            Some("2026-01-01"),
            Some("2026-01-02"),
            200,
        )
        .unwrap();
        assert_eq!(
            rows.iter()
                .map(|row| row.invoice.as_str())
                .collect::<Vec<_>>(),
            vec!["INV-2", "INV-1"]
        );

        let single = list_sales_rows(
            &conn,
            &user(),
            None,
            Some("2026-01-02"),
            Some("2026-01-02"),
            200,
        )
        .unwrap();
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].invoice, "INV-2");

        // Tanggal tidak baku ditolak, bukan diam-diam mengembalikan semua baris.
        assert!(list_sales_rows(&conn, &user(), None, Some("2026-1-1"), None, 200).is_err());
    }

    #[test]
    fn checkout_rejects_unpriced_product_and_invalid_manual_items() {
        let mut conn = test_conn();
        conn.execute(
            "INSERT INTO products (code, name, sell_price, reseller_price, cost_price, stock, min_stock, active)
             VALUES ('GRATIS-01', 'Belum Berharga', 0, NULL, 1000, 5, 1, 1)",
            [],
        )
        .unwrap();

        let err = create_sale(
            &mut conn,
            &user(),
            input(vec![line(4, 1, None)], 0, 0, "tunai", None),
        )
        .err()
        .unwrap();
        assert!(
            err.contains("Harga jual Belum Berharga belum diisi"),
            "pesan: {err}"
        );

        let too_many = create_sale(
            &mut conn,
            &user(),
            input(vec![manual("Jasa", 10_000, 1_000_001)], 0, 0, "tunai", None),
        )
        .err()
        .unwrap();
        assert!(
            too_many.contains("Jumlah item terlalu besar"),
            "pesan: {too_many}"
        );

        let too_expensive = create_sale(
            &mut conn,
            &user(),
            input(vec![manual("Jasa", 1_000_000_001, 1)], 0, 0, "tunai", None),
        )
        .err()
        .unwrap();
        assert!(
            too_expensive.contains("Harga item manual terlalu besar"),
            "pesan: {too_expensive}"
        );

        let long_name = "x".repeat(161);
        let long = create_sale(
            &mut conn,
            &user(),
            input(vec![manual(&long_name, 10_000, 1)], 0, 0, "tunai", None),
        )
        .err()
        .unwrap();
        assert!(long.contains("Nama item terlalu panjang"), "pesan: {long}");

        let sales: i64 = conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sales, 0);
    }

    #[test]
    fn checkout_reports_total_that_cannot_be_calculated() {
        let mut conn = test_conn();
        conn.execute(
            "INSERT INTO products (code, name, sell_price, cost_price, stock, min_stock, active)
             VALUES ('BIG-01', 'Harga Besar', 9000000000000000000, 0, 5, 1, 1)",
            [],
        )
        .unwrap();
        let err = create_sale(
            &mut conn,
            &user(),
            input(vec![line(4, 2, None)], 0, 0, "tunai", None),
        )
        .err()
        .unwrap();
        assert!(err.contains("Total item terlalu besar"), "pesan: {err}");
    }
}
