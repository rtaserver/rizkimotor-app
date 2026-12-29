use crate::auth::{ALL, AppState, MANAGERS, require_role};
use crate::stock;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};
use tauri::State;

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE COLLATE NOCASE,
            parent_id INTEGER REFERENCES categories(id)
        );
        CREATE TABLE IF NOT EXISTS products (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            code TEXT NOT NULL UNIQUE COLLATE NOCASE,
            name TEXT NOT NULL,
            second_name TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            image TEXT NOT NULL DEFAULT '',
            category_id INTEGER REFERENCES categories(id),
            cost_price INTEGER NOT NULL DEFAULT 0 CHECK (cost_price >= 0),
            sell_price INTEGER NOT NULL DEFAULT 0 CHECK (sell_price >= 0),
            reseller_price INTEGER CHECK (reseller_price >= 0),
            stock INTEGER NOT NULL DEFAULT 0 CHECK (stock >= 0),
            stock_base INTEGER NOT NULL DEFAULT 0,
            min_stock INTEGER NOT NULL DEFAULT 0 CHECK (min_stock >= 0),
            active INTEGER NOT NULL DEFAULT 1,
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE TABLE IF NOT EXISTS stock_movements (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            product_id INTEGER NOT NULL REFERENCES products(id),
            change INTEGER NOT NULL,
            stock_after INTEGER NOT NULL,
            note TEXT NOT NULL,
            user_name TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE INDEX IF NOT EXISTS idx_products_category ON products(category_id);
        CREATE INDEX IF NOT EXISTS idx_stock_movements_product ON stock_movements(product_id);",
    )?;

    // Migrasi database lama: tambahkan kolom baru bila belum ada.
    ensure_column(
        conn,
        "categories",
        "parent_id",
        "ALTER TABLE categories ADD COLUMN parent_id INTEGER REFERENCES categories(id)",
    )?;
    ensure_column(
        conn,
        "products",
        "reseller_price",
        "ALTER TABLE products ADD COLUMN reseller_price INTEGER",
    )?;
    ensure_column(
        conn,
        "products",
        "description",
        "ALTER TABLE products ADD COLUMN description TEXT NOT NULL DEFAULT ''",
    )?;
    ensure_column(
        conn,
        "products",
        "image",
        "ALTER TABLE products ADD COLUMN image TEXT NOT NULL DEFAULT ''",
    )?;
    ensure_column(
        conn,
        "products",
        "second_name",
        "ALTER TABLE products ADD COLUMN second_name TEXT NOT NULL DEFAULT ''",
    )?;
    ensure_column(
        conn,
        "products",
        "stock_base",
        "ALTER TABLE products ADD COLUMN stock_base INTEGER NOT NULL DEFAULT 0",
    )?;
    Ok(())
}

/// Menambah kolom pada tabel lama tanpa menghapus data yang sudah ada.
pub(crate) fn ensure_column(
    conn: &Connection,
    table: &str,
    column: &str,
    ddl: &str,
) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let columns = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !columns.iter().any(|c| c == column) {
        conn.execute_batch(ddl)?;
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: i64,
    pub name: String,
    /// Kategori induk; `null` berarti kategori utama.
    pub parent_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: i64,
    pub code: String,
    pub name: String,
    /// Nama tambahan untuk pencarian dan tampilan; transaksi tetap memakai nama pertama.
    pub second_name: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub parent_category_name: Option<String>,
    pub description: String,
    /// Data URL (data:image/...) atau path gambar produk; kosong berarti tanpa gambar.
    pub image: String,
    pub cost_price: i64,
    pub sell_price: i64,
    /// Harga khusus reseller; `null` berarti tidak ada harga reseller.
    pub reseller_price: Option<i64>,
    pub stock: i64,
    pub min_stock: i64,
    pub active: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductInput {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub second_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub image: String,
    pub category_id: Option<i64>,
    /// Harga normal dan harga jual normal boleh dikosongkan saat produk baru
    /// dicatat dari daftar belanja, lalu diisi lewat Edit Produk.
    #[serde(default)]
    pub cost_price: Option<i64>,
    #[serde(default)]
    pub sell_price: Option<i64>,
    #[serde(default)]
    pub reseller_price: Option<i64>,
    /// Stok awal, hanya dipakai saat membuat produk baru.
    pub stock: i64,
    pub min_stock: i64,
    pub active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMovement {
    pub id: i64,
    pub change: i64,
    pub stock_after: i64,
    pub note: String,
    pub user_name: String,
    pub created_at: String,
}

const PRODUCT_SELECT: &str =
    "SELECT p.id, p.code, p.name, p.second_name, p.category_id, c.name, pc.name,
    p.description, p.image, p.cost_price, p.sell_price, p.reseller_price, p.stock, p.min_stock,
    p.active
    FROM products p
    LEFT JOIN categories c ON c.id = p.category_id
    LEFT JOIN categories pc ON pc.id = c.parent_id";

fn row_to_product(row: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        code: row.get(1)?,
        name: row.get(2)?,
        second_name: row.get(3)?,
        category_id: row.get(4)?,
        category_name: row.get(5)?,
        parent_category_name: row.get(6)?,
        description: row.get(7)?,
        image: row.get(8)?,
        cost_price: row.get(9)?,
        sell_price: row.get(10)?,
        reseller_price: row.get(11)?,
        stock: row.get(12)?,
        min_stock: row.get(13)?,
        active: row.get::<_, i64>(14)? != 0,
    })
}

fn map_db_error(err: rusqlite::Error, duplicate_msg: &str) -> String {
    if let rusqlite::Error::SqliteFailure(e, _) = &err
        && e.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
    {
        return duplicate_msg.into();
    }
    err.to_string()
}

