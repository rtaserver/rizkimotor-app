# Quick start: lokal

Tujuan: aplikasi berjalan di komputer ini dan menyimpan data di SQLite lokal.

Quick start ini tidak menjelaskan konsep apa pun. Peran, katalog, dan stok dijelaskan di [Learn](../learn/README.md).

Prasyarat umum: **Node.js 22+** dan **Rust stable** (edition 2024, rustc 1.85+).

- **Windows**: WebView2 (sudah terpasang di Windows 10/11 terbaru).
- **macOS**: Xcode Command Line Tools (`xcode-select --install`).
- **Linux**: WebKitGTK 4.1 dan dependensi build.

```bash
npm install
npm run tauri dev
```

Dependensi Linux (Debian/Ubuntu):

```bash
sudo apt update
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Build installer untuk platform saat ini:

```bash
npm run tauri build
```

Build macOS universal (Apple Silicon + Intel) dari Mac:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

Hasil build ada di `src-tauri/target/release/bundle/` (atau `src-tauri/target/<target>/release/bundle/` untuk build dengan `--target`):

- Windows: `.exe` (NSIS) dan `.msi`
- macOS: `.dmg`
- Linux: `.AppImage`, `.deb`, dan `.rpm`

## Hasil

`npm run tauri dev` membuka jendela aplikasi. Pada peluncuran pertama, pilih **SQLite lokal**, lalu buat akun Owner. Setelah login, Dashboard terbuka.

Data tersimpan di [`rizkimotor.db`](../reference/configuration.md#rizkimotordb). Untuk berbagi data antar perangkat, lanjutkan ke [Quick start: Supabase](supabase.md).
