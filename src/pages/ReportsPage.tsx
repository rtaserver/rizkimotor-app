import { useCallback, useEffect, useRef, useState } from "react";
import { humanError } from "../errors";
import {
 IconChart,
 IconDownload,
 IconPrint,
 IconReceipt,
 IconRefresh,
} from "../icons";
import { formatRupiah } from "../products";
import { PAYMENT_LABEL } from "../sales";
import { settingsApi, type Settings } from "../settings";
import {
 buildSalesCsv,
 printSalesReport,
 reportsApi,
 type SalesReport,
} from "../reports";
import {
 formatReportDate,
 periodLabel,
 presetRange,
 reportBuckets,
 type ReportPreset,
} from "../reportPeriod";
import { ErrorState, formatDateTime, useToast } from "../ui";
import { isMobilePlatform } from "../platform";

type PresetKey = ReportPreset | "custom";

const PRESETS: { key: ReportPreset; label: string; hint: string }[] = [
 { key: "week", label: "Mingguan", hint: "Senin – Minggu" },
 { key: "month", label: "Bulanan", hint: "Awal – akhir bulan" },
 { key: "year", label: "Tahunan", hint: "Januari – Desember" },
];

const initial = presetRange("month");
const FALLBACK_STORE = { name: "RIZKI MOTOR", address: "", phone: "" };

async function withAllRows(report: SalesReport) {
 if (!report.truncated) return report;
 const rows = await reportsApi.rows(report.from, report.to);
 return { ...report, rows, truncated: false };
}

function storeOf(settings: Settings | null) {
 if (!settings) return FALLBACK_STORE;
 return { name: settings.storeName, address: settings.storeAddress, phone: settings.storePhone };
}