fn validate(input: &ProductInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err("Nama produk wajib diisi.".into());
    }
    if input.cost_price.is_some_and(|cost| cost < 0)
        || input.sell_price.is_some_and(|price| price < 0)
    {
        return Err("Harga tidak boleh negatif.".into());
    }
    if let Some(reseller) = input.reseller_price
        && reseller < 0
    {
        return Err("Harga reseller tidak boleh negatif.".into());
    }
    if input.stock < 0 || input.min_stock < 0 {
        return Err("Stok tidak boleh negatif.".into());
    }
    Ok(())
}

/// Kategori yang dipilih harus masih ada, agar pengguna mendapat pesan yang
/// jelas alih-alih galat foreign key mentah (mis. setelah event sinkronisasi).
fn validate_category(conn: &Connection, category_id: Option<i64>) -> Result<(), String> {
    let Some(category_id) = category_id else {
        return Ok(());
    };
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1)",
            params![category_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !exists {
        return Err("Kategori yang dipilih tidak ditemukan. Pilih kategori lain.".into());
    }
    Ok(())
}
/// Membuat kode produk berurutan dengan awalan `RM-`, misalnya `RM-0001`.
/// Saat online, kode memakai akhiran kode perangkat agar dua perangkat tidak
/// menghasilkan kode yang sama.
fn generate_product_code(conn: &Connection, device_code: &str) -> Result<String, String> {
    let device_code = device_code.trim();
    let prefix = if device_code.is_empty() {
        "RM-".to_string()
    } else {
        format!("RM-{device_code}-")
    };
    let prefix_upper = prefix.to_ascii_uppercase();
    let mut stmt = conn
        .prepare("SELECT code FROM products WHERE code LIKE 'RM-%'")
        .map_err(|e| e.to_string())?;
    let codes = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut max = 0i64;
    for code in codes {
        let code = code.map_err(|e| e.to_string())?;
        let upper = code.to_ascii_uppercase();
        if let Some(rest) = upper.strip_prefix(&prefix_upper)
            && let Ok(number) = rest.trim().parse::<i64>()
        {
            max = max.max(number);
        }
    }
    let mut next = max
        .checked_add(1)
        .ok_or_else(|| "Nomor kode produk sudah mencapai batas.".to_string())?;
    loop {
        let candidate = if device_code.is_empty() {
            format!("RM-{next:04}")
        } else {
            format!("RM-{device_code}-{next:04}")
        };
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM products WHERE code = ?1 COLLATE NOCASE)",
                params![candidate],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if !exists {
            return Ok(candidate);
        }
        next = next
            .checked_add(1)
            .ok_or_else(|| "Nomor kode produk sudah mencapai batas.".to_string())?;
    }
}
fn get_product(conn: &Connection, id: i64) -> Result<Product, String> {
    conn.query_row(
        &format!("{PRODUCT_SELECT} WHERE p.id = ?1"),
        params![id],
        row_to_product,
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Produk tidak ditemukan.".to_string())
}
#[tauri::command]
pub fn list_categories(state: State<AppState>) -> Result<Vec<Category>, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    load_categories(&conn)
}

fn load_categories(conn: &Connection) -> Result<Vec<Category>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, parent_id FROM categories ORDER BY name COLLATE NOCASE")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Category {
                id: r.get(0)?,
                name: r.get(1)?,
                parent_id: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

fn get_category(conn: &Connection, id: i64) -> Result<Category, String> {
    conn.query_row(
        "SELECT id, name, parent_id FROM categories WHERE id = ?1",
        params![id],
        |r| {
            Ok(Category {
                id: r.get(0)?,
                name: r.get(1)?,
                parent_id: r.get(2)?,
            })
        },
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Kategori tidak ditemukan.".to_string())
}

fn check_parent(conn: &Connection, id: Option<i64>, parent_id: Option<i64>) -> Result<(), String> {
    if parent_id.is_some() && parent_id == id {
        return Err("Kategori tidak bisa menjadi induk dirinya sendiri.".into());
    }
    if let Some(parent) = parent_id {
        let parent = get_category(conn, parent)?;
        if parent.parent_id.is_some() {
            return Err("Sub-kategori tidak bisa memiliki sub-kategori lagi.".into());
        }
        if let Some(current) = id {
            let children: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM categories WHERE parent_id = ?1",
                    params![current],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if children > 0 {
                return Err("Kategori ini masih memiliki sub-kategori sehingga tidak bisa dijadikan sub-kategori.".into());
            }
        }
    }
    Ok(())
}

fn insert_category(
    conn: &Connection,
    name: &str,
    parent_id: Option<i64>,
) -> Result<Category, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Nama kategori wajib diisi.".into());
    }
    check_parent(conn, None, parent_id)?;
    conn.execute(
        "INSERT INTO categories (name, parent_id) VALUES (?1, ?2)",
        params![name, parent_id],
    )
    .map_err(|e| map_db_error(e, "Kategori sudah ada."))?;
    get_category(conn, conn.last_insert_rowid())
}

fn rename_category(
    conn: &Connection,
    id: i64,
    name: &str,
    parent_id: Option<i64>,
) -> Result<Category, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Nama kategori wajib diisi.".into());
    }
    get_category(conn, id)?;
    check_parent(conn, Some(id), parent_id)?;
    conn.execute(
        "UPDATE categories SET name = ?1, parent_id = ?2 WHERE id = ?3",
        params![name, parent_id, id],
    )
    .map_err(|e| map_db_error(e, "Kategori sudah ada."))?;
    get_category(conn, id)
}

