/// Matematika periode laporan: tanggal, rentang preset, dan pengelompokan
/// grafik. Murni — tanpa invoke dan tanpa jam sistem (pemanggil menyerahkan
/// `today`), sehingga bisa diuji langsung.

export type ReportPreset = "week" | "month" | "year";

/// Satu titik harian pada grafik.
export type PeriodDaily = { date: string; revenue: number; count: number };

/// Bagian laporan yang dibutuhkan untuk menghitung periode dan grafik.
export type ReportPeriod = { from: string; to: string; daily: PeriodDaily[] };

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

export function periodLabel(report: ReportPeriod) {
 if (report.from === report.to) return formatReportDate(report.from, true);
 return `${formatReportDate(report.from, true)} – ${formatReportDate(report.to, true)}`;
}

export type ReportBucket = { key: string; label: string; revenue: number; count: number };

/// Rentang panjang diringkas per bulan agar grafik tetap terbaca.
export function reportBuckets(report: ReportPeriod): { buckets: ReportBucket[]; monthly: boolean } {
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