export default function ReportsPage() {
 const toast = useToast();
 const [preset, setPreset] = useState<PresetKey>("month");
 const [from, setFrom] = useState(initial.from);
 const [to, setTo] = useState(initial.to);
 const [report, setReport] = useState<SalesReport | null>(null);
 const [settings, setSettings] = useState<Settings | null>(null);
 const [loading, setLoading] = useState(true);
 const [error, setError] = useState<string | null>(null);
 const [busy, setBusy] = useState<"export" | "print" | null>(null);
 const [savedPath, setSavedPath] = useState<string | null>(null);
 const requestId = useRef(0);

 const dateError = from && to && from > to ? "Tanggal awal harus sebelum tanggal akhir." : null;

 const load = useCallback(() => {
 if (!from || !to || from > to) return;
 const id = ++requestId.current;
 setSavedPath(null);
 setLoading(true);
 setError(null);
 reportsApi
 .salesReport(from, to)
 .then((next) => {
 if (id === requestId.current) setReport(next);
 })
 .catch((err) => {
 if (id === requestId.current) setError(humanError(err));
 })
 .finally(() => {
 if (id === requestId.current) setLoading(false);
 });
 }, [from, to]);

 useEffect(() => {
 const timer = window.setTimeout(load, 180);
 return () => window.clearTimeout(timer);
 }, [load]);

 useEffect(() => {
 settingsApi.get().then(setSettings).catch(() => undefined);
 }, []);

 const choosePreset = (next: ReportPreset) => {
 const range = presetRange(next);
 setPreset(next);
 setFrom(range.from);
 setTo(range.to);
 setSavedPath(null);
 };

 const changeDate = (which: "from" | "to", value: string) => {
 setPreset("custom");
 setSavedPath(null);
 if (which === "from") setFrom(value);
 else setTo(value);
 };

 const exportCsv = async () => {
 if (!report || report.totals.transactions === 0) return;
 setBusy("export");
 try {
 const full = await withAllRows(report);
 const content = buildSalesCsv(full, storeOf(settings));
 const name = `Laporan Penjualan ${report.from} - ${report.to}.csv`;
 const path = await reportsApi.saveCsv(name, content);
 setSavedPath(path);
 toast("success", "Laporan berhasil disimpan.");
 } catch (err) {
 toast("error", humanError(err));
 } finally {
 setBusy(null);
 }
 };

 const printReport = async () => {
 if (!report || report.totals.transactions === 0) return;
 setBusy("print");
 try {
 const full = await withAllRows(report);
 printSalesReport(full, storeOf(settings));
 toast("info", "Dialog cetak dibuka. Pilih printer atau Simpan sebagai PDF.");
 } catch (err) {
 toast("error", humanError(err));
 } finally {
 setBusy(null);
 }
 };

 const openFolder = async () => {
 if (!savedPath) return;
 try {
 await reportsApi.openFolder(savedPath);
 } catch (err) {
 toast("error", humanError(err));
 }
 };

 const buckets = report ? reportBuckets(report) : null;
 const maxBucket = buckets ? Math.max(1, ...buckets.buckets.map((bucket) => bucket.revenue)) : 1;

 return (
 <div className="page reports-page">
 <header className="page-head">
 <div>
 <h1>Laporan</h1>
 <p>Rekap penjualan mingguan, bulanan, tahunan, atau rentang tanggal sendiri.</p>
 </div>
 <div className="page-actions">
 <button
 type="button"
 className="btn btn-secondary"
 onClick={exportCsv}
 disabled={!report || busy !== null || report.totals.transactions === 0}
 >
 <IconDownload size={15} /> {busy === "export" ? "Menyimpan..." : "Ekspor CSV"}
 </button>
 <button
 type="button"
 className="btn btn-primary"
 onClick={() => void printReport()}
 disabled={!report || busy !== null || report.totals.transactions === 0}
 >
 <IconPrint size={15} /> Cetak
 </button>
 </div>
 </header>

 <section className="card card-pad report-filter">
 <div className="report-filter-head">
 <div>
 <p className="report-filter-label">Periode laporan</p>
 <p className="card-subtitle">{report ? periodLabel(report) : "Pilih periode untuk mulai melihat rekap."}</p>
 </div>
 <div className="filter-pills" role="group" aria-label="Pilih periode laporan">
 {PRESETS.map((item) => (
 <button
 key={item.key}
 type="button"
 className={preset === item.key ? "active" : ""}
 onClick={() => choosePreset(item.key)}
 title={item.hint}
 >
 {item.label}
 </button>
 ))}
 <button
 type="button"
 className={preset === "custom" ? "active" : ""}
 onClick={() => {
 setPreset("custom");
 setSavedPath(null);
 }}
 >
 Kustom
 </button>
 </div>
 </div>

 <div className="date-range report-date-range">
 <label className="date-field">
 <span>Dari</span>
 <input className="input" type="date" value={from} onChange={(event) => changeDate("from", event.target.value)} />
 </label>
 <span className="report-range-arrow" aria-hidden="true">—</span>
 <label className="date-field">
 <span>Sampai</span>
 <input className="input" type="date" value={to} onChange={(event) => changeDate("to", event.target.value)} />
 </label>
 {dateError ? <span className="field-help report-date-error" role="alert">{dateError}</span> : null}
 </div>
 </section>

 {savedPath ? (
 <section className="card card-pad report-saved" aria-live="polite">
 <div className="report-saved-body">
 <span className="report-saved-icon"><IconReceipt size={18} /></span>
 <div>
 <strong>Laporan tersimpan</strong>
 <p className="mono small">{savedPath}</p>
 </div>
 </div>
 {!isMobilePlatform() ? (
 <button type="button" className="btn btn-secondary btn-sm" onClick={openFolder}>
 Buka folder
 </button>
 ) : null}
 </section>
 ) : null}

 {loading ? (
 <section className="card">
 <div className="loading-row"><span className="spinner" /> Menghitung rekap penjualan...</div>
 </section>
 ) : error ? (
 <section className="card">
 <ErrorState title="Laporan gagal dimuat" description={error} onRetry={load} />
 </section>
 ) : !report || report.totals.transactions === 0 ? (
 <section className="card">
 <div className="empty-state">
 <div className="empty-icon"><IconChart size={30} /></div>
 <p className="empty-title">Belum ada penjualan pada periode ini</p>
 <p className="empty-description">
 Coba pilih periode lain atau selesaikan transaksi di kasir terlebih dahulu.
 </p>
 <button type="button" className="btn btn-ghost btn-sm" onClick={load}>
 <IconRefresh size={14} /> Muat ulang
 </button>
 </div>
 </section>
 ) : (
 <>
 <section className="report-summary" aria-label="Ringkasan laporan">
 <article className="card report-stat">
 <span>Omzet</span>
 <strong>{formatRupiah(report.totals.revenue)}</strong>
 <small>{report.totals.transactions} transaksi selesai</small>
 </article>
 <article className="card report-stat">
 <span>Item terjual</span>
 <strong>{report.totals.items.toLocaleString("id-ID")}</strong>
 <small>Dari seluruh transaksi</small>
 </article>
 <article className="card report-stat">
 <span>Rata-rata / transaksi</span>
 <strong>{formatRupiah(report.totals.average)}</strong>
 <small>Nilai belanja rata-rata</small>
 </article>
 <article className="card report-stat">
 <span>Total diskon</span>
 <strong>{formatRupiah(report.totals.discount)}</strong>
 <small>Potongan yang diberikan</small>
 </article>
 </section>

 <div className="report-grid">
 <section className="card card-pad">
 <div className="report-card-head">
 <div>
 <h3 className="section-title">Metode pembayaran</h3>
 <p className="card-subtitle">Sebaran transaksi menurut cara bayar.</p>
 </div>
 </div>
 <ul className="report-method-list">
 {report.methods.map((method) => {
 const share = report.totals.revenue > 0
 ? Math.round((method.total / report.totals.revenue) * 100)
 : 0;
 return (
 <li key={method.method}>
 <div className="report-method-row">
 <span className={`method-tag method-${method.method}`}>
 {PAYMENT_LABEL[method.method] ?? method.method}
 </span>
 <span className="small muted">{method.count} transaksi</span>
 <strong className="num">{formatRupiah(method.total)}</strong>
 </div>
 <div className="report-share" aria-hidden="true">
 <span style={{ width: `${share}%` }} />
 </div>
 </li>
 );
 })}
 </ul>
 </section>

 <section className="card card-pad">
 <div className="report-card-head">
 <div>
 <h3 className="section-title">Produk terlaris</h3>
 <p className="card-subtitle">Delapan produk dengan penjualan terbanyak.</p>
 </div>
 </div>
 {report.topProducts.length === 0 ? (
 <p className="small muted">Belum ada rincian produk.</p>
 ) : (
 <ol className="report-product-list">
 {report.topProducts.map((product, index) => (
 <li key={product.name}>
 <span className="report-rank">{String(index + 1).padStart(2, "0")}</span>
 <span className="report-product-name">{product.name}</span>
 <span className="small muted report-product-qty">{product.qty} pcs</span>
 <strong className="num">{formatRupiah(product.revenue)}</strong>
 </li>
 ))}
 </ol>
 )}
 </section>
 </div>

 <section className="card card-pad">
 <div className="report-card-head">
 <div>
 <h3 className="section-title">Tren penjualan</h3>
 <p className="card-subtitle">
 {buckets?.monthly ? "Diringkas per bulan karena rentang lebih dari 31 hari." : "Omzet per hari pada periode ini."}
 </p>
 </div>
 <span className="badge badge-neutral">Puncak {formatRupiah(maxBucket)}</span>
 </div>
 {buckets && buckets.buckets.length > 0 ? (
 <div className={`revenue-chart report-chart ${buckets.buckets.length > 14 ? "is-dense" : ""}`}>
 {buckets.buckets.map((bucket, index) => {
 const height = bucket.revenue > 0 ? Math.max(3, Math.round((bucket.revenue / maxBucket) * 100)) : 0;
 const step = Math.ceil(buckets.buckets.length / 8);
 const showLabel = buckets.buckets.length <= 14 || index % step === 0;
 return (
 <div
 className={`chart-column ${bucket.revenue === maxBucket && bucket.revenue > 0 ? "today" : ""}`}
 key={bucket.key}
 title={`${bucket.label}: ${formatRupiah(bucket.revenue)} (${bucket.count} transaksi)`}
 >
 <div className="chart-track">
 {height > 0 ? <div className="chart-fill" style={{ height: `${height}%` }} /> : null}
 </div>
 <span className={`chart-day ${showLabel ? "" : "is-hidden"}`}>{bucket.label}</span>
 </div>
 );
 })}
 </div>
 ) : (
 <p className="small muted">Belum ada data untuk digambarkan.</p>
 )}
 </section>

 <section className="card">
 <div className="report-table-head">
 <div>
 <h3 className="section-title">Daftar transaksi</h3>
 <p className="card-subtitle">
 {report.rows.length.toLocaleString("id-ID")} transaksi ditampilkan
 {report.truncated ? " · dibatasi 1.000 baris terbaru" : ""}.
 </p>
 </div>
 <span className="badge badge-brand">{formatRupiah(report.totals.revenue)}</span>
 </div>
 <div className="table-wrap">
 <table className="data-table reports-table responsive-table">
 <thead>
 <tr>
 <th>Invoice</th>
 <th>Waktu</th>
 <th>Kasir</th>
 <th>Pelanggan</th>
 <th>Metode</th>
 <th className="num">Item</th>
 <th className="num">Diskon</th>
 <th className="num">Total</th>
 </tr>
 </thead>
 <tbody>
 {report.rows.map((row) => (
 <tr key={row.id}>
 <td className="mono" data-label="Invoice">{row.invoice}</td>
 <td className="nowrap small" data-label="Waktu">{formatDateTime(row.createdAt)}</td>
 <td data-label="Kasir">{row.cashierName}</td>
 <td data-label="Pelanggan">{row.customerName ?? <span className="muted">-</span>}</td>
 <td data-label="Metode">
 <span className={`method-tag method-${row.method}`}>
 {PAYMENT_LABEL[row.method] ?? row.method}
 </span>
 </td>
 <td className="num" data-label="Item">{row.itemCount}</td>
 <td className="num" data-label="Diskon">{row.discount > 0 ? formatRupiah(row.discount) : "—"}</td>
 <td className="num nowrap" data-label="Total">{formatRupiah(row.total)}</td>
 </tr>
 ))}
 </tbody>
 </table>
 </div>
 </section>
 </>
 )}

 {report && report.totals.transactions > 0 ? (
 <p className="small muted report-footnote">
 Menampilkan data hingga {formatReportDate(report.to, true)}. Ekspor CSV disimpan ke folder Laporan di Dokumen.
 </p>
 ) : null}
 </div>
 );
}