/// Menghapus kategori. Produk yang memakainya menjadi tanpa kategori.
fn remove_category(conn: &mut Connection, id: i64) -> Result<(), String> {
    get_category(conn, id)?;
    let children: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM categories WHERE parent_id = ?1",
            params![id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if children > 0 {
        return Err(format!(
            "Kategori masih memiliki {children} sub-kategori. Hapus sub-kategori terlebih dahulu."
        ));
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE products SET category_id = NULL WHERE category_id = ?1",
        params![id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM categories WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn create_category(
    state: State<AppState>,
    name: String,
    parent_id: Option<i64>,
) -> Result<Category, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    insert_category(&conn, &name, parent_id)
}

#[tauri::command]
pub fn update_category(
    state: State<AppState>,
    id: i64,
    name: String,
    parent_id: Option<i64>,
) -> Result<Category, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    rename_category(&conn, id, &name, parent_id)
}

#[tauri::command]
pub fn delete_category(state: State<AppState>, id: i64) -> Result<(), String> {
    require_role(&state, MANAGERS)?;
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    remove_category(&mut conn, id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    pub product_count: i64,
}

/// Daftar kategori beserta jumlah produk (termasuk produk pada sub-kategorinya).
fn load_category_rows(conn: &Connection) -> Result<Vec<CategoryRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT c.id, c.name, c.parent_id,
                    (SELECT COUNT(*) FROM products p
                     WHERE p.category_id = c.id
                        OR p.category_id IN (SELECT ch.id FROM categories ch WHERE ch.parent_id = c.id))
             FROM categories c ORDER BY c.name COLLATE NOCASE",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CategoryRow {
                id: r.get(0)?,
                name: r.get(1)?,
                parent_id: r.get(2)?,
                product_count: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[tauri::command]
pub fn list_categories_with_counts(state: State<AppState>) -> Result<Vec<CategoryRow>, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    load_category_rows(&conn)
}

#[tauri::command]
pub fn list_products(
    state: State<AppState>,
    search: Option<String>,
) -> Result<Vec<Product>, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    search_products(&conn, &search.unwrap_or_default())
}

/// Pencarian memakai aturan crate::search: semua kata kunci harus cocok,
/// boleh tidak berurutan dan tahan salah ketik, jadi "spool verza" tetap
/// menemukan "Spool Assy - Verza 150 / Megapro New FI 2014".
fn search_products(conn: &Connection, search: &str) -> Result<Vec<Product>, String> {
    let sql = format!("{PRODUCT_SELECT} ORDER BY p.name COLLATE NOCASE");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_product)
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .filter(|product| {
            crate::search::score(
                search,
                &[
                    (product.name.as_str(), 0.0, true),
                    (product.second_name.as_str(), 1.5, true),
                    (product.code.as_str(), 2.5, true),
                    (product.category_name.as_deref().unwrap_or(""), 3.0, true),
                    (
                        product.parent_category_name.as_deref().unwrap_or(""),
                        3.5,
                        true,
                    ),
                    (product.description.as_str(), 4.0, false),
                ],
            )
            .is_some()
        })
        .collect())
}
#[tauri::command]
pub fn create_product(state: State<AppState>, input: ProductInput) -> Result<Product, String> {
    let user = require_role(&state, MANAGERS)?;
    let device_code = state
        .database
        .lock()
        .ok()
        .map(|cfg| cfg.document_suffix().to_string())
        .unwrap_or_default();
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    insert_product_with_suffix(&mut conn, &user.name, input, &device_code)
}

#[cfg(test)]
fn insert_product(
    conn: &mut Connection,
    user_name: &str,
    input: ProductInput,
) -> Result<Product, String> {
    insert_product_with_suffix(conn, user_name, input, "")
}

fn insert_product_row(tx: &Transaction, input: &ProductInput, code: &str) -> rusqlite::Result<i64> {
    tx.execute(
        "INSERT INTO products (code, name, second_name, description, image, category_id, cost_price,
                               sell_price, reseller_price, stock, min_stock, active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            code,
            input.name.trim(),
            input.second_name.trim(),
            input.description.trim(),
            input.image.trim(),
            input.category_id,
            input.cost_price.unwrap_or(0),
            input.sell_price.unwrap_or(0),
            input.reseller_price,
            input.stock,
            input.min_stock,
            input.active as i64
        ],
    )
    .map(|_| tx.last_insert_rowid())
}

/// Menyimpan produk dengan kode hasil `next_code`.
///
/// Kode otomatis bisa bentrok bila dua perangkat membuat produk pada saat hampir
/// bersamaan; nomor dibuat ulang lalu insert dicoba lagi.
fn insert_generated_product<F>(
    tx: &Transaction,
    next_code: F,
    input: &ProductInput,
) -> Result<(String, i64), String>
where
    F: FnMut() -> Result<String, String>,
{
    crate::database::retry_unique_number(
        next_code,
        |code| insert_product_row(tx, input, code),
        "Kode produk bentrok dengan penyimpanan lain",
    )
}

