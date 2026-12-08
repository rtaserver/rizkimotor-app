import { invoke } from "@tauri-apps/api/core";
import type { PaymentMethod } from "./sales";
import { reportBuckets } from "./reportPeriod";

export type ReportTotals = {
 revenue: number;
 transactions: number;
 items: number;
 discount: number;
 average: number;
};

export type ReportMethod = {
 method: PaymentMethod;
 count: number;
 total: number;
};

export type ReportDay = {
 date: string;
 revenue: number;
 count: number;
};

export type ReportProduct = {
 name: string;
 qty: number;
 revenue: number;
};

export type ReportRow = {
 id: number;
 invoice: string;
 createdAt: string;
 cashierName: string;
 customerName: string | null;
 method: PaymentMethod;
 total: number;
 discount: number;
 itemCount: number;
};

export type SalesReport = {
 from: string;
 to: string;
 totals: ReportTotals;
 methods: ReportMethod[];
 daily: ReportDay[];
 topProducts: ReportProduct[];
 rows: ReportRow[];
 truncated: boolean;
};

export type ResetOutcome = { sales: number; items: number; debts: number };

export const reportsApi = {
 salesReport: (from: string, to: string) =>
 invoke<SalesReport>("sales_report", { from, to }),
 rows: (from: string, to: string) =>
 invoke<ReportRow[]>("sales_report_rows", { from, to }),
 resetSalesHistory: () => invoke<ResetOutcome>("reset_sales_history"),
 saveCsv: (fileName: string, content: string) =>
 invoke<string>("save_report_csv", { fileName, content }),
 openFolder: (path: string) => invoke<void>("open_report_folder", { path }),
};

/// Excel dan LibreOffice menjalankan sel yang diawali `=`, `+`, `-`, `@`, tab,
/// atau CR sebagai formula. Sel teks semacam itu diawali apostrof agar dibaca
/// sebagai teks biasa; sel angka dibiarkan apa adanya supaya tetap berupa angka.
const FORMULA_PREFIX = /^[=+\-@\t\r]/;

