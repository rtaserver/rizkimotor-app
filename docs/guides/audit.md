# Hasil Audit Menyeluruh — 28 Desember 2026

Dokumen ini merangkum hasil audit menyeluruh atas kode, database, keamanan, alur bisnis, lintas platform, dan antarmuka Rizki Motor POS, beserta perbaikan yang sudah diterapkan dan diverifikasi. Perubahan rinci ada di [`CHANGELOG.md`](../../CHANGELOG.md) bagian `[Unreleased]`.

## Ringkasan penilaian

| Area | Kondisi awal | Perbaikan | Status |
| --- | --- | --- | --- |
| Arsitektur | Pemisahan modul baik: perintah Tauri per domain di `src-tauri/src/*.rs`, API bertipe di `src/*.ts`, kebijakan peran satu sumber di `auth.rs`, aritmetika stok satu sumber di `stock.rs`. Beberapa perintah berat berjalan di thread utama dan beberapa aturan hanya dijaga di frontend. | Perintah berat dipindah ke thread pool Tauri (`#[tauri::command(async)]`), aturan keranjang dan validasi backend disamakan, aturan kode perangkat dipusatkan di `DatabaseConfig::document_suffix()`, error boundary ditambahkan. | Selesai |
| Keamanan | Otorisasi backend sudah lengkap per perintah (`require_role`), Argon2, CSP aktif, path traversal berkas ditolak, hanya publishable key Supabase yang diterima. Temuan: validasi username tidak konsisten di `update_user`, berkas token sesi tanpa mode `0600` di Unix, password ganti tidak tersedia untuk peran Pegawai di UI. | Validasi disamakan, mode `0600` ditambahkan, ubah password dipindah ke dialog profil. Tidak ada kerentanan kritis baru yang belum ditangani. | Selesai |
| Database | Skema dengan foreign key, indeks, CHECK constraint; transaksi dipakai pada penjualan, pembelian, kategori. Temuan: query tanggal `date(created_at)` tidak memakai indeks, `backup_restore` tidak menahan kunci sinkronisasi, beberapa operasi stok/pembelian belum atomik. | Query memakai rentang `created_at` yang memakai indeks, kunci sinkronisasi ditahan saat pemulihan, hapus pesanan memakai transaksi. | Selesai |
| Logika bisnis | Kasir, stok, utang, laporan, dan sinkronisasi berjalan dan memiliki 148 tes Rust + 80 tes Vitest. Temuan: luapan angka (overflow) pada checkout, produk berharga 0 bisa terjual, transaksi utang dengan DP ≥ total tidak membuat catatan utang, jumlah produk kategori terhitung ganda, barang manual daftar belanja tidak memakai kode perangkat. | Semua temuan diperbaiki dan diberi tes. | Selesai |
| Frontend | React 19 + TypeScript ketat, tanpa `any` di luar `devMock.ts`, error/empty/loading state tersedia di hampir semua halaman. Temuan: tombol modal terpotong di ponsel, daftar transaksi dibatasi 200 baris tanpa pemberitahuan, riwayat stok belum punya UI, pencarian kasir belum mengurutkan berdasarkan skor. | Diperbaiki; semua halaman diperiksa pada 390 px dan 1280 px, tema terang dan gelap. | Selesai |
| Backend | Kesalahan Rust sudah dikembalikan sebagai string berbahasa Indonesia. Temuan: `checkout` memakai aritmetika bertanda yang bisa panic, beberapa perintah berat memblokir thread utama. | `checked_mul`/`checked_add`/`try_fold`, batas masukan, perintah async. | Selesai |
| UI/UX | Desain sistem token v2, mode terang/gelap, layout responsif desktop dan Android sudah mapan. Temuan: tombol aksi modal terpotong di layar sempit, menu samping perlu digulir pada jendela 720 px, riwayat stok belum terlihat, ubah password tidak di tempat yang didokumentasikan. | Perbaikan tata letak, tombol riwayat stok, dialog profil lengkap, daftar transaksi memberi catatan batas. | Selesai |
| Android | Proyek Android, plugin Bluetooth/APK, dan job CI Android tersedia. Tombol kembali sistem langsung keluar dari aplikasi meski dialog terbuka. | Handler tombol kembali menutup dialog/lembar keranjang/menu terlebih dahulu. | Diperbaiki; build Android belum diuji di mesin ini |
| Desktop | Windows: printer spooler/jaringan, updater bawaan, CSP ketat. | Menu samping dirapikan untuk tinggi 720 px; build rilis macOS dan Linux kemudian dihapus atas permintaan pemilik proyek. | Diperiksa; build Windows diuji lewat `npm run tauri:build` |
| Testing | `npm test` dan `cargo test` passing, CI lengkap. | Ditambah tes baru: Vitest 80 → 85, Rust 148 → 159. | PASS |

## Temuan dan perbaikan yang diterapkan

### P0 — Kehilangan data, keamanan, hitungan keuangan, transaksi

1. **Luapan angka di kasir (`src-tauri/src/sales.rs`).** `price * qty` dan penjumlahan subtotal sebelumnya memakai operator biasa. Pada build rilis (`panic = "abort"`) nilai yang meluap mematikan aplikasi. Sekarang memakai `checked_mul`/`checked_add` dengan batas `MAX_ITEMS`, `MAX_QTY`, `MAX_PRICE`, `MAX_NAME_CHARS`, `MAX_CODE_CHARS`.
2. **Produk tanpa harga jual bisa terjual Rp 0.** `create_sale_with_device` kini menolak baris produk dengan harga ≤ 0 ("Harga jual ... belum diisi."), dan keranjang (`src/cart.ts::addProduct`) menolak sejak awal.
3. **Transaksi utang dengan uang muka ≥ total tidak membuat utang.** Sebelumnya baris `sales` tersimpan dengan metode `utang` tanpa baris `debts`. Kini ditolak dengan pesan yang jelas; tombol bayar di Kasir nonaktif dan menampilkan peringatan.
4. **Pemulihan cadangan bisa berebut dengan sinkronisasi (`src-tauri/src/backup.rs`).** `restore` kini menahan `state.sync_lock` selama salinan database diganti.
5. **Perintah berat di thread utama.** Pembuatan/ubah pengguna, setup Owner, ganti password, tes/simpan/sinkronisasi database, dan cadangan/pemulihan kini `#[tauri::command(async)]` sehingga UI tidak membeku saat hashing Argon2 atau menunggu jaringan; login sudah `async fn` sejak awal.

### P1 — Stok, sinkronisasi, kinerja, kompatibilitas platform

6. **Query laporan dan transaksi tidak memakai indeks (`src-tauri/src/reports.rs`, `sales.rs`).** Filter `date(created_at) BETWEEN date(?1) AND date(?2)` diganti `created_at >= ?1 AND created_at < date(?2, '+1 day')`. Pengukuran SQLite pada 100.000 baris: ~13,3 ms → ~0,003 ms per query (plan berubah dari `SCAN sales` menjadi `SEARCH sales USING INDEX idx_sales_created`). Tanggal tidak baku ditolak oleh `reports::clean_date`.
7. **Kode produk barang manual tidak memakai kode perangkat saat toko online (`products.rs::create_products_from_purchase`).** Sekarang memakai `DatabaseConfig::document_suffix()` sehingga kode menjadi `RM-001-0001` seperti pembuatan biasa.
8. **Jumlah produk kategori dihitung ganda (`src/pages/CategoriesPage.tsx`).** Backend sudah menghitung produk sub-kategori pada induk; frontend menambahkan lagi. Teks konfirmasi hapus kategori juga disesuaikan dengan perilaku sebenarnya (produk menjadi tanpa kategori).
9. **Tombol aksi modal terpotong di ponsel (`src/theme.css`).** `.modal .form-actions` kini `flex-wrap: wrap` dan tombol boleh menyusut sehingga tombol **Tutup** tidak berada di luar layar pada struk lebar 390 px (sebelumnya `left: -10,78px` terukur di Playwright).
10. **Menu samping perlu digulir pada jendela 720 px.** Aturan `(min-width: 821px) and (max-height: 820px)` merapatkan jarak menu; seluruh 12 menu kini tampil (sebelumnya `scrollHeight 706 > clientHeight 632`).

### P2 — UI/UX, konsistensi, maintainability

11. **Riwayat stok per produk.** `list_stock_movements` sudah ada di backend tetapi belum pernah ditampilkan. Halaman Produk kini punya tombol riwayat untuk setiap produk dan mewajibkan catatan pada penyesuaian stok.
12. **Ubah password pindah ke dialog profil.** Sesuai `docs/learn/README.md` dan akses `ALL` di backend, sehingga peran Pegawai dapat mengganti passwordnya sendiri.
13. **Tombol kembali Android** menutup dialog, lembar keranjang, dan menu terlebih dahulu lewat `src/backButton.ts` (listener hanya aktif selama ada penangan).
14. **Pencarian kasir** mengurutkan hasil berdasarkan skor dan tidak menambahkan produk saat Enter ditekan pada kolom kosong.
15. **Validasi `update_user`** kini sama dengan pembuatan akun, dan perubahan akun Owner sendiri langsung memperbarui sesi berjalan.
16. **Berkas `session.token`** dibatasi mode `0600` di Unix.
17. **Label struk** pada tampilan dan ekspor PNG memakai label metode yang sama dengan printer thermal ("Bayar (Tunai)").
18. **Daftar transaksi** memberi catatan bila dibatasi 200 baris terbaru.
19. **Error boundary** di akar aplikasi dan setiap halaman aktif sehingga galat render tidak membuat layar kosong.
20. **Kategori tidak ada** menghasilkan pesan ramah, bukan galat foreign key mentah.
21. **Menghapus daftar belanja** kini atomik (satu transaksi).

### P3 — Peningkatan yang diputuskan untuk ditunda

- Histori pembayaran utang (tabel baru) dan retur penjualan.
- Perhitungan laba/rugi (harga modal tidak disimpan per baris penjualan; perlu migrasi skema).
- Paginasi/halaman berikutnya untuk daftar transaksi (saat ini dibatasi 200).
- Deteksi konflik sinkronisasi per field (saat ini urutan server last-write-wins per baris, dengan `sync_errors` dan penerapan ulang berurutan).
- Pencarian server-side untuk katalog sangat besar (saat ini seluruh daftar dimuat lalu disaring di memori).

## Penilaian keamanan

- **Autentikasi & sesi:** password di-hash Argon2 (`auth.rs`), token sesi 32 byte acak, file token `session.token` kini `0600` di Unix.
- **Otorisasi:** setiap perintah Tauri memanggil `require_role` kecuali perintah publik yang memang perlu (`auth_status`, `login`, `setup_owner` dengan syarat belum ada pengguna, `database_test`/`database_save` dijaga `is_setup_or_owner`, `apk_update_install` dengan daftar putih URL, `database_schema_sql` hanya teks skema). UI hanya merender modul dari `AuthUser.modules` yang dihitung Rust.
- **SQL injection:** seluruh nilai memakai parameter terikat; string yang disisipkan ke SQL hanya ID numerik internal (`user.id`) dan batas konstanta.
- **XSS:** React meng-escape teks; HTML cetak (struk, laporan, surat pesanan, barcode) meng-escape nilai dinamis; CSP produksi `script-src 'self'`.
- **Kebocoran data sensitif:** `database_status` menyembunyikan ID toko untuk sesi non-Owner; password/token tidak dikirim ke frontend; `service_role`/secret key Supabase ditolak.
- **Belum diubah (perlu keputusan):** `database.json` menyimpan key/token/`firebasePassword` sebagai teks biasa di folder data (didokumentasikan di reference), dan tidak ada pembatasan percobaan login selain kecepatan Argon2.

## Penilaian database

- Tidak ada perubahan skema atau migrasi baru yang diperlukan. Semua perbaikan memakai skema yang sudah ada sehingga database pengguna lama tetap kompatibel.
- Trigger outbox, `sync_seen`, `sync_meta`, `apply_event`, dan `seed_snapshot` telah diperiksa: penulisan bisnis dan outbox berada dalam transaksi yang sama; penerapan event bersifat idempoten (`ON CONFLICT(id) DO UPDATE`); stok dihitung ulang dari `stock_base + stock_movements`.
- Indeks `idx_sales_created`, `idx_sale_items_sale`, `idx_debts_status`, `idx_debts_customer`, `idx_purchase_orders_date`, `idx_purchase_order_items_purchase`, `idx_customers_phone`, `idx_customers_name`, `idx_sync_outbox_entity_row` sudah memadai untuk query utama.

## Pengujian yang dijalankan

| Perintah | Hasil |
| --- | --- |
| `npx tsc --noEmit` | PASS (exit 0) |
| `npx vitest run` | PASS — 9 berkas, 85 tes |
| `npm run build` | PASS (exit 0) |
| `cargo test --manifest-path src-tauri/Cargo.toml` | PASS — 159 tes lulus, 0 gagal |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | PASS (exit 0) |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | PASS (exit 0) |
| `node scripts/docs-check.mjs` | PASS — tautan, anchor, dan tabel izin konsisten |
| Uji UI dengan Playwright (browser + `devMock.ts`) | PASS pada 390×844, 1280×720, 1280×800; tema terang dan gelap; console tanpa error |
| `npm run tauri:build` (release compile + MSI + NSIS) | Build biner, MSI, dan NSIS `.exe` berhasil; tahap tanda tangan `.sig` gagal karena `TAURI_SIGNING_PRIVATE_KEY` tidak diset di environment ini |
| `cargo build --manifest-path src-tauri/Cargo.toml --release` | PASS (exit 0) |

### Tidak diuji di mesin ini (BLOCKED oleh toolchain)

- Build Android (`cargo check --target aarch64-linux-android`, Gradle, pemasangan APK) — toolchain Android SDK/NDK tidak diverifikasi di sesi ini.
- Build macOS/Linux — tidak tersedia di mesin Windows ini; build keduanya kemudian dihapus dari alur rilis (workflow **Release**, manifest pembaruan, dan dokumentasi rilis) karena job macOS gagal dialokasikan di runner GitHub.
- Pengujian di perangkat fisik Android untuk tombol kembali dan printer Bluetooth.

## Keterbatasan yang diketahui

- Sinkronisasi memakai urutan server per baris (last-write-wins). Konflik seperti kode produk atau nomor telepon yang sama dicatat di `sync_errors` dan dapat diterapkan ulang lewat **Pengaturan > Database**.
- Mode Google Sheets dan Firestore tidak memiliki realtime (polling 4 detik); gambar/avatar tidak tersinkron di Google Sheets karena batas sel.
- Cetak langsung via spooler hanya tersedia di Windows; platform lain memakai printer jaringan IP:9100; Android juga mendukung printer Bluetooth.
- `src/devMock.ts` adalah tiruan backend untuk pratinjau browser, bukan jalur produksi.

## Rekomendasi berikutnya

1. Menambahkan tes integrasi untuk `sync_once` menggunakan server HTTP tiruan.
2. Menambahkan paginasi atau pencarian server-side untuk daftar transaksi dan katalog berukuran besar.
3. Menambahkan log aktivitas pengguna (siapa melakukan apa) bila dibutuhkan untuk audit toko.
4. Menyimpan `cost_price` per baris penjualan bila laporan laba/rugi dibutuhkan.
5. Menjalankan build dan uji perangkat Android di lingkungan yang memiliki toolchain-nya.
