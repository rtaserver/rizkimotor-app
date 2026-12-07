//! Aritmetika stok, di satu tempat.
//!
//! Aplikasi ini menyimpan dua pengertian stok yang hidup berdampingan:
//!
//! * `products.stock` yang diubah langsung setiap kali barang masuk atau keluar
//!   (mode lokal), dan
//! * `products.stock` yang dihitung ulang dari `products.stock_base` ditambah
//!   seluruh `stock_movements.change` (setelah sinkronisasi).
//!
//! Keduanya sengaja dikumpulkan di modul ini supaya hubungannya terlihat. Tidak
//! ada modul lain yang menulis kolom `stock` sendiri-sendiri lagi.

use rusqlite::{Connection, OptionalExtension, params};

/// Hasil satu perubahan stok: berapa yang berubah dan saldo akhirnya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Movement {
    pub change: i64,
    pub stock_after: i64,
}

/// Kegagalan yang bisa terjadi saat menulis stok.
#[derive(Debug)]
pub enum StockError {
    /// Perubahan nol tidak punya arti dan tidak dicatat.
    NoChange,
    NotFound,
    /// Stok tidak cukup untuk perubahan negatif ini.
    Insufficient {
        available: i64,
    },
    Database(String),
}

impl StockError {
    /// Pesan untuk pengguna, memakai nama produk yang diketahui pemanggil.
    pub fn message(self, product_name: &str) -> String {
        match self {
            StockError::NoChange => "Jumlah perubahan tidak boleh nol.".into(),
            StockError::NotFound => format!("Produk {product_name} tidak ditemukan."),
            StockError::Insufficient { available } => {
                format!("Stok {product_name} tidak cukup (tersisa {available}).")
            }
            StockError::Database(err) => err,
        }
    }
}

impl std::fmt::Display for StockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StockError::NoChange => write!(f, "Jumlah perubahan tidak boleh nol."),
            StockError::NotFound => write!(f, "Produk tidak ditemukan."),
            StockError::Insufficient { available } => {
                write!(f, "Stok tidak cukup (tersisa {available}).")
            }
            StockError::Database(err) => write!(f, "{err}"),
        }
    }
}

fn db(err: rusqlite::Error) -> StockError {
    StockError::Database(err.to_string())
}

fn current_stock(conn: &Connection, product_id: i64) -> Result<Option<i64>, StockError> {
    conn.query_row(
        "SELECT stock FROM products WHERE id = ?1",
        params![product_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(db)
}

/// Terapkan perubahan stok pada satu produk dan catat pergerakannya.
///
/// Perubahan negatif ditolak bila saldo akan menjadi minus, sehingga kolom
/// `stock` tetap memenuhi `CHECK (stock >= 0)`. Pemanggil bertanggung jawab
/// membungkus ini dalam transaksi bila perubahan harus ikut batal bersama
/// penulisan lain.
pub fn apply(
    conn: &Connection,
    product_id: i64,
    change: i64,
    note: &str,
    user_name: &str,
) -> Result<Movement, StockError> {
    if change == 0 {
        return Err(StockError::NoChange);
    }
    let updated = conn
        .execute(
            "UPDATE products
                SET stock = stock + ?1, updated_at = datetime('now', 'localtime')
              WHERE id = ?2 AND stock + ?1 >= 0",
            params![change, product_id],
        )
        .map_err(db)?;
    let stock_after = match current_stock(conn, product_id)? {
        Some(stock) if updated > 0 => stock,
        Some(stock) => return Err(StockError::Insufficient { available: stock }),
        None => return Err(StockError::NotFound),
    };
    conn.execute(
        "INSERT INTO stock_movements (product_id, change, stock_after, note, user_name)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![product_id, change, stock_after, note, user_name],
    )
    .map_err(db)?;
    Ok(Movement {
        change,
        stock_after,
    })
}

/// Catat saldo awal tanpa menyentuh kolom `stock`, yang sudah diisi saat produk
/// dibuat. Pemanggil melewatkan produk yang memang mulai dari nol.
pub fn record_opening(
    conn: &Connection,
    product_id: i64,
    stock: i64,
    user_name: &str,
) -> Result<Movement, StockError> {
    conn.execute(
        "INSERT INTO stock_movements (product_id, change, stock_after, note, user_name)
         VALUES (?1, ?2, ?2, 'Stok awal', ?3)",
        params![product_id, stock, user_name],
    )
    .map_err(db)?;
    Ok(Movement {
        change: stock,
        stock_after: stock,
    })
}

/// Hitung ulang stok dari saldo awal ditambah seluruh pergerakan yang tercatat.
///
/// Ini pengertian stok versi sinkronisasi, dan satu-satunya tempat yang boleh
/// menulis `stock` tanpa menyisipkan baris `stock_movements` baru.
pub fn recompute(conn: &Connection, product_id: i64) -> Result<i64, StockError> {
    conn.execute(
        "UPDATE products SET stock = MAX(0, stock_base + COALESCE(
            (SELECT SUM(change) FROM stock_movements WHERE product_id = ?1), 0))
          WHERE id = ?1",
        params![product_id],
    )
    .map_err(db)?;
    current_stock(conn, product_id)?.ok_or(StockError::NotFound)
}

