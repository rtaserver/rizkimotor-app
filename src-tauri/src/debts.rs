use crate::auth::{AppState, MANAGERS, require_role};
use crate::printer::{self, Receipt, ReceiptDebt, ReceiptItem};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::{AppHandle, State};

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS debts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            transaction_id INTEGER NOT NULL UNIQUE,
            customer_id INTEGER NOT NULL,
            amount INTEGER NOT NULL CHECK (amount > 0),
            paid INTEGER NOT NULL DEFAULT 0 CHECK (paid >= 0),
            status TEXT NOT NULL DEFAULT 'UNPAID'
                CHECK (status IN ('UNPAID', 'PARTIAL', 'PAID')),
            due_date TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE INDEX IF NOT EXISTS idx_debts_status ON debts(status);
        CREATE INDEX IF NOT EXISTS idx_debts_customer ON debts(customer_id);",
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtItem {
    pub name: String,
    pub code: String,
    pub qty: i64,
    pub price: i64,
    pub line_total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Debt {
    pub id: i64,
    pub transaction_id: i64,
    pub invoice: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub amount: i64,
    pub paid: i64,
    pub status: String,
    pub due_date: Option<String>,
    pub created_at: String,
    pub transaction_total: i64,
    pub transaction_paid: i64,
    pub items: Vec<DebtItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtSummary {
    pub outstanding: i64,
    pub unpaid_count: i64,
    pub partial_count: i64,
    pub paid_count: i64,
}

fn row_to_debt(row: &rusqlite::Row) -> rusqlite::Result<Debt> {
    Ok(Debt {
        id: row.get(0)?,
        transaction_id: row.get(1)?,
        invoice: row.get(2)?,
        customer_id: row.get(3)?,
        customer_name: row.get(4)?,
        customer_phone: row.get(5)?,
        amount: row.get(6)?,
        paid: row.get(7)?,
        status: row.get(8)?,
        due_date: row.get(9)?,
        created_at: row.get(10)?,
        transaction_total: row.get(11)?,
        transaction_paid: row.get(12)?,
        items: Vec::new(),
    })
}

const DEBT_SELECT: &str =
    "SELECT d.id, d.transaction_id, s.invoice, d.customer_id, c.name, c.phone,
    d.amount, d.paid, d.status, d.due_date, d.created_at, s.total, s.paid
    FROM debts d
    JOIN customers c ON c.id = d.customer_id
    JOIN sales s ON s.id = d.transaction_id";

fn load_items(conn: &Connection, debt: &mut Debt) -> Result<(), String> {
    let mut stmt = conn
        .prepare(
            "SELECT name, code, qty, price, line_total FROM sale_items
             WHERE sale_id = ?1 ORDER BY id",
        )
        .map_err(|e| e.to_string())?;
    debt.items = stmt
        .query_map(params![debt.transaction_id], |r| {
            Ok(DebtItem {
                name: r.get(0)?,
                code: r.get(1)?,
                qty: r.get(2)?,
                price: r.get(3)?,
                line_total: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn get_debt(conn: &Connection, id: i64) -> Result<Debt, String> {
    let mut debt = conn
        .query_row(
            &format!("{DEBT_SELECT} WHERE d.id = ?1"),
            params![id],
            row_to_debt,
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Utang tidak ditemukan.".to_string())?;
    load_items(conn, &mut debt)?;
    Ok(debt)
}

/// Mencatat pembayaran utang dan memperbarui statusnya.
fn pay_debt_row(conn: &Connection, id: i64, amount: i64) -> Result<Debt, String> {
    let debt = get_debt(conn, id)?;
    if amount <= 0 {
        return Err("Nominal pembayaran harus lebih dari nol.".into());
    }
    let remaining = debt.amount - debt.paid;
    if remaining <= 0 {
        return Err("Utang ini sudah lunas.".into());
    }
    if amount > remaining {
        return Err(format!("Nominal melebihi sisa utang ({remaining})."));
    }
    let new_paid = debt.paid + amount;
    let status = if new_paid >= debt.amount {
        "PAID"
    } else {
        "PARTIAL"
    };
    conn.execute(
        "UPDATE debts SET paid = ?1, status = ?2, updated_at = datetime('now', 'localtime')
         WHERE id = ?3",
        params![new_paid, status, id],
    )
    .map_err(|e| e.to_string())?;
    get_debt(conn, id)
}

#[tauri::command]
pub fn list_debts(
    state: State<AppState>,
    status: Option<String>,
    search: Option<String>,
) -> Result<Vec<Debt>, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let mut sql = format!("{DEBT_SELECT} WHERE 1 = 1");
    let mut args: Vec<String> = Vec::new();
    if let Some(filter) = status.filter(|s| !s.trim().is_empty()) {
        let filter = filter.trim().to_uppercase();
        if !matches!(filter.as_str(), "UNPAID" | "PARTIAL" | "PAID") {
            return Err("Status utang tidak dikenal.".into());
        }
        sql.push_str(" AND d.status = ?");
        args.push(filter);
    }
    if let Some(query) = search.filter(|s| !s.trim().is_empty()) {
        sql.push_str(" AND (c.name LIKE ? OR s.invoice LIKE ?)");
        let pattern = format!("%{}%", query.trim());
        args.push(pattern.clone());
        args.push(pattern);
    }
    sql.push_str(" ORDER BY d.id DESC LIMIT 200");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let refs: Vec<&dyn rusqlite::ToSql> = args
        .iter()
        .map(|value| value as &dyn rusqlite::ToSql)
        .collect();
    let mut debts = stmt
        .query_map(refs.as_slice(), row_to_debt)
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    for debt in &mut debts {
        load_items(&conn, debt)?;
    }
    Ok(debts)
}

#[tauri::command]
pub fn debt_summary(state: State<AppState>) -> Result<DebtSummary, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    let (outstanding, unpaid_count, partial_count, paid_count) = conn
        .query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN status != 'PAID' THEN amount - paid ELSE 0 END), 0),
                SUM(CASE WHEN status = 'UNPAID' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'PARTIAL' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'PAID' THEN 1 ELSE 0 END)
             FROM debts",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                ))
            },
        )
        .map_err(|e| e.to_string())?;
    Ok(DebtSummary {
        outstanding,
        unpaid_count,
        partial_count,
        paid_count,
    })
}

#[tauri::command]
pub fn pay_debt(state: State<AppState>, id: i64, amount: i64) -> Result<Debt, String> {
    require_role(&state, MANAGERS)?;
    let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
    pay_debt_row(&conn, id, amount)
}

#[tauri::command]
pub async fn print_debt_receipt(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), String> {
    require_role(&state, MANAGERS)?;
    // Database dikunci hanya saat membaca data, agar tidak tertahan selama mencetak.
    let (profile, bytes) = {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        let debt = get_debt(&conn, id)?;
        let profile = crate::settings::load(&conn);
        let bytes = printer::render(&build_debt_receipt(&debt, &profile));
        (profile, bytes)
    };
    printer::print(&app, &profile, &bytes).await.map(|_| ())
}

fn build_debt_receipt(debt: &Debt, profile: &crate::settings::Settings) -> Receipt {
    Receipt {
        logo: profile.receipt_logo,
        store_name: profile.store_name.clone(),
        store_address: profile.store_address.clone(),
        store_phone: profile.store_phone.clone(),
        footer: profile.receipt_footer.clone(),
        invoice: debt.invoice.clone(),
        date: debt.created_at.clone(),
        cashier: String::new(),
        customer: debt.customer_name.clone(),
        method: "Utang".into(),
        price_type: String::new(),
        items: debt
            .items
            .iter()
            .map(|item| ReceiptItem {
                name: item.name.clone(),
                qty: item.qty,
                price: item.price,
                total: item.line_total,
            })
            .collect(),
        subtotal: debt.transaction_total,
        discount: 0,
        total: debt.transaction_total,
        paid: debt.transaction_paid,
        change: 0,
        debt: Some(ReceiptDebt {
            amount: debt.amount,
            paid: debt.paid,
            remaining: (debt.amount - debt.paid).max(0),
        }),
        width: printer::char_width(profile.paper_width),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT, phone TEXT);
             CREATE TABLE sales (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                invoice TEXT, customer_id INTEGER, total INTEGER, paid INTEGER,
                cashier_id INTEGER
             );
             CREATE TABLE sale_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sale_id INTEGER, name TEXT, code TEXT, qty INTEGER,
                price INTEGER, line_total INTEGER
             );",
        )
        .unwrap();
        init_schema(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO customers (id, name, phone) VALUES (1, 'Budi', '0812');
             INSERT INTO sales (id, invoice, customer_id, total, paid, cashier_id)
                VALUES (1, 'INV-1', 1, 100000, 20000, 2);
             INSERT INTO sale_items (sale_id, name, code, qty, price, line_total)
                VALUES (1, 'Oli', 'OL-1', 2, 50000, 100000);
             INSERT INTO debts (transaction_id, customer_id, amount, paid, status)
                VALUES (1, 1, 80000, 0, 'UNPAID');",
        )
        .unwrap();
        conn
    }

    #[test]
    fn partial_payment_updates_status() {
        let conn = test_db();
        let debt = pay_debt_row(&conn, 1, 30_000).unwrap();
        assert_eq!(debt.paid, 30_000);
        assert_eq!(debt.status, "PARTIAL");
        assert_eq!(debt.items.len(), 1);
        assert_eq!(debt.items[0].name, "Oli");

        let paid = pay_debt_row(&conn, 1, 50_000).unwrap();
        assert_eq!(paid.paid, 80_000);
        assert_eq!(paid.status, "PAID");
    }

    #[test]
    fn rejects_overpayment_and_zero() {
        let conn = test_db();
        assert!(pay_debt_row(&conn, 1, 0).is_err());
        assert!(pay_debt_row(&conn, 1, 90_000).is_err());
    }
}
