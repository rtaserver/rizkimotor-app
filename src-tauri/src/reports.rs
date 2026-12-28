use crate::auth::{AppState, MANAGERS, OWNER, require_role};
use rusqlite::{Connection, params};
use serde::Serialize;
#[cfg(not(mobile))]
use std::path::Path;
use std::path::PathBuf;
#[cfg(not(mobile))]
use std::process::Command;
use tauri::State;

const ROW_LIMIT: i64 = 1000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportTotals {
    pub revenue: i64,
    pub transactions: i64,
    pub items: i64,
    pub discount: i64,
    pub average: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportMethod {
    pub method: String,
    pub count: i64,
    pub total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDay {
    pub date: String,
    pub revenue: i64,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportProduct {
    pub name: String,
    pub qty: i64,
    pub revenue: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRow {
    pub id: i64,
    pub invoice: String,
    pub created_at: String,
    pub cashier_name: String,
    pub customer_name: Option<String>,
    pub method: String,
    pub total: i64,
    pub discount: i64,
    pub item_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReport {
    pub from: String,
    pub to: String,
    pub totals: ReportTotals,
    pub methods: Vec<ReportMethod>,
    pub daily: Vec<ReportDay>,
    pub top_products: Vec<ReportProduct>,
    pub rows: Vec<ReportRow>,
    pub truncated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetOutcome {
    pub sales: i64,
    pub items: i64,
    pub debts: i64,
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

pub(crate) fn clean_date(value: &str) -> Result<String, String> {
    let value = value.trim();
    let shape_ok = value.len() == 10
        && value.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    let date_ok = shape_ok
        && value[..4]
            .parse::<i32>()
            .ok()
            .zip(value[5..7].parse::<u32>().ok())
            .zip(value[8..10].parse::<u32>().ok())
            .is_some_and(|((year, month), day)| {
                (1900..=9999).contains(&year)
                    && (1..=12).contains(&month)
                    && (1..=days_in_month(year, month)).contains(&day)
            });
    if !date_ok {
        return Err("Format tanggal tidak valid.".into());
    }
    Ok(value.to_string())
}
fn load_rows(
    conn: &Connection,
    from: &str,
    to: &str,
    limit: i64,
) -> Result<Vec<ReportRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.invoice, s.created_at, s.cashier_name, c.name,
 s.payment_method, s.total, s.discount,
 (SELECT COALESCE(SUM(qty), 0) FROM sale_items i WHERE i.sale_id = s.id)
 FROM sales s LEFT JOIN customers c ON c.id = s.customer_id
 WHERE s.created_at >= ?1 AND s.created_at < date(?2, '+1 day')
 ORDER BY s.id DESC LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;
    stmt.query_map(params![from, to, limit], |r| {
        Ok(ReportRow {
            id: r.get(0)?,
            invoice: r.get(1)?,
            created_at: r.get(2)?,
            cashier_name: r.get(3)?,
            customer_name: r.get(4)?,
            method: r.get(5)?,
            total: r.get(6)?,
            discount: r.get(7)?,
            item_count: r.get(8)?,
        })
    })
    .map_err(|e| e.to_string())?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(|e| e.to_string())
}

fn build_report(conn: &Connection, from: &str, to: &str) -> Result<SalesReport, String> {
    let from = clean_date(from)?;
    let to = clean_date(to)?;
    if from > to {
        return Err("Tanggal awal harus sebelum tanggal akhir.".into());
    }

    // Rentang `created_at >= awal AND < hari berikutnya` memakai indeks
    // idx_sales_created, sedangkan `date(created_at) BETWEEN` memaksa
    // pemindaian seluruh tabel setiap laporan dibuka.
    let (revenue, transactions, discount): (i64, i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(total), 0), COUNT(*), COALESCE(SUM(discount), 0)
             FROM sales WHERE created_at >= ?1 AND created_at < date(?2, '+1 day')",
            params![from, to],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| e.to_string())?;
    let items: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(i.qty), 0) FROM sale_items i
             JOIN sales s ON s.id = i.sale_id
             WHERE s.created_at >= ?1 AND s.created_at < date(?2, '+1 day')",
            params![from, to],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let average = if transactions > 0 {
        revenue / transactions
    } else {
        0
    };

    let mut stmt = conn
        .prepare(
            "SELECT payment_method, COUNT(*), COALESCE(SUM(total), 0)
 FROM sales WHERE created_at >= ?1 AND created_at < date(?2, '+1 day')
 GROUP BY payment_method ORDER BY SUM(total) DESC",
        )
        .map_err(|e| e.to_string())?;
    let methods = stmt
        .query_map(params![from, to], |r| {
            Ok(ReportMethod {
                method: r.get(0)?,
                count: r.get(1)?,
                total: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT date(created_at), COALESCE(SUM(total), 0), COUNT(*)
 FROM sales WHERE created_at >= ?1 AND created_at < date(?2, '+1 day')
 GROUP BY date(created_at) ORDER BY date(created_at)",
        )
        .map_err(|e| e.to_string())?;
    let daily = stmt
        .query_map(params![from, to], |r| {
            Ok(ReportDay {
                date: r.get(0)?,
                revenue: r.get(1)?,
                count: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT i.name, SUM(i.qty), SUM(i.line_total) FROM sale_items i
 JOIN sales s ON s.id = i.sale_id
 WHERE s.created_at >= ?1 AND s.created_at < date(?2, '+1 day')
 GROUP BY i.name ORDER BY SUM(i.qty) DESC, SUM(i.line_total) DESC LIMIT 8",
        )
        .map_err(|e| e.to_string())?;
    let top_products = stmt
        .query_map(params![from, to], |r| {
            Ok(ReportProduct {
                name: r.get(0)?,
                qty: r.get(1)?,
                revenue: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let rows = load_rows(conn, &from, &to, ROW_LIMIT)?;

    Ok(SalesReport {
        from,
        to,
        totals: ReportTotals {
            revenue,
            transactions,
            items,
            discount,
            average,
        },
        methods,
        daily,
        top_products,
        truncated: rows.len() as i64 == ROW_LIMIT && transactions > ROW_LIMIT,
        rows,
    })
}

fn reset_history(conn: &mut Connection) -> Result<ResetOutcome, String> {
    let unpaid: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM debts WHERE status <> 'PAID'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if unpaid > 0 {
        return Err(format!(
            "Masih ada {unpaid} utang belum lunas. Selesaikan utang piutang sebelum reset riwayat."
        ));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let items = tx
        .execute("DELETE FROM sale_items", [])
        .map_err(|e| e.to_string())? as i64;
    let sales = tx
        .execute("DELETE FROM sales", [])
        .map_err(|e| e.to_string())? as i64;
    let debts = tx
        .execute("DELETE FROM debts", [])
        .map_err(|e| e.to_string())? as i64;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(ResetOutcome {
        sales,
        items,
        debts,
    })
}

#[tauri::command]
pub fn sales_report(
    state: State<AppState>,
    from: String,
    to: String,
) -> Result<SalesReport, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    build_report(&conn, &from, &to)
}

#[tauri::command]
pub fn sales_report_rows(
    state: State<AppState>,
    from: String,
    to: String,
) -> Result<Vec<ReportRow>, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let from = clean_date(&from)?;
    let to = clean_date(&to)?;
    if from > to {
        return Err("Tanggal awal harus sebelum tanggal akhir.".into());
    }
    load_rows(&conn, &from, &to, -1)
}

#[tauri::command]
pub fn reset_sales_history(state: State<AppState>) -> Result<ResetOutcome, String> {
    require_role(&state, OWNER)?;
    let mut conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    reset_history(&mut conn)
}

/// Folder laporan di folder data aplikasi (Android tidak memiliki folder Dokumen pengguna).
#[cfg(mobile)]
fn reports_dir(state: &AppState) -> Result<PathBuf, String> {
    let dir = state
        .config_path
        .parent()
        .ok_or("Folder data aplikasi tidak ditemukan.")?
        .join("Laporan");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Folder laporan tidak dapat dibuat: {e}"))?;
    Ok(dir)
}

/// Folder laporan di Dokumen pengguna, dengan cadangan di folder data aplikasi.
/// Cadangan memakai folder data aplikasi agar tetap bekerja di Windows, macOS,
/// dan Linux (APPDATA hanya ada di Windows).
#[cfg(not(mobile))]
fn reports_dir(state: &AppState) -> Result<PathBuf, String> {
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let preferred = Path::new(&home)
            .join("Documents")
            .join("RIZKI MOTOR")
            .join("Laporan");
        if std::fs::create_dir_all(&preferred).is_ok() {
            return Ok(preferred);
        }
    }
    let fallback = state
        .config_path
        .parent()
        .ok_or("Folder data aplikasi tidak ditemukan.")?
        .join("Laporan");
    std::fs::create_dir_all(&fallback)
        .map_err(|e| format!("Folder laporan tidak dapat dibuat: {e}"))?;
    Ok(fallback)
}

fn safe_file_name(value: &str) -> Result<String, String> {
    let name = value.trim();
    let valid = !name.is_empty()
        && name.len() <= 120
        && name.to_ascii_lowercase().ends_with(".csv")
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')'));
    if !valid {
        return Err("Nama berkas laporan tidak valid.".into());
    }
    Ok(name.to_string())
}

#[tauri::command]
pub fn save_report_csv(
    state: State<AppState>,
    file_name: String,
    content: String,
) -> Result<String, String> {
    require_role(&state, MANAGERS)?;
    let name = safe_file_name(&file_name)?;
    if content.len() > 20_000_000 {
        return Err("Isi laporan terlalu besar.".into());
    }
    let path = reports_dir(&state)?.join(name);
    let body = format!("\u{feff}{content}");
    std::fs::write(&path, body).map_err(|e| format!("Laporan gagal disimpan: {e}"))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_report_folder(state: State<AppState>, path: String) -> Result<(), String> {
    require_role(&state, MANAGERS)?;
    #[cfg(mobile)]
    {
        let _ = path;
        return Err("Membuka folder hanya tersedia di aplikasi desktop.".into());
    }
    #[cfg(not(mobile))]
    open_report_in_explorer(&state, &path)
}

#[cfg(not(mobile))]
fn open_report_in_explorer(state: &AppState, path: &str) -> Result<(), String> {
    let dir = reports_dir(state)?
        .canonicalize()
        .map_err(|e| format!("Folder laporan tidak ditemukan: {e}"))?;
    let target = PathBuf::from(path)
        .canonicalize()
        .map_err(|_| "Berkas laporan tidak ditemukan.".to_string())?;
    if !target.starts_with(&dir) {
        return Err("Berkas berada di luar folder laporan.".into());
    }
    // explorer.exe hanya ada di Windows. macOS dan Linux memakai perintahnya
    // sendiri supaya tombol "Buka folder" bekerja di semua platform desktop.
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        command.arg("/select,").arg(&target);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg("-R").arg(&target);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        // xdg-open tidak bisa memilih berkas, jadi buka folder laporannya.
        let mut command = Command::new("xdg-open");
        command.arg(target.parent().unwrap_or(&target));
        command
    };
    command
        .spawn()
        .map_err(|e| format!("Folder tidak dapat dibuka: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::sales::init_schema(&conn).unwrap();
        crate::debts::init_schema(&conn).unwrap();
        crate::customers::init_schema(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO sales
             (invoice, cashier_id, cashier_name, subtotal, total, paid, change, method, payment_method, created_at)
             VALUES
             ('INV-A', 1, 'Rizki', 100000, 100000, 100000, 0, 'tunai', 'tunai', '2026-12-01 10:00:00'),
             ('INV-B', 1, 'Dewi', 60000, 50000, 50000, 0, 'qris', 'qris', '2026-12-02 11:00:00');
             INSERT INTO sale_items (sale_id, product_id, code, name, price, qty, line_total) VALUES
             (1, 1, 'A', 'Kampas Rem', 50000, 2, 100000),
             (2, 2, 'B', 'Oli Mesin', 50000, 1, 50000);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn report_groups_totals_and_products() {
        let conn = seed();
        let report = build_report(&conn, "2026-12-01", "2026-12-31").unwrap();
        assert_eq!(report.totals.transactions, 2);
        assert_eq!(report.totals.revenue, 150_000);
        assert_eq!(report.totals.items, 3);
        assert_eq!(report.totals.average, 75_000);
        assert_eq!(report.methods.len(), 2);
        assert_eq!(report.daily.len(), 2);
        assert_eq!(report.top_products[0].name, "Kampas Rem");
        assert_eq!(report.rows.len(), 2);
        assert_eq!(
            load_rows(&conn, "2026-12-01", "2026-12-31", -1)
                .unwrap()
                .len(),
            2
        );
        assert!(!report.truncated);
        assert!(build_report(&conn, "2026-12-31", "2026-12-01").is_err());
        assert!(build_report(&conn, "2026-02-30", "2026-03-01").is_err());
        assert!(build_report(&conn, "2024-02-29", "2024-03-01").is_ok());
    }

    #[test]
    fn reset_is_blocked_by_unpaid_debt() {
        let mut conn = seed();
        conn.execute(
            "INSERT INTO debts (transaction_id, customer_id, amount, paid, status)
             VALUES (2, 1, 50000, 0, 'UNPAID')",
            [],
        )
        .unwrap();
        assert!(reset_history(&mut conn).is_err());
        let sales: i64 = conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sales, 2);
    }

    #[test]
    fn reset_clears_sales_and_paid_debts() {
        let mut conn = seed();
        conn.execute(
            "INSERT INTO debts (transaction_id, customer_id, amount, paid, status)
             VALUES (1, 1, 100000, 100000, 'PAID')",
            [],
        )
        .unwrap();
        let outcome = reset_history(&mut conn).unwrap();
        assert_eq!(outcome.sales, 2);
        assert_eq!(outcome.items, 2);
        assert_eq!(outcome.debts, 1);
        for table in ["sales", "sale_items", "debts"] {
            let count: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 0, "{table} should be empty");
        }
    }

    #[test]
    fn report_file_name_is_validated() {
        assert!(safe_file_name("Laporan 2026-12.csv").is_ok());
        assert!(safe_file_name("../rahasia.csv").is_err());
        assert!(safe_file_name("laporan.txt").is_err());
    }
}