/// Tetapkan `stock_base` dari stok saat ini dikurangi seluruh pergerakan yang
/// sudah tercatat. Dijalankan sekali saat basis data mulai ikut sinkron.
pub fn derive_bases(conn: &Connection) -> Result<(), StockError> {
    conn.execute(
        "UPDATE products SET stock_base = stock - COALESCE(
            (SELECT SUM(change) FROM stock_movements WHERE product_id = products.id), 0)",
        [],
    )
    .map_err(db)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::products::init_schema(&conn).unwrap();
        conn
    }

    fn make_product(conn: &Connection, code: &str, stock: i64) -> i64 {
        conn.execute(
            "INSERT INTO products (code, name, sell_price, stock) VALUES (?1, 'Kampas rem', 2000, ?2)",
            params![code, stock],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn movements(conn: &Connection, product_id: i64) -> Vec<(i64, i64)> {
        conn.prepare(
            "SELECT change, stock_after FROM stock_movements WHERE product_id = ?1 ORDER BY id",
        )
        .unwrap()
        .query_map(params![product_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
    }

    #[test]
    fn apply_moves_stock_and_logs_running_balance() {
        let conn = test_db();
        let id = make_product(&conn, "P-1", 5);
        let out = apply(&conn, id, 4, "Restok", "Admin").unwrap();
        assert_eq!(
            out,
            Movement {
                change: 4,
                stock_after: 9
            }
        );
        assert_eq!(
            apply(&conn, id, -3, "Terjual", "Admin")
                .unwrap()
                .stock_after,
            6
        );
        assert_eq!(movements(&conn, id), vec![(4, 9), (-3, 6)]);
    }

    #[test]
    fn apply_refuses_to_go_negative_and_changes_nothing() {
        let conn = test_db();
        let id = make_product(&conn, "P-2", 3);
        let err = apply(&conn, id, -5, "Terlalu banyak", "Admin").unwrap_err();
        assert!(matches!(err, StockError::Insufficient { available: 3 }));
        assert_eq!(current_stock(&conn, id).unwrap(), Some(3));
        assert!(movements(&conn, id).is_empty());
    }

    #[test]
    fn zero_change_is_rejected() {
        let conn = test_db();
        let id = make_product(&conn, "P-3", 1);
        assert!(matches!(
            apply(&conn, id, 0, "", "Admin"),
            Err(StockError::NoChange)
        ));
    }

    #[test]
    fn missing_product_is_reported() {
        let conn = test_db();
        assert!(matches!(
            apply(&conn, 404, 1, "", "Admin"),
            Err(StockError::NotFound)
        ));
    }

    #[test]
    fn opening_balance_does_not_touch_stock_column() {
        let conn = test_db();
        let id = make_product(&conn, "P-4", 7);
        record_opening(&conn, id, 7, "Owner").unwrap();
        assert_eq!(current_stock(&conn, id).unwrap(), Some(7));
        assert_eq!(movements(&conn, id), vec![(7, 7)]);
    }

    #[test]
    fn recompute_derives_stock_from_base_plus_movements() {
        let conn = test_db();
        let id = make_product(&conn, "P-5", 999);
        conn.execute(
            "UPDATE products SET stock_base = 10 WHERE id = ?1",
            params![id],
        )
        .unwrap();
        apply(&conn, id, -4, "Terjual", "Admin").unwrap();
        apply(&conn, id, 2, "Restok", "Admin").unwrap();
        assert_eq!(recompute(&conn, id).unwrap(), 8);
        assert_eq!(current_stock(&conn, id).unwrap(), Some(8));
    }

    #[test]
    fn derive_bases_fits_current_stock_and_history() {
        let conn = test_db();
        let id = make_product(&conn, "P-6", 0);
        apply(&conn, id, 5, "Stok awal", "Admin").unwrap();
        apply(&conn, id, -2, "Terjual", "Admin").unwrap();
        derive_bases(&conn).unwrap();
        let base: i64 = conn
            .query_row(
                "SELECT stock_base FROM products WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(base, 0);
        assert_eq!(recompute(&conn, id).unwrap(), 3);
    }
}
