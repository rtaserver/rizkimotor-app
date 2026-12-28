# Quick start: lokal

Tujuan: aplikasi berjalan di komputer ini dan menyimpan data di SQLite lokal.

Quick start ini tidak menjelaskan konsep apa pun. Peran, katalog, dan stok dijelaskan di [Learn](../learn/README.md).

Prasyarat umum: **Node.js 22+** dan **Rust stable** (edition 2024, rustc 1.85+).

- **Windows**: WebView2 (sudah terpasang di Windows 10/11 terbaru).

```bash
npm install
npm run tauri dev
```

Build installer Windows:

```bash
npm run tauri build
```

Hasil build ada di `src-tauri/target/release/bundle/`:

- Windows: `.exe` (NSIS) dan `.msi`

## Hasil

`npm run tauri dev` membuka jendela aplikasi. Pada peluncuran pertama, pilih **SQLite lokal**, lalu buat akun Owner. Setelah login, Dashboard terbuka.

Data tersimpan di [`rizkimotor.db`](../reference/configuration.md#rizkimotordb). Untuk berbagi data antar perangkat, lanjutkan ke [Quick start: Supabase](supabase.md).