fn insert_product_with_suffix(
    conn: &mut Connection,
    user_name: &str,
    input: ProductInput,
    device_code: &str,
) -> Result<Product, String> {
    validate(&input)?;
    validate_category(conn, input.category_id)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let id = if input.code.trim().is_empty() {
        insert_generated_product(&tx, || generate_product_code(&tx, device_code), &input)?.1
    } else {
        insert_product_row(&tx, &input, input.code.trim())
            .map_err(|e| map_db_error(e, "Kode produk sudah dipakai."))?
    };
    if input.stock > 0 {
        stock::record_opening(&tx, id, input.stock, user_name).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    get_product(conn, id)
}

/// Menjadikan barang yang diketik manual di daftar belanja sebagai produk baru
/// di katalog. Harga normal (harga beli) diisi dari harga di daftar belanja;
/// harga jual masih kosong dan diisi lewat Edit Produk. Barang masuk dengan
/// stok 0 supaya stoknya baru bertambah saat barang datang.
#[tauri::command]
pub fn create_products_from_purchase(
    state: State<AppState>,
    input: PurchaseProductsInput,
) -> Result<Vec<Product>, String> {
    let user = require_role(&state, MANAGERS)?;
    // Kode produk ikut memakai kode perangkat saat toko online, sama seperti
    // create_product, supaya dua perangkat tidak membuat kode RM-xxxx yang sama.
    let device_code = state
        .database
        .lock()
        .ok()
        .map(|cfg| cfg.document_suffix().to_string())
        .unwrap_or_default();
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    insert_products_from_purchase(&mut conn, &user.name, input, &device_code)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseProductsInput {
    pub purchase_id: i64,
    /// Hanya baris ini yang dibuatkan produk; kosong berarti semua barang manual.
    #[serde(default)]
    pub line_ids: Vec<i64>,
}

fn insert_products_from_purchase(
    conn: &mut Connection,
    user_name: &str,
    input: PurchaseProductsInput,
    device_code: &str,
) -> Result<Vec<Product>, String> {
    let mut lines = {
        let mut stmt = conn
            .prepare(
                "SELECT i.id, i.name, i.code, i.cost_price FROM purchase_order_items i
                 WHERE i.purchase_id = ?1 AND i.product_id IS NULL ORDER BY i.id",
            )
            .map_err(|e| e.to_string())?;
        stmt.query_map(params![input.purchase_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?
    };
    if lines.is_empty() {
        return Err("Daftar belanja ini tidak punya barang manual.".into());
    }
    if !input.line_ids.is_empty() {
        lines.retain(|line| input.line_ids.contains(&line.0));
    }

    let mut created = Vec::with_capacity(lines.len());
    for (line_id, name, code, cost_price) in lines {
        // Kode buatan sendiri (mis. "MANUAL") dilepas agar dibuatkan RM-xxxx.
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM products WHERE name = ?1 COLLATE NOCASE OR code = ?2 COLLATE NOCASE",
                params![name.trim(), code.trim()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(product_id) = existing {
            conn.execute(
                "UPDATE purchase_order_items SET product_id = ?1 WHERE id = ?2",
                params![product_id, line_id],
            )
            .map_err(|e| e.to_string())?;
            continue;
        }
        let product = insert_product_with_suffix(
            conn,
            user_name,
            ProductInput {
                code: String::new(),
                name: name.trim().to_string(),
                second_name: String::new(),
                description: String::new(),
                image: String::new(),
                category_id: None,
                cost_price: Some(cost_price),
                sell_price: None,
                reseller_price: None,
                stock: 0,
                min_stock: 0,
                active: true,
            },
            device_code,
        )?;
        conn.execute(
            "UPDATE purchase_order_items SET product_id = ?1 WHERE id = ?2",
            params![product.id, line_id],
        )
        .map_err(|e| e.to_string())?;
        created.push(product);
    }
    Ok(created)
}

/// Menghapus produk yang tidak pernah dipakai transaksi. Selain itu, gunakan nonaktif.
#[tauri::command]
pub fn delete_product(state: State<AppState>, id: i64) -> Result<(), String> {
    require_role(&state, MANAGERS)?;
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    remove_product(&mut conn, id)
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        params![name],
        |r| r.get::<_, i64>(0),
    )
    .map(|found| found != 0)
    .unwrap_or(false)
}

fn remove_product(conn: &mut Connection, id: i64) -> Result<(), String> {
    get_product(conn, id)?;
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sale_items WHERE product_id = ?1",
            params![id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if used > 0 {
        return Err(
            "Produk sudah pernah terjual sehingga tidak bisa dihapus. Nonaktifkan saja.".into(),
        );
    }
    // Daftar belanja menyimpan product_id. Jika produknya dihapus, pesanan itu
    // tidak bisa lagi diterima karena stok barang datang tidak punya tujuan.
    let has_purchase_lines =
        table_exists(conn, "purchase_order_items") && table_exists(conn, "purchase_orders");
    if has_purchase_lines {
        let pending: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM purchase_order_items i
                 JOIN purchase_orders p ON p.id = i.purchase_id
                 WHERE i.product_id = ?1 AND p.status <> 'RECEIVED'",
                params![id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if pending > 0 {
            return Err("Produk ini masih dipakai di daftar belanja yang belum diterima. Terima atau hapus daftar belanja itu dulu.".into());
        }
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    // Pesanan yang sudah diterima tetap menyimpan nama dan kode barangnya,
    // jadi tautan product_id boleh dilepas agar foreign key tetap sah.
    if has_purchase_lines {
        tx.execute(
            "UPDATE purchase_order_items SET product_id = NULL WHERE product_id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.execute(
        "DELETE FROM stock_movements WHERE product_id = ?1",
        params![id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM products WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn update_product(
    state: State<AppState>,
    id: i64,
    input: ProductInput,
) -> Result<Product, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    update_product_row(&conn, id, input)
}

fn update_product_row(conn: &Connection, id: i64, input: ProductInput) -> Result<Product, String> {
    let mut input = input;
    let current = get_product(conn, id)?;
    if input.code.trim().is_empty() {
        input.code = current.code.clone();
    }
    validate(&input)?;
    validate_category(conn, input.category_id)?;
    let changed = conn
        .execute(
            "UPDATE products SET code = ?1, name = ?2, second_name = ?3, description = ?4,
                    image = ?5, category_id = ?6, cost_price = ?7, sell_price = ?8,
                    reseller_price = ?9, min_stock = ?10, active = ?11,
                    updated_at = datetime('now', 'localtime')
             WHERE id = ?12",
            params![
                input.code.trim(),
                input.name.trim(),
                input.second_name.trim(),
                input.description.trim(),
                input.image.trim(),
                input.category_id,
                // Harga yang dikosongkan berarti "pertahankan harga lama".
                input.cost_price.unwrap_or(current.cost_price),
                input.sell_price.unwrap_or(current.sell_price),
                input.reseller_price,
                input.min_stock,
                input.active as i64,
                id
            ],
        )
        .map_err(|e| map_db_error(e, "Kode produk sudah dipakai."))?;
    if changed == 0 {
        return Err("Produk tidak ditemukan.".into());
    }
    get_product(conn, id)
}

/// Menambah (delta > 0) atau mengurangi (delta < 0) stok. Stok tidak boleh minus.
#[tauri::command]
pub fn adjust_stock(
    state: State<AppState>,
    id: i64,
    delta: i64,
    note: String,
) -> Result<Product, String> {
    let user = require_role(&state, MANAGERS)?;
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    apply_stock_change(&mut conn, &user.name, id, delta, &note)
}

fn apply_stock_change(
    conn: &mut Connection,
    user_name: &str,
    id: i64,
    delta: i64,
    note: &str,
) -> Result<Product, String> {
    let note = if note.trim().is_empty() {
        "Penyesuaian stok".to_string()
    } else {
        note.trim().to_string()
    };
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let name = get_product(&tx, id)?.name;
    stock::apply(&tx, id, delta, &note, user_name).map_err(|e| e.message(&name))?;
    tx.commit().map_err(|e| e.to_string())?;
    get_product(conn, id)
}

#[tauri::command]
pub fn list_stock_movements(
    state: State<AppState>,
    product_id: i64,
) -> Result<Vec<StockMovement>, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let mut stmt = conn
        .prepare(
            "SELECT id, change, stock_after, note, user_name, created_at FROM stock_movements
             WHERE product_id = ?1 ORDER BY id DESC LIMIT 50",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![product_id], |r| {
            Ok(StockMovement {
                id: r.get(0)?,
                change: r.get(1)?,
                stock_after: r.get(2)?,
                note: r.get(3)?,
                user_name: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashierProduct {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub second_name: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub parent_category_name: Option<String>,
    pub description: String,
    pub image: String,
    pub sell_price: i64,
    pub reseller_price: Option<i64>,
    pub stock: i64,
    pub min_stock: i64,
}

/// Daftar produk untuk layar kasir: hanya produk aktif dan tanpa harga beli.
#[tauri::command]
pub fn list_cashier_products(
    state: State<AppState>,
    search: String,
) -> Result<Vec<CashierProduct>, String> {
    require_role(&state, ALL)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.code, p.name, p.second_name, p.category_id, c.name, pc.name,
                    p.description, p.image, p.sell_price, p.reseller_price, p.stock, p.min_stock
             FROM products p
             LEFT JOIN categories c ON c.id = p.category_id
             LEFT JOIN categories pc ON pc.id = c.parent_id
             WHERE p.active = 1
             ORDER BY p.name COLLATE NOCASE",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CashierProduct {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                second_name: r.get(3)?,
                category_id: r.get(4)?,
                category_name: r.get(5)?,
                parent_category_name: r.get(6)?,
                description: r.get(7)?,
                image: r.get(8)?,
                sell_price: r.get(9)?,
                reseller_price: r.get(10)?,
                stock: r.get(11)?,
                min_stock: r.get(12)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .filter(|product| {
            crate::search::score(
                &search,
                &[
                    (product.name.as_str(), 0.0, true),
                    (product.second_name.as_str(), 1.5, true),
                    (product.code.as_str(), 2.5, true),
                    (product.category_name.as_deref().unwrap_or(""), 3.0, true),
                    (
                        product.parent_category_name.as_deref().unwrap_or(""),
                        3.5,
                        true,
                    ),
                ],
            )
            .is_some()
        })
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    fn input(code: &str, stock: i64) -> ProductInput {
        ProductInput {
            code: code.into(),
            name: "Kampas rem".into(),
            second_name: String::new(),
            description: String::new(),
            image: String::new(),
            category_id: None,
            cost_price: Some(20_000),
            sell_price: Some(35_000),
            reseller_price: None,
            stock,
            min_stock: 2,
            active: true,
        }
    }

    #[test]
    fn stock_never_goes_negative() {
        let mut conn = test_db();
        let p = insert_product(&mut conn, "Owner", input("KR-01", 3)).unwrap();
        assert_eq!(
            apply_stock_change(&mut conn, "Admin", p.id, -2, "Terjual")
                .unwrap()
                .stock,
            1
        );
        assert!(apply_stock_change(&mut conn, "Admin", p.id, -2, "Terlalu banyak").is_err());
        assert_eq!(get_product(&conn, p.id).unwrap().stock, 1);
    }

    #[test]
    fn every_change_is_logged_with_running_balance() {
        let mut conn = test_db();
        let p = insert_product(&mut conn, "Owner", input("KR-02", 5)).unwrap();
        apply_stock_change(&mut conn, "Admin", p.id, 4, "").unwrap();
        let balances: Vec<(i64, i64)> = conn
            .prepare(
                "SELECT change, stock_after FROM stock_movements WHERE product_id = ?1 ORDER BY id",
            )
            .unwrap()
            .query_map(params![p.id], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(balances, vec![(5, 5), (4, 9)]);
    }

    #[test]
    fn retries_generated_code_that_is_already_used() {
        let mut conn = test_db();
        insert_product(&mut conn, "Owner", input("RM-001-0001", 0)).unwrap();

        // Kode pertama sudah dipakai, jadi insert diulang dengan kode hasil
        // penomoran ulang.
        let tx = conn.transaction().unwrap();
        let mut codes = ["RM-001-0001", "RM-001-0002"].into_iter();
        let candidate = input("", 0);
        let (code, id) =
            insert_generated_product(&tx, || Ok(codes.next().unwrap().to_string()), &candidate)
                .unwrap();
        tx.commit().unwrap();

        assert_eq!(code, "RM-001-0002");
        let stored: String = conn
            .query_row(
                "SELECT code FROM products WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, "RM-001-0002");
    }

    #[test]
    fn duplicate_code_and_bad_input_are_rejected() {
        let mut conn = test_db();
        insert_product(&mut conn, "Owner", input("KR-03", 0)).unwrap();
        let dup = insert_product(&mut conn, "Owner", input("kr-03", 0))
            .err()
            .unwrap();
        assert_eq!(dup, "Kode produk sudah dipakai.");
        let mut bad = input("KR-04", 0);
        bad.sell_price = Some(-1);
        assert!(insert_product(&mut conn, "Owner", bad).is_err());
    }

    #[test]
    fn second_name_is_optional_and_searchable() {
        let mut conn = test_db();
        let tanpa = insert_product(&mut conn, "Owner", input("KR-50", 0)).unwrap();
        assert_eq!(tanpa.second_name, "");

        let mut data = input("KR-51", 0);
        data.name = "Kampas Rem Beat".into();
        data.second_name = "Kampas belakang".into();
        let produk = insert_product(&mut conn, "Owner", data).unwrap();
        assert_eq!(produk.second_name, "Kampas belakang");

        let dari_kedua = search_products(&conn, "belakang").unwrap();
        assert_eq!(dari_kedua.len(), 1);
        assert_eq!(dari_kedua[0].id, produk.id);

        let dari_pertama = search_products(&conn, "rem beat").unwrap();
        assert_eq!(dari_pertama.len(), 1);
        assert_eq!(dari_pertama[0].id, produk.id);

        let mut update = input("KR-51", 0);
        update.name = "Kampas Rem Beat".into();
        update.second_name = String::new();
        let hasil = update_product_row(&conn, produk.id, update).unwrap();
        assert_eq!(hasil.second_name, "");
    }

    #[test]
    fn reseller_price_is_optional() {
        let mut conn = test_db();
        let tanpa = insert_product(&mut conn, "Owner", input("KR-10", 0)).unwrap();
        assert_eq!(tanpa.reseller_price, None);

        let mut dengan = input("KR-11", 0);
        dengan.reseller_price = Some(30_000);
        let produk = insert_product(&mut conn, "Owner", dengan).unwrap();
        assert_eq!(produk.reseller_price, Some(30_000));
        assert_eq!(produk.sell_price, 35_000);

        let mut negatif = input("KR-12", 0);
        negatif.reseller_price = Some(-1);
        assert!(insert_product(&mut conn, "Owner", negatif).is_err());
    }

    #[test]
    fn reseller_price_can_be_removed_on_update() {
        let mut conn = test_db();
        let mut data = input("KR-13", 0);
        data.reseller_price = Some(30_000);
        let produk = insert_product(&mut conn, "Owner", data).unwrap();
        let mut updated = input("KR-13", 0);
        updated.reseller_price = None;
        assert_eq!(
            get_product(&conn, produk.id).unwrap().reseller_price,
            Some(30_000)
        );
        let hasil = update_product_row(&conn, produk.id, updated).unwrap();
        assert_eq!(hasil.reseller_price, None);
    }

    #[test]
    fn manual_shopping_lines_become_products_with_prices_left_open() {
        let mut conn = test_db();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS purchase_orders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                number TEXT NOT NULL,
                supplier_name TEXT NOT NULL DEFAULT '',
                supplier_phone TEXT NOT NULL DEFAULT '',
                supplier_address TEXT NOT NULL DEFAULT '',
                order_date TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'DRAFT',
                total INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                received_at TEXT
            );
            CREATE TABLE IF NOT EXISTS purchase_order_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                purchase_id INTEGER NOT NULL REFERENCES purchase_orders(id),
                product_id INTEGER REFERENCES products(id),
                code TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                qty INTEGER NOT NULL,
                cost_price INTEGER NOT NULL DEFAULT 0,
                line_total INTEGER NOT NULL DEFAULT 0
            );
            INSERT INTO purchase_orders (number, order_date) VALUES ('PO-1', '2026-12-07');
            INSERT INTO purchase_order_items (purchase_id, product_id, code, name, qty, cost_price, line_total)
            VALUES (1, NULL, 'MANUAL', 'Oli gardan', 2, 15000, 30000),
                   (1, NULL, 'MANUAL', 'Minyak rem', 1, 20000, 20000);",
        )
        .unwrap();

        let created = insert_products_from_purchase(
            &mut conn,
            "Owner",
            PurchaseProductsInput {
                purchase_id: 1,
                line_ids: Vec::new(),
            },
            "",
        )
        .unwrap();
        assert_eq!(created.len(), 2);
        assert_eq!(created[0].name, "Oli gardan");
        assert_eq!(created[0].code, "RM-0001");
        assert_eq!(created[0].cost_price, 15_000);
        // Harga jual belum diisi; dilengkapi lewat Edit Produk.
        assert_eq!(created[0].sell_price, 0);
        assert_eq!(created[0].stock, 0);
        assert_eq!(created[1].code, "RM-0002");

        // Baris daftar belanja kini menunjuk produknya dan tidak dibuat ulang.
        let linked: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM purchase_order_items WHERE product_id IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(linked, 2);
        let second = insert_products_from_purchase(
            &mut conn,
            "Owner",
            PurchaseProductsInput {
                purchase_id: 1,
                line_ids: Vec::new(),
            },
            "",
        )
        .err()
        .unwrap();
        assert!(second.contains("tidak punya barang manual"));

        // Produk yang belum ada harganya tetap bisa dipakai; Edit Produk mengisinya.
        let mut lengkap = input("", 0);
        lengkap.code = created[0].code.clone();
        lengkap.name = created[0].name.clone();
        lengkap.sell_price = None;
        let hasil = update_product_row(&conn, created[0].id, lengkap).unwrap();
        assert_eq!(hasil.sell_price, 0);
        let mut harga = input("", 0);
        harga.cost_price = Some(15_000);
        harga.sell_price = Some(18_000);
        let hasil = update_product_row(&conn, created[0].id, harga).unwrap();
        assert_eq!(hasil.sell_price, 18_000);
    }

    #[test]
    fn manual_shopping_lines_use_device_suffix_when_online() {
        let mut conn = test_db();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS purchase_orders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                number TEXT NOT NULL,
                order_date TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS purchase_order_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                purchase_id INTEGER NOT NULL,
                product_id INTEGER,
                code TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                qty INTEGER NOT NULL,
                cost_price INTEGER NOT NULL DEFAULT 0,
                line_total INTEGER NOT NULL DEFAULT 0
            );
            INSERT INTO purchase_orders (number, order_date) VALUES ('PO-1', '2026-12-07');
            INSERT INTO purchase_order_items (purchase_id, product_id, code, name, qty, cost_price, line_total)
            VALUES (1, NULL, 'MANUAL', 'Oli gardan', 1, 15000, 15000);",
        )
        .unwrap();

        let created = insert_products_from_purchase(
            &mut conn,
            "Owner",
            PurchaseProductsInput {
                purchase_id: 1,
                line_ids: Vec::new(),
            },
            "007",
        )
        .unwrap();
        assert_eq!(created.len(), 1);
        assert_eq!(created[0].code, "RM-007-0001");
    }

    #[test]
    fn category_rows_count_child_products_once_in_parent() {
        let mut conn = test_db();
        let parent = insert_category(&conn, "Sparepart", None).unwrap();
        let child = insert_category(&conn, "Rem", Some(parent.id)).unwrap();

        let mut direct = input("KR-60", 0);
        direct.category_id = Some(parent.id);
        insert_product(&mut conn, "Owner", direct).unwrap();
        let mut in_child = input("KR-61", 0);
        in_child.category_id = Some(child.id);
        insert_product(&mut conn, "Owner", in_child).unwrap();

        let rows = load_category_rows(&conn).unwrap();
        let parent_row = rows.iter().find(|row| row.id == parent.id).unwrap();
        let child_row = rows.iter().find(|row| row.id == child.id).unwrap();
        // Induk sudah menghitung produk sub-kategorinya, jadi tampilan tidak
        // boleh menambahkan angka anak lagi.
        assert_eq!(parent_row.product_count, 2);
        assert_eq!(child_row.product_count, 1);
    }

    #[test]
    fn search_matches_word_order_and_typos() {
        let mut conn = test_db();
        let mut data = input("SPR-101", 0);
        data.name = "Spool Assy - Verza 150 / Megapro New FI 2014".into();
        data.second_name = "Stator Assy - Verza 150 / Megapro New FI".into();
        let spool = insert_product(&mut conn, "Owner", data).unwrap();
        let mut data = input("SPR-102", 0);
        data.name = "Roller Set - Vario 125 / 150 / Genio".into();
        insert_product(&mut conn, "Owner", data).unwrap();

        let hasil = search_products(&conn, "spool verza").unwrap();
        assert_eq!(hasil.len(), 1);
        assert_eq!(hasil[0].id, spool.id);
        assert_eq!(
            search_products(&conn, "starter spool megapro")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(search_products(&conn, "roler vario 150").unwrap().len(), 1);
        assert_eq!(search_products(&conn, "vario 1500").unwrap().len(), 0);
    }

    #[test]
    fn empty_code_is_generated_with_rm_prefix() {
        let mut conn = test_db();
        let pertama = insert_product(&mut conn, "Owner", input("", 0)).unwrap();
        assert_eq!(pertama.code, "RM-0001");
        let kedua = insert_product(&mut conn, "Owner", input("   ", 0)).unwrap();
        assert_eq!(kedua.code, "RM-0002");

        let ketiga = insert_product(&mut conn, "Owner", input("", 0)).unwrap();
        assert_eq!(ketiga.code, "RM-0003");

        // Kode manual tetap dipakai apa adanya.
        let manual = insert_product(&mut conn, "Owner", input("SPR-100", 0)).unwrap();
        assert_eq!(manual.code, "SPR-100");
        let lanjut = insert_product(&mut conn, "Owner", input("", 0)).unwrap();
        assert_eq!(lanjut.code, "RM-0004");
    }

    #[test]
    fn online_generated_code_includes_device_suffix() {
        let mut conn = test_db();
        let pertama = insert_product_with_suffix(&mut conn, "Owner", input("", 0), "007").unwrap();
        assert_eq!(pertama.code, "RM-007-0001");
        let kedua = insert_product_with_suffix(&mut conn, "Owner", input("", 0), "007").unwrap();
        assert_eq!(kedua.code, "RM-007-0002");
        let lokal = insert_product(&mut conn, "Owner", input("", 0)).unwrap();
        assert_eq!(lokal.code, "RM-0001");
    }

    #[test]
    fn generated_code_skips_numbers_already_taken() {
        let mut conn = test_db();
        insert_product(&mut conn, "Owner", input("RM-0001", 0)).unwrap();
        insert_product(&mut conn, "Owner", input("rm-0003", 0)).unwrap();
        let produk = insert_product(&mut conn, "Owner", input("", 0)).unwrap();
        assert_eq!(produk.code, "RM-0004");
    }

    #[test]
    fn update_keeps_code_when_field_is_empty() {
        let mut conn = test_db();
        let produk = insert_product(&mut conn, "Owner", input("KR-40", 0)).unwrap();
        let mut kosong = input("", 0);
        kosong.cost_price = None;
        kosong.sell_price = Some(40_000);
        let hasil = update_product_row(&conn, produk.id, kosong).unwrap();
        assert_eq!(hasil.code, "KR-40");
        assert_eq!(hasil.sell_price, 40_000);
        // Harga yang dikosongkan berarti "jangan ubah", bukan dikosongkan.
        assert_eq!(hasil.cost_price, 20_000);
    }

    #[test]
    fn product_in_open_purchase_order_cannot_be_deleted() {
        let mut conn = test_db();
        crate::sales::init_schema(&conn).unwrap();
        crate::purchases::init_schema(&conn).unwrap();
        let produk = insert_product(&mut conn, "Owner", input("KR-60", 0)).unwrap();
        conn.execute(
            "INSERT INTO purchase_orders (number, order_date) VALUES ('PO-1', '2026-12-08')",
            [],
        )
        .unwrap();
        let order = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO purchase_order_items
                (purchase_id, product_id, name, qty, cost_price, line_total)
             VALUES (?1, ?2, 'Kampas rem', 2, 1000, 2000)",
            params![order, produk.id],
        )
        .unwrap();

        let err = remove_product(&mut conn, produk.id).unwrap_err();
        assert!(err.contains("daftar belanja"), "pesan: {err}");
        assert!(get_product(&conn, produk.id).is_ok());

        // Pesanan yang sudah diterima tidak lagi menghalangi penghapusan.
        conn.execute(
            "UPDATE purchase_orders SET status = 'RECEIVED' WHERE id = ?1",
            params![order],
        )
        .unwrap();
        remove_product(&mut conn, produk.id).unwrap();
    }

    #[test]
    fn sub_category_is_optional_and_limited_to_two_levels() {
        let conn = test_db();
        let oli = insert_category(&conn, "Oli", None).unwrap();
        let mesin = insert_category(&conn, "Oli Mesin", Some(oli.id)).unwrap();
        assert_eq!(mesin.parent_id, Some(oli.id));

        let err = insert_category(&conn, "Terlalu dalam", Some(mesin.id))
            .err()
            .unwrap();
        assert!(err.contains("Sub-kategori tidak bisa"));

        let dup = insert_category(&conn, "oli", None).err().unwrap();
        assert_eq!(dup, "Kategori sudah ada.");

        let renamed = rename_category(&conn, mesin.id, "Oli Mesin 4T", None).unwrap();
        assert_eq!(renamed.name, "Oli Mesin 4T");
        assert_eq!(renamed.parent_id, None);
    }

    #[test]
    fn category_with_children_cannot_be_deleted() {
        let mut conn = test_db();
        let oli = insert_category(&conn, "Oli", None).unwrap();
        let mesin = insert_category(&conn, "Oli Mesin", Some(oli.id)).unwrap();
        assert!(remove_category(&mut conn, oli.id).is_err());

        let mut data = input("KR-20", 0);
        data.category_id = Some(oli.id);
        let produk = insert_product(&mut conn, "Owner", data).unwrap();
        assert_eq!(produk.category_name.as_deref(), Some("Oli"));

        remove_category(&mut conn, mesin.id).unwrap();
        remove_category(&mut conn, oli.id).unwrap();
        assert_eq!(get_product(&conn, produk.id).unwrap().category_id, None);
    }

    #[test]
    fn product_shows_parent_category_name() {
        let mut conn = test_db();
        let spare = insert_category(&conn, "Sparepart", None).unwrap();
        let rem = insert_category(&conn, "Rem", Some(spare.id)).unwrap();
        let mut data = input("KR-30", 1);
        data.category_id = Some(rem.id);
        let produk = insert_product(&mut conn, "Owner", data).unwrap();
        assert_eq!(produk.category_name.as_deref(), Some("Rem"));
        assert_eq!(produk.parent_category_name.as_deref(), Some("Sparepart"));
    }

    #[test]
    fn missing_category_is_reported_clearly() {
        let mut conn = test_db();
        let mut data = input("KR-90", 2);
        data.category_id = Some(999);
        let err = insert_product(&mut conn, "Owner", data).err().unwrap();
        assert!(
            err.contains("Kategori yang dipilih tidak ditemukan"),
            "pesan: {err}"
        );

        let produk = insert_product(&mut conn, "Owner", input("KR-91", 2)).unwrap();
        let mut edit = input("KR-91", 2);
        edit.category_id = Some(999);
        let err = update_product_row(&conn, produk.id, edit).err().unwrap();
        assert!(
            err.contains("Kategori yang dipilih tidak ditemukan"),
            "pesan: {err}"
        );
        assert_eq!(get_product(&conn, produk.id).unwrap().category_id, None);
    }
}