const csvCell = (value: string | number | null) => {
 const text = value == null ? "" : String(value);
 const safe =
 typeof value === "string" && FORMULA_PREFIX.test(text) ? `'${text}` : text;
 if (/[;"\n\r]/.test(safe)) return `"${safe.replace(/"/g, '""')}"`;
 return safe;
};

function csvRows(rows: (string | number | null)[][]) {
 return rows.map((row) => row.map(csvCell).join(";")).join("\r\n");
}

export function buildSalesCsv(
 report: SalesReport,
 store: { name: string; address: string; phone: string },
) {
 const { buckets, monthly } = reportBuckets(report);
 const printed = new Date().toLocaleString("id-ID");
 const rows: (string | number | null)[][] = [
 ["Laporan Penjualan", store.name],
 ["Alamat", store.address],
 ["Telepon", store.phone],
 ["Periode", `${report.from} s/d ${report.to}`],
 ["Dicetak", printed],
 [],
 ["Ringkasan"],
 ["Omzet", report.totals.revenue],
 ["Transaksi", report.totals.transactions],
 ["Item terjual", report.totals.items],
 ["Diskon", report.totals.discount],
 ["Rata-rata per transaksi", report.totals.average],
 [],
 ["Metode pembayaran", "Transaksi", "Total"],
 ...report.methods.map((method) => [method.method, method.count, method.total]),
 [],
 ["Produk terlaris", "Terjual", "Omzet"],
 ...report.topProducts.map((product) => [product.name, product.qty, product.revenue]),
 [],
 [monthly ? "Rincian bulanan" : "Rincian harian", "Transaksi", "Omzet"],
 ...buckets.map((bucket) => [bucket.label, bucket.count, bucket.revenue]),
 [],
 ["Invoice", "Waktu", "Kasir", "Pelanggan", "Metode", "Item", "Total", "Diskon"],
 ...report.rows.map((row) => [
 row.invoice,
 row.createdAt,
 row.cashierName,
 row.customerName ?? "",
 row.method,
 row.itemCount,
 row.total,
 row.discount,
 ]),
 ];
 if (report.truncated) {
 rows.push([], ["Catatan", "Daftar transaksi dibatasi 1.000 baris terbaru."]);
 }
 return csvRows(rows);
}

const escapeHtml = (value: string) =>
 value
 .replace(/&/g, "&amp;")
 .replace(/</g, "&lt;")
 .replace(/>/g, "&gt;")
 .replace(/"/g, "&quot;");

const rupiah = (value: number) => `Rp ${value.toLocaleString("id-ID")}`;

const printTimestamp = (value: string) => {
 const date = new Date(value.replace(" ", "T"));
 if (Number.isNaN(date.getTime())) return value;
 return date.toLocaleString("id-ID", {
 day: "2-digit",
 month: "short",
 year: "numeric",
 hour: "2-digit",
 minute: "2-digit",
 });
};

export function printSalesReport(
 report: SalesReport,
 store: { name: string; address: string; phone: string },
) {
 const { buckets, monthly } = reportBuckets(report);
 const printed = new Date().toLocaleString("id-ID");
 const summaryRows = [
 ["Omzet", rupiah(report.totals.revenue)],
 ["Transaksi", String(report.totals.transactions)],
 ["Item terjual", String(report.totals.items)],
 ["Diskon", rupiah(report.totals.discount)],
 ["Rata-rata / transaksi", rupiah(report.totals.average)],
 ];
 const methodRows = report.methods
 .map((method) => `<tr><td>${escapeHtml(method.method)}</td><td class="num">${method.count}</td><td class="num">${rupiah(method.total)}</td></tr>`)
 .join("");
 const productRows = report.topProducts
 .map((product) => `<tr><td>${escapeHtml(product.name)}</td><td class="num">${product.qty}</td><td class="num">${rupiah(product.revenue)}</td></tr>`)
 .join("");
 const periodRows = buckets
 .map((bucket) => `<tr><td>${escapeHtml(bucket.label)}</td><td class="num">${bucket.count}</td><td class="num">${rupiah(bucket.revenue)}</td></tr>`)
 .join("");
 const saleRows = report.rows
 .map(
 (row) => `<tr>
 <td class="mono">${escapeHtml(row.invoice)}</td>
 <td class="mono small">${escapeHtml(printTimestamp(row.createdAt))}</td>
 <td>${escapeHtml(row.cashierName)}</td>
 <td>${row.customerName ? escapeHtml(row.customerName) : "—"}</td>
 <td>${escapeHtml(row.method)}</td>
 <td class="num">${row.itemCount}</td>
 <td class="num">${rupiah(row.total)}</td>
 </tr>`,
 )
 .join("");

 const html = `<!doctype html>
<html lang="id"><head><meta charset="utf-8"><title>Laporan Penjualan ${escapeHtml(store.name)}</title>
<style>
@page { size: A4; margin: 12mm; }
* { box-sizing: border-box; }
body { margin: 0; font-family: "Segoe UI", Arial, sans-serif; color: #111; font-size: 9.5pt; }
header { display: flex; justify-content: space-between; gap: 12mm; border-bottom: 1.4pt solid #111; padding-bottom: 4mm; }
header h1 { margin: 0; font-size: 15pt; letter-spacing: -0.2pt; }
header p { margin: 1mm 0 0; font-size: 8.6pt; color: #444; }
header .meta { text-align: right; font-size: 8.4pt; color: #444; white-space: nowrap; }
h2 { font-size: 10.5pt; margin: 6mm 0 2mm; }
.summary { display: grid; grid-template-columns: repeat(5, 1fr); gap: 2.5mm; margin-top: 4mm; }
.summary div { border: 0.6pt solid #bbb; border-radius: 1.5mm; padding: 2.5mm; }
.summary span { display: block; font-size: 7.6pt; color: #555; }
.summary strong { display: block; margin-top: 1mm; font-size: 10pt; }
.cols { display: grid; grid-template-columns: 1fr 1fr; gap: 6mm; }
table { width: 100%; border-collapse: collapse; }
th { text-align: left; font-size: 7.8pt; text-transform: uppercase; letter-spacing: 0.35pt; color: #444; border-bottom: 1pt solid #111; padding: 1.6mm 1.4mm; }
td { padding: 1.5mm 1.4mm; border-bottom: 0.5pt solid #ddd; vertical-align: top; }
tbody tr:nth-child(even) { background: #f6f5f2; }
.num { text-align: right; white-space: nowrap; }
.mono { font-family: "Consolas", monospace; font-size: 8.4pt; }
.small { font-size: 7.8pt; }
.note { margin-top: 3mm; font-size: 8pt; color: #555; }
thead { display: table-header-group; }
tr { break-inside: avoid; }
</style></head><body>
<header>
 <div>
 <h1>${escapeHtml(store.name)}</h1>
 <p>${escapeHtml(store.address)}</p>
 <p>${escapeHtml(store.phone)}</p>
 </div>
 <div class="meta">
 <strong>LAPORAN PENJUALAN</strong><br/>
 Periode: ${escapeHtml(report.from)} s/d ${escapeHtml(report.to)}<br/>
 Dicetak: ${escapeHtml(printed)}
 </div>
</header>

<div class="summary">
 ${summaryRows.map(([label, value]) => `<div><span>${escapeHtml(label)}</span><strong>${escapeHtml(value)}</strong></div>`).join("")}
</div>

<div class="cols">
 <section>
 <h2>Metode Pembayaran</h2>
 <table><thead><tr><th>Metode</th><th class="num">Transaksi</th><th class="num">Total</th></tr></thead>
 <tbody>${methodRows || '<tr><td colspan="3">Belum ada transaksi.</td></tr>'}</tbody></table>
 </section>
 <section>
 <h2>Produk Terlaris</h2>
 <table><thead><tr><th>Produk</th><th class="num">Terjual</th><th class="num">Omzet</th></tr></thead>
 <tbody>${productRows || '<tr><td colspan="3">Belum ada penjualan.</td></tr>'}</tbody></table>
 </section>
</div>

<h2>${monthly ? "Rincian Bulanan" : "Rincian Harian"}</h2>
<table><thead><tr><th>${monthly ? "Bulan" : "Tanggal"}</th><th class="num">Transaksi</th><th class="num">Omzet</th></tr></thead>
<tbody>${periodRows || '<tr><td colspan="3">Belum ada transaksi.</td></tr>'}</tbody></table>

<h2>Daftar Transaksi</h2>
<table><thead><tr><th>Invoice</th><th>Waktu</th><th>Kasir</th><th>Pelanggan</th><th>Metode</th><th class="num">Item</th><th class="num">Total</th></tr></thead>
<tbody>${saleRows || '<tr><td colspan="7">Belum ada transaksi pada periode ini.</td></tr>'}</tbody></table>
${report.truncated ? '<p class="note">Daftar transaksi dibatasi 1.000 baris terbaru. Gunakan ekspor CSV untuk data lengkap sesuai batas tersebut.</p>' : ""}
</body></html>`;

 const frame = document.createElement("iframe");
 frame.style.position = "fixed";
 frame.style.right = "0";
 frame.style.bottom = "0";
 frame.style.width = "0";
 frame.style.height = "0";
 frame.style.border = "0";
 document.body.appendChild(frame);
 const doc = frame.contentDocument;
 if (!doc) {
 frame.remove();
 return;
 }
 doc.open();
 doc.write(html);
 doc.close();
 window.setTimeout(() => {
 frame.contentWindow?.focus();
 frame.contentWindow?.print();
 window.setTimeout(() => frame.remove(), 800);
 }, 250);
}