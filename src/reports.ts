import { invoke } from "@tauri-apps/api/core";
import { formatRupiahPlain } from "./format";
import { escapeHtml, printHiddenFrame } from "./html";
import type { PaymentMethod } from "./sales";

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

export type ReportPreset = "week" | "month" | "year";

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

const pad = (value: number) => String(value).padStart(2, "0");

export function isoDate(date: Date) {
 return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function startOfDay(date: Date) {
 return new Date(date.getFullYear(), date.getMonth(), date.getDate());
}

export function addDays(date: Date, days: number) {
 const next = new Date(date);
 next.setDate(next.getDate() + days);
 return next;
}

export function presetRange(preset: ReportPreset, today = new Date()) {
 const base = startOfDay(today);
 if (preset === "week") {
 const weekday = (base.getDay() + 6) % 7;
 const from = addDays(base, -weekday);
 return { from: isoDate(from), to: isoDate(addDays(from, 6)) };
 }
 if (preset === "month") {
 const from = new Date(base.getFullYear(), base.getMonth(), 1);
 const to = new Date(base.getFullYear(), base.getMonth() + 1, 0);
 return { from: isoDate(from), to: isoDate(to) };
 }
 const from = new Date(base.getFullYear(), 0, 1);
 const to = new Date(base.getFullYear(), 11, 31);
 return { from: isoDate(from), to: isoDate(to) };
}

export function parseIsoDate(value: string) {
 return new Date(`${value}T00:00:00`);
}

export function formatReportDate(value: string, long = false) {
 const date = parseIsoDate(value);
 if (Number.isNaN(date.getTime())) return value;
 return date.toLocaleDateString("id-ID", long
 ? { weekday: "long", day: "numeric", month: "long", year: "numeric" }
 : { day: "numeric", month: "short", year: "numeric" });
}

export function periodLabel(report: SalesReport) {
 if (report.from === report.to) return formatReportDate(report.from, true);
 return `${formatReportDate(report.from, true)} – ${formatReportDate(report.to, true)}`;
}

export type ReportBucket = { key: string; label: string; revenue: number; count: number };

/// Rentang panjang diringkas per bulan agar grafik tetap terbaca.
export function reportBuckets(report: SalesReport): { buckets: ReportBucket[]; monthly: boolean } {
 const from = parseIsoDate(report.from);
 const to = parseIsoDate(report.to);
 const span = Math.round((to.getTime() - from.getTime()) / 86_400_000) + 1;
 const byDate = new Map(report.daily.map((point) => [point.date, point]));

 if (span <= 31) {
 const buckets: ReportBucket[] = [];
 for (let index = 0; index < span; index += 1) {
 const date = addDays(from, index);
 const key = isoDate(date);
 const point = byDate.get(key);
 buckets.push({
 key,
 label: date.toLocaleDateString("id-ID", { day: "2-digit", month: "short" }),
 revenue: point?.revenue ?? 0,
 count: point?.count ?? 0,
 });
 }
 return { monthly: false, buckets };
 }

 const byMonth = new Map<string, ReportBucket>();
 for (const point of report.daily) {
 const key = point.date.slice(0, 7);
 const current = byMonth.get(key);
 if (current) {
 current.revenue += point.revenue;
 current.count += point.count;
 } else {
 byMonth.set(key, {
 key,
 label: parseIsoDate(`${key}-01`).toLocaleDateString("id-ID", {
 month: "short",
 year: "numeric",
 }),
 revenue: point.revenue,
 count: point.count,
 });
 }
 }
 const buckets: ReportBucket[] = [];
 const cursor = new Date(from.getFullYear(), from.getMonth(), 1);
 const end = new Date(to.getFullYear(), to.getMonth(), 1);
 while (cursor <= end) {
 const key = isoDate(cursor).slice(0, 7);
 buckets.push(
 byMonth.get(key) ?? {
 key,
 label: cursor.toLocaleDateString("id-ID", { month: "short", year: "numeric" }),
 revenue: 0,
 count: 0,
 },
 );
 cursor.setMonth(cursor.getMonth() + 1);
 }
 return { monthly: true, buckets };
}

const csvCell = (value: string | number | null) => {
 const text = value == null ? "" : String(value);
 if (/[;"\n\r]/.test(text)) return `"${text.replace(/"/g, '""')}"`;
 return text;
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

const rupiah = formatRupiahPlain;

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

 printHiddenFrame(html);
}