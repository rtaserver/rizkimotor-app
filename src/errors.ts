const RULES: Array<[RegExp, string]> = [
  [/UNIQUE constraint failed: products\.code/i, "Kode produk sudah dipakai. Gunakan kode lain."],
  [/UNIQUE constraint failed: products\.barcode/i, "Barcode sudah dipakai produk lain."],
  [/UNIQUE constraint failed: products/i, "Produk dengan kode atau barcode itu sudah ada."],
  [/UNIQUE constraint failed: users\.username/i, "Nama pengguna sudah dipakai."],
  [/UNIQUE constraint failed: customers/i, "Data pelanggan itu sudah ada."],
  [/UNIQUE constraint failed/i, "Data dengan nilai unik yang sama sudah ada."],
  [/FOREIGN KEY constraint failed/i, "Data ini masih dipakai di transaksi atau data lain, jadi belum bisa dihapus."],
  [/NOT NULL constraint failed/i, "Ada isian wajib yang belum lengkap."],
  [/CHECK constraint failed/i, "Nilai yang dimasukkan tidak diizinkan."],
  [/database is locked/i, "Database sedang dipakai proses lain. Coba lagi beberapa detik lagi."],
  [/database disk image is malformed|no such table|no such column/i, "Data toko belum bisa dibuka. Tutup lalu buka ulang aplikasi."],
  [/disk I\/O error|attempt to write a readonly database/i, "Data tidak bisa disimpan. Periksa ruang disk dan izin folder data."],
  [/spooler|print spooler/i, "Layanan Print Spooler Windows sedang berhenti. Nyalakan lalu coba lagi."],
  [/printer .*(not found|tidak ditemukan)/i, "Printer tidak ditemukan. Periksa nama printer di Pengaturan."],
  [/forbidden path|not allowed on the scope|PathForbidden/i, "Berkas tidak dapat disimpan di folder itu. Pilih folder Downloads, Documents, Pictures, atau Desktop."],
];

const TECHNICAL = /constraint|sqlite|rusqlite|sql state|no such|os error|panic|undefined|null pointer|error:\s/i;

export function humanError(error: unknown, fallback = "Terjadi kesalahan. Coba lagi."): string {
  const raw = typeof error === "string" ? error : error instanceof Error ? error.message : String(error ?? "");
  const message = raw.replace(/^Error:\s*/i, "").trim();
  if (!message) return fallback;
  for (const [pattern, friendly] of RULES) {
    if (pattern.test(message)) return friendly;
  }
  if (TECHNICAL.test(message) || message.length > 220) return fallback;
  return message;
}

const UPDATE_RULES: Array<[RegExp, string]> = [
  [/signature|tanda tangan|minisign/i, "Berkas pembaruan tidak valid atau rusak. Coba periksa ulang pembaruan."],
  [/release JSON|update endpoint|Could not fetch a valid release|404/i, "Manifest pembaruan tidak ditemukan. Rilis terbaru mungkin belum tersedia di server."],
];

export function humanUpdateError(error: unknown, fallback = "Pembaruan belum dapat diproses. Coba lagi."): string {
  const raw = typeof error === "string" ? error : error instanceof Error ? error.message : String(error ?? "");
  const message = raw.replace(/^Error:\s*/i, "").trim();
  for (const [pattern, friendly] of UPDATE_RULES) {
    if (pattern.test(message)) return friendly;
  }
  return humanError(error, fallback);
}
