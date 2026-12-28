# Dokumentasi Rizki Motor

Dokumentasi dibagi tiga bagian, dan setiap fakta hanya punya satu tempat:

| Bagian | Isi |
| --- | --- |
| **Quick start** | Jalan terpendek dari nol sampai aplikasi berjalan, untuk satu cara pemakaian. |
| **Learn** | Konsep yang perlu dipahami, dalam urutan belajar. |
| **Reference** | Permukaan konfigurasi: variabel lingkungan, berkas konfigurasi, pengaturan, objek database. |

## Quick start

Satu quick start per mode pemakaian. Mulai dari yang sesuai dengan cara Anda memakai aplikasi.

1. [Quick start: lokal](quick-start/lokal.md) — menjalankan dari kode sumber di komputer sendiri.
2. [Quick start: Supabase](quick-start/supabase.md) — berbagi data antar perangkat lewat toko daring.
3. [Quick start: Android](quick-start/android.md) — membangun dan memasang APK.

## Learn

[Learn](learn/README.md) menjelaskan konsep berurutan: peran dan izin, katalog, stok dan pergerakan, kasir, utang piutang, daftar belanja, laporan, sinkronisasi, lalu struk dan printer.

## Reference

[Reference konfigurasi](reference/configuration.md) memuat variabel lingkungan Android, `database.json`, pengaturan printer, skema Supabase, lokasi `rizkimotor.db`, dan skrip npm.

## Guides

Guide menjawab satu tugas dan tidak diperlukan untuk memahami aplikasi.

- [Rilis](guides/rilis.md) — membuat versi, memasang APK, dan pembaruan otomatis.
- [Pengujian](guides/pengujian.md) — menjalankan pemeriksaan yang sama dengan CI.
- [Hasil audit](guides/audit.md) — temuan audit menyeluruh 28 Desember 2026, perbaikan, dan hasil pengujian.

## Struktur repositori

```
src/                    Antarmuka React
  pages/                Halaman: DashboardHome, POS, Transaksi, Laporan, Daftar Belanja, dll.
  auth.ts               Tipe pengguna dan API autentikasi
  cart.ts               Keranjang murni: tambah barang, ubah jumlah, total
  reportPeriod.ts       Matematika periode laporan murni
  reports.ts            Transport laporan, CSV, dan cetak A4
  sales.ts              Tipe dan API transaksi
  purchases.ts          Tipe, API, dan cetak surat pesanan A4
  devMock.ts            Data tiruan saat `npm run dev` di browser
src-tauri/
  src/auth.rs           Peran, kebijakan modul, dan penjaga perintah
  src/stock.rs          Ledger stok: pergerakan, stok awal, penyesuaian
  src/*.rs              Perintah Tauri lainnya (products, sales, purchases, debts, reports, printer, bluetooth, settings)
  gen/android           Proyek Android (Tauri mobile) dan plugin Kotlin printer Bluetooth
scripts/
  release-notes.mjs     Membuat catatan rilis dari CHANGELOG.md
.github/workflows/      CI, build APK, dan rilis multi-platform
supabase/               Skema event log untuk mode Supabase online
```