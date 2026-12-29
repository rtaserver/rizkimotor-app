# Rancangan: Cetak Label Thermal

## Tujuan

Menambah fitur cetak label nama bebas (contoh: "Supra X") untuk ditempel pada barang,
langsung ke printer thermal lewat ESC/POS yang sudah dipakai struk, dengan ukuran huruf
jelas dan besar. Tidak terkait daftar produk dan tidak mengubah database maupun
sinkronisasi.

## Lingkup

### Masuk lingkup

- Modul menu baru **Cetak Label** (`label`) di grup Katalog, boleh Owner dan Admin
  (sama dengan Cetak Barcode).
- Halaman satu layar:
  - Kolom teks label bebas, boleh beberapa baris (bawaan placeholder "mis. Supra X").
  - Jumlah salinan, bawaan 1, bisa diubah 1–99.
  - Pilihan ukuran teks: **Sedang (2x)**, **Besar (3x)**, **Sangat Besar (4x)**.
  - Preview bentuk kertas thermal sesuai lebar kertas di Pengaturan (58/80 mm).
  - Tombol **Cetak** yang mengirim perintah ke printer thermal yang sudah diatur di
    Pengaturan (mode Windows, jaringan, atau Bluetooth).
- Perintah Tauri baru `print_label` yang menyusun ESC/POS di Rust (`printer.rs`).

### Tidak masuk lingkup

- Label dari daftar produk, barcode, harga, atau kode harga.
- Menyimpan riwayat/preset label atau menambah tabel/kolom database.
- Dialog cetak browser (`window.print()`).

## Batasan dan keputusan

- Semua teks UI, pesan galat, komentar, dan dokumentasi berbahasa Indonesia.
- Pengaturan printer dan lebar kertas memakai `Settings` yang sudah ada
  (`printerMode`, `printerName`, `printerIp`, `printerPort`,
  `printerBluetoothAddress`, `paperWidth`). Tidak ada field pengaturan baru.
- Lebar kolom mengikuti `printer::char_width`: 32 kolom untuk 58 mm, 48 kolom untuk
  80 mm.
- Ukuran huruf memakai kelipatan lebar dan tinggi ESC/POS (`GS ! n`), bit 0–2 = lebar
  (1–8), bit 4–6 = tinggi (1–8): 2x = `0x11`, 3x = `0x22`, 4x = `0x33`. Huruf tebal
  memakai `ESC E 1` dan teks rata tengah `ESC a 1`.
- Teks label dipecah per baris eksplisit lalu per kata agar muat dalam
  `floor(kolom / kelipatan)` karakter; kata yang lebih panjang dari satu baris dipecah
  per karakter. Baris kosong dilewati. Karakter non-ASCII diganti `?` (sama seperti
  struk, lewat `ascii()`).
- Teks kosong (hanya spasi) ditolak: "Teks label wajib diisi."; jumlah salinan di luar
  1–99 ditolak: "Jumlah salinan harus 1 sampai 99."; ukuran di luar 2–4 ditolak:
  "Ukuran teks harus 2 sampai 4.".
- Setiap salinan diawali `ESC @` (inisialisasi), diakhiri dengan dua baris kosong dan
  perintah potong `GS V 66 0`, sama seperti struk.
- Pesan hasil cetak memakai kata "Label", bukan "Struk" (parameter jenis dokumen pada
  `printer::print_document`; pemanggil lama tetap memakai "Struk").
- Nilai ukuran yang dikirim ke backend adalah kelipatan `u8` (2, 3, atau 4).

## Pendekatan yang dipertimbangkan

1. **Teks ESC/POS langsung (dipilih).** Rust menyusun teks termal native dengan
   `GS ! n` dan `ESC E 1`. Paling ringan, huruf tajam dari printer sendiri, memakai
   jalur printer yang sudah ada (Windows/jaringan/Bluetooth), mudah diuji di Rust.
   Kekurangan: ukuran terbatas kelipatan huruf printer dan preview berbasis kolom.
2. **Gambar raster (bitmap) 1-bit** (`GS v 0`, seperti logo struk). Preview bisa sama
   persis dan font bebas, tetapi payload besar, lebih lambat, dan bergantung dukungan
   grafis printer.
3. **Dialog cetak browser** (seperti Cetak Barcode saat ini). Dicoret karena bukan
   cetak thermal langsung dan tidak memakai jalur printer yang sama.

## Bagian yang dipegang desainer (boleh diubah pelaksana bila perlu)

- Nama modul dan kunci: `label`, label menu "Cetak Label", ikon `label`.
- Tempat kode:
  - `src-tauri/src/printer.rs`: `render_label`, `print_label`, parameter jenis dokumen.
  - `src-tauri/src/lib.rs`: daftarkan `printer::print_label` di `generate_handler!`.
  - `src-tauri/src/auth.rs`: tambah `("label", MANAGERS)` di `MODULES`.
  - `src/label.ts`: logika murni mirip Rust — pilihan ukuran, `labelColumns`,
    `labelLines` untuk preview; diuji di `src/label.test.ts`.
  - `src/pages/LabelPage.tsx`: halaman UI; `src/pages/Dashboard.tsx` memetakan modul;
    `src/auth.ts` menambah `ModuleKey`, `MODULES`, ikon; `src/icons.tsx` menambah
    `IconLabel`.
  - `src/devMock.ts`: `MENU_KEYS` ditambah `label` dan mock `print_label`.
  - `docs/learn/README.md`: tabel izin dan penjelasan di bagian "Struk dan printer";
    `scripts/docs-check.mjs`: peta `ROWS` menambah `label`.
- Preview menampilkan kertas dengan lebar sesuai `paperWidth`, teks rata tengah, ukuran
  huruf mengikuti kelipatan, dan info jumlah salinan.

## Sisa untuk pelaksana

- Gaya CSS halaman label di `src/App.css` (mengikuti pola `.receipt-paper` dan `.card`).
- Uji unit Rust untuk susunan byte ESC/POS dan validasi input; uji unit TS untuk
  pembungkusan baris.
- Jalankan `npm run build`, `npx tsc --noEmit`, `npm run test`,
  `cargo test --manifest-path src-tauri/Cargo.toml`,
  `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`,
  `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, dan
  `npm run docs:check`.
