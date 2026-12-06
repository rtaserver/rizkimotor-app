# Rizki Motor POS

Aplikasi point of sale (POS) untuk toko sparepart motor, dibangun dengan Tauri 2, React 19, TypeScript, dan SQLite. Tampilan berbahasa Indonesia dengan mode terang dan gelap, tersedia untuk **Windows**, **macOS**, **Linux**, dan **Android**.

[![CI](https://github.com/rtaserver/rizkimotor-app/actions/workflows/ci.yml/badge.svg)](https://github.com/rtaserver/rizkimotor-app/actions/workflows/ci.yml)
[![Release](https://github.com/rtaserver/rizkimotor-app/actions/workflows/release.yml/badge.svg)](https://github.com/rtaserver/rizkimotor-app/actions/workflows/release.yml)

## Platform yang didukung

| Platform | Berkas rilis | Catatan |
| --- | --- | --- |
| Windows 10/11 (x64) | NSIS `.exe`, MSI, portable `.exe` | Cetak thermal langsung lewat Windows spooler atau printer jaringan IP:9100 |
| macOS 11+ (universal) | DMG untuk Apple Silicon & Intel | Printer jaringan IP:9100; cetak langsung hanya di Windows |
| Linux x64 (glibc 2.35+) | AppImage, DEB, RPM | WebKitGTK 4.1 (Ubuntu 22.04 atau lebih baru); printer jaringan IP:9100 |
| Android 7.0+ (arm64) | APK | Printer Bluetooth (sudah dipasangkan) atau jaringan IP:9100; pembaruan dilakukan manual dengan memasang APK terbaru |

Build desktop **belum ditandatangani** (unsigned). Tidak ada sertifikat code signing Windows, Developer ID macOS, maupun notarization. APK Android ditandatangani dengan keystore rilis proyek. Lihat bagian [Rilis](#rilis) untuk cara menjalankan aplikasi pada tiap sistem.

## Fitur

- Login dengan peran **Owner**, **Admin**, dan **Pegawai**; menu menyesuaikan peran. Sesi tersimpan sehingga tidak perlu login ulang setiap membuka aplikasi.
- Dashboard: ringkasan pendapatan, grafik penjualan 7 hari, stok menipis, produk terlaris, dan transaksi terakhir.
- POS/Kasir: pencarian nama/kode, filter kategori, harga normal & reseller, item manual, diskon, pembayaran tunai/QRIS/transfer/kartu, serta utang pelanggan.
- Produk: CRUD, gambar, stok minimum, penyesuaian stok, riwayat pergerakan stok, dan kode otomatis `RM-0001` — atau `RM-{kode perangkat}-0001` saat memakai ID toko — bila SKU dikosongkan.
- **Daftar Belanja / Surat Pesanan supplier**: menambahkan barang yang habis atau menipis (otomatis dari stok minimum) maupun barang manual, mengatur jumlah dan harga estimasi, menyimpan draft, menandai sudah dipesan, menerima barang untuk menambah stok, serta mencetak surat pesanan A4/PDF dengan identitas supplier dan kolom tanda tangan.
- Kategori dua tingkat (kategori & sub-kategori) beserta jumlah produk.
- Cetak barcode Code128 dan label barcode; opsi cetak harga normal (Rp) dan/atau kode harga normal/reseller (A=0 sampai J=9; deretan nol disingkat, mis. 100000 menjadi BA5).
- Transaksi: filter tanggal/pencarian, detail struk, cetak ulang.
- Laporan penjualan (Owner & Admin): periode mingguan, bulanan, tahunan, atau rentang tanggal kustom; ringkasan omzet, item terjual, rata-rata transaksi, diskon, metode pembayaran, produk terlaris, grafik tren, dan daftar transaksi.
  - **Ekspor CSV** seluruh transaksi periode terpilih ke folder `Documents/Rizki Motor/Laporan` (UTF-8, pemisah `;` agar langsung terbaca di Excel Indonesia). Di Android, berkas disimpan di folder `Laporan` dalam data aplikasi dan belum bisa dibuka dari file manager.
  - **Cetak laporan** dalam format A4 atau simpan sebagai PDF.
- Reset riwayat penjualan (khusus Owner, menu Pengaturan): wajib mengetik `RESET` dan ditolak selama masih ada utang belum lunas. Reset hanya menghapus transaksi, rincian item, dan catatan utang; stok, produk, pelanggan, pengguna, dan pengaturan tetap utuh.
- Pelanggan dan utang piutang: pembayaran sebagian, status lunas, total outstanding.
- Pengguna: tambah, edit, reset password, foto profil, aktif/nonaktifkan akun.
- Pengaturan toko, logo toko pada struk, printer thermal (Windows spooler, jaringan IP:9100, atau Bluetooth di Android), lebar kertas 58/80 mm, cetak otomatis, dan ganti password.
- **Database offline-first**: SQLite menjadi penyimpanan default dan tetap bekerja tanpa internet. Mode **Supabase online** opsional menyinkronkan data antar perangkat lewat event log, notifikasi Realtime, dan fallback polling, dengan antrean lokal saat koneksi putus.

## Hak akses

| Modul | Owner | Admin | Pegawai |
| --- | :---: | :---: | :---: |
| Dashboard, POS/Kasir, Transaksi | ✅ | ✅ | ✅ |
| Laporan penjualan | ✅ | ✅ | — |
| Produk, Kategori, Cetak Barcode | ✅ | ✅ | — |
| Daftar Belanja / Surat Pesanan | ✅ | ✅ | — |
| Pelanggan, Utang Piutang | ✅ | ✅ | — |
| Pengguna | ✅ | — | — |
| Pengaturan | ✅ | ✅ | ✅ (ganti password saja) |
| Reset riwayat penjualan | ✅ | — | — |

## Menjalankan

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

### Build Android

Prasyarat tambahan:

- Android SDK dengan platform `android-37.0`, build-tools `36.0.0`, dan NDK `28.2.13676358` (dapat dipasang lewat SDK Manager Android Studio).
- JDK 17, dengan `ANDROID_HOME`, `NDK_HOME`, dan `JAVA_HOME` sudah diatur.
- Target Rust Android: `rustup target add aarch64-linux-android`.

Folder `src-tauri/gen/android` sudah ada di repositori.

```bash
npm run tauri -- android dev                         # jalankan di emulator atau perangkat yang terhubung
npm run tauri -- android build --debug --apk --target aarch64
```

Di Windows, jika kompilasi kode C pada dependensi native gagal untuk target Android, set variabel berikut ke toolchain di `toolchains/llvm/prebuilt/windows-x86_64/bin` pada folder NDK: `CC_aarch64_linux_android` ke `clang.exe`, `AR_aarch64_linux_android` ke `llvm-ar.exe`, dan `CFLAGS_aarch64_linux_android` ke `--target=aarch64-linux-android24`.

## Database

Instalasi baru memilih database sebelum membuat akun Owner: **SQLite lokal** (default, offline penuh) atau **Supabase online** (sinkron antar perangkat). Instalasi lama otomatis memakai SQLite lokal; koneksi online dapat diaktifkan dari **Pengaturan > Database**. Pada mode online, perubahan lokal langsung dikirim, perangkat lain diberi tahu lewat Supabase Realtime Broadcast, dan polling 4 detik tetap menjadi fallback bila websocket terputus.

Untuk mode Supabase, jalankan [`supabase/schema.sql`](supabase/schema.sql) di SQL Editor proyek (ulangi setelah pembaruan agar trigger Realtime ikut terpasang), lalu isi Project URL dan publishable/anon key di aplikasi. Perangkat pertama membuat ID toko; perangkat lain memasukkan ID toko yang sama. Perangkat lain baru dapat bergabung setelah perangkat pertama menyelesaikan pembuatan Owner dan sinkronisasi awal; tes koneksi menolak ID toko yang belum punya akun pengguna tersinkron. Perangkat yang sudah berisi data lokal dapat membuat toko online baru dari data itu, tetapi tidak dapat bergabung ke toko online lain yang sudah ada—gunakan instalasi baru untuk bergabung. Panduan lengkap, keamanan RLS, dan batasan sinkronisasi ada di [`supabase/README.md`](supabase/README.md).

Proyek Supabase paket gratis dijeda setelah sekitar seminggu tanpa aktivitas; pulihkan dari dashboard Supabase, lalu data perangkat tersinkron lagi. SQLite lokal tetap menyimpan semua data selama proyek dijeda.

ID toko adalah kunci akses data dan hanya ditampilkan pada sesi Owner atau sebelum akun pertama dibuat. Jangan membagikannya ke luar toko. Hanya publishable/anon key yang boleh disimpan; service role/secret key selalu ditolak.

Jangan pernah memakai atau menyimpan `service_role`, `sb_secret_*`, atau JWT secret di aplikasi desktop. Kunci tersebut hanya untuk server.

## Rilis

Changelog lengkap ada di [`CHANGELOG.md`](CHANGELOG.md), mengikuti format Keep a Changelog dan Semantic Versioning.

### Membuat rilis baru

1. Perbarui versi di `package.json`, `src-tauri/tauri.conf.json`, dan `src-tauri/Cargo.toml` (harus sama).
2. Tambahkan bagian `## [versi] - YYYY-MM-DD` di `CHANGELOG.md`.
3. Commit dan push ke `master`.

Workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) akan otomatis:

- membaca versi dari `package.json` dan membuat tag `v<versi>` sesuai versi aplikasi,
- memvalidasi versi di semua berkas serta bagian changelog sebelum build dimulai,
- membangun **Windows x64** (NSIS, MSI, portable EXE),
- membangun **macOS universal** (DMG dengan ad-hoc signature, tanpa sertifikat),
- membangun **Linux x64** (AppImage, DEB, RPM),
- membuat manifest pembaruan `latest.json` beserta tanda tangan minisign,
- membuat checksum `SHA256SUMS.txt` (termasuk `latest.json`),
- mempublikasikan GitHub Release beserta semua berkas.

APK Android dibangun oleh workflow terpisah dan tidak termasuk dalam `SHA256SUMS.txt`; lihat [APK Android](#apk-android).

Tidak perlu membuat atau push tag secara manual. Jika versi sama dan rilisnya sudah lengkap, workflow hanya memvalidasi lalu berhenti tanpa build ulang. Push tag `v<versi>` secara manual tetap didukung, tetapi nilainya harus sama dengan versi aplikasi.

Untuk menerbitkan ulang atau memperbaiki rilis versi saat ini, jalankan workflow **Release** secara manual (`workflow_dispatch`) dari **Actions > Release > Run workflow**. Mode manual selalu menimpa rilis dan aset dengan tag yang sama (termasuk `latest.json` dan signature), sehingga cocok untuk memulihkan rilis yang asetnya hilang. Pada mode manual, semua build tetap dijalankan.

Catatan rilis juga dapat dibuat secara lokal:

```bash
node scripts/release-notes.mjs v0.1.0
```

### Memasang APK Android

1. Unduh `RizkiMotor_<versi>_android-arm64.apk` dari [halaman rilis terbaru](https://github.com/rtaserver/rizkimotor-app/releases/latest) di perangkat Android.
2. Buka berkas APK dari notifikasi unduhan atau aplikasi file manager. Jika sistem meminta, izinkan pemasangan dari sumber tersebut.
3. Lanjutkan pemasangan. Jika Rizki Motor sudah terpasang, APK baru memperbarui instalasi lama dan data tetap tersimpan selama APK ditandatangani dengan kunci yang sama.

Catatan:

- Hanya perangkat 64-bit (arm64) dengan Android 7.0 atau lebih baru yang didukung.
- Printer Bluetooth harus sudah dipasangkan dari pengaturan Bluetooth Android. Di pengaturan aplikasi, pilih mode **Printer Bluetooth**, lalu pilih printer dari daftar. Daftar hanya menampilkan perangkat yang sudah dipasangkan. Izinkan akses Bluetooth saat diminta.
- Pembaruan otomatis dari dalam aplikasi tidak tersedia di Android. Unduh dan pasang APK terbaru secara manual.
- Laporan CSV disimpan di data aplikasi dan belum bisa dibuka dari file manager. Cetak laporan dan simpan sebagai PDF memakai dialog cetak sistem.
- APK ini belum diuji di perangkat Android fisik.

### APK Android

Workflow [`.github/workflows/android.yml`](.github/workflows/android.yml) berjalan otomatis setelah workflow **Release** berhasil. Workflow ini membangun APK Android (arm64) yang ditandatangani, lalu melampirkannya ke GitHub Release `v<versi>` sebagai `RizkiMotor_<versi>_android-arm64.apk`. Jika APK untuk versi tersebut sudah terlampir, build dilewati. Untuk membangun ulang dan menimpa APK, jalankan **Android APK > Run workflow** secara manual.

Workflow membutuhkan secret berikut:

- `ANDROID_KEYSTORE_BASE64` - isi keystore rilis dalam base64.
- `ANDROID_KEYSTORE_PASSWORD` - password keystore.
- `ANDROID_KEY_ALIAS` - alias kunci di dalam keystore.
- `ANDROID_KEY_PASSWORD` - password kunci tersebut.

Membuat keystore rilis (cukup sekali):

```bash
keytool -genkeypair -v -keystore rizkimotor-release.jks -alias rizkimotor -keyalg RSA -keysize 2048 -validity 10000
```

Isi `ANDROID_KEYSTORE_BASE64` dengan keystore dalam base64 satu baris:

- Linux: `base64 -w 0 rizkimotor-release.jks`
- macOS: `base64 -i rizkimotor-release.jks | tr -d '\n'`
- PowerShell: `[Convert]::ToBase64String([IO.File]::ReadAllBytes("rizkimotor-release.jks"))`

Simpan cadangan keystore beserta password-nya di tempat aman. Tanpa keystore yang sama, pengguna tidak bisa memasang APK baru di atas instalasi lama. Di Android, pembaruan dilakukan manual dengan memasang APK terbaru; pembaruan otomatis dari dalam aplikasi hanya untuk desktop.

Build APK lokal (membutuhkan Android SDK, NDK, dan JDK):

```bash
npm run tauri -- android build --apk --target aarch64
```

Keystore lokal dibaca dari `src-tauri/gen/android/app/keystore.properties` jika berkas tersebut ada; jika tidak, APK dibangun tanpa tanda tangan. Gunakan path absolut ke keystore dan jangan commit berkas ini (sudah diabaikan oleh `.gitignore`):

```properties
storeFile=C:/path/ke/rizkimotor-release.jks
storePassword=...
keyAlias=rizkimotor
keyPassword=...
```

### Pembaruan aplikasi

Di aplikasi desktop, mulai v0.2.0, halaman **Pengaturan > Pembaruan Aplikasi** memeriksa rilis terbaru di GitHub, menampilkan catatan rilis, lalu mengunduh dan memasang pembaruan langsung dari dalam aplikasi. Aplikasi akan dimulai ulang otomatis setelah pembaruan selesai.

Pembaruan memakai tanda tangan **minisign** (bukan code signing OS). Kunci publik disimpan di `src-tauri/tauri.conf.json`; kunci privat dan password-nya hanya boleh berada di GitHub Actions secrets:

- `TAURI_SIGNING_PRIVATE_KEY` - isi berkas kunci privat minisign.
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` - password kunci privat tersebut.

Siapkan secret saat pertama kali mengaktifkan rilis updater:

1. Buat keypair lokal dengan `npm run tauri -- signer generate --write-keys <path-kunci>`. Simpan private key di tempat aman dan jangan commit atau membagikannya.
2. Salin isi file private key ke repository **Settings > Secrets and variables > Actions** dengan nama `TAURI_SIGNING_PRIVATE_KEY`. Bila key memakai password, tambahkan `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` juga.
3. Ganti nilai `plugins.updater.pubkey` di `src-tauri/tauri.conf.json` dengan isi file `<path-kunci>.pub`, lalu commit perubahan tersebut.

Endpoints pembaruan mengarah ke `https://github.com/rtaserver/rizkimotor-app/releases/latest/download/latest.json`. Workflow rilis membuat `latest.json` dari `CHANGELOG.md`, menyertakan URL dan signature untuk Windows, macOS (Intel & Apple Silicon), dan Linux, lalu mengunggahnya bersama artifact lain. Jangan menghapus `latest.json` atau berkas `.sig` dari rilis, karena pemeriksaan pembaruan akan gagal.

Catatan:

- Pembaruan otomatis hanya tersedia untuk instalasi yang dibangun mulai v0.2.0. Instalasi lama perlu memasang v0.2.0 secara manual satu kali.
- Setelah public key dirotasi, instalasi yang memakai key sebelumnya tidak dapat memverifikasi update baru; pasang build baru secara manual satu kali.
- Di Linux, pembaruan otomatis hanya untuk **AppImage**. Paket DEB/RPM diperbarui manual melalui package manager.
- Versi portable Windows tidak ikut diperbarui otomatis; gunakan installer NSIS agar pembaruan dapat dipasang.
- Jika kunci privat hilang, pengguna tidak dapat menerima pembaruan berikutnya sampai aplikasi dipasang ulang dengan kunci baru. Simpan cadangan kunci di tempat aman.

### Menjalankan build unsigned

**Windows**: saat SmartScreen muncul, pilih **More info** lalu **Run anyway**. Versi portable tidak perlu dipasang.

**macOS**: aplikasi diberi ad-hoc signature tetapi tidak dinotarisasi. Klik kanan aplikasi lalu **Open** pada peluncuran pertama. Bila tetap diblokir:

```bash
xattr -cr "/Applications/Rizki Motor.app"
```

**Linux**:

```bash
chmod +x RizkiMotor_*_amd64.AppImage
./RizkiMotor_*_amd64.AppImage

# Debian/Ubuntu
sudo apt install ./RizkiMotor_*_amd64.deb

# Fedora/RHEL
sudo dnf install ./RizkiMotor_*_amd64.rpm
```

Selalu verifikasi unduhan dengan `SHA256SUMS.txt`:

```bash
sha256sum -c SHA256SUMS.txt          # Linux
shasum -a 256 -c SHA256SUMS.txt      # macOS
```

## Pengujian

```bash
npx tsc --noEmit                                       # pemeriksaan tipe frontend
npm run build                                          # build frontend
cargo test --manifest-path src-tauri/Cargo.toml        # unit test backend
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

CI [`.github/workflows/ci.yml`](.github/workflows/ci.yml) menjalankan pemeriksaan tipe dan build frontend di **Node 22 & 24**, serta **clippy** dan **test Rust** di Windows. Dependabot memantau pembaruan npm, Cargo, dan GitHub Actions setiap minggu.

## Struktur proyek

```
src/                    Antarmuka React
  pages/                Halaman: DashboardHome, POS, Transaksi, Laporan, Daftar Belanja, dll.
  auth.ts, sales.ts     Tipe, API, dan aturan hak akses
  purchases.ts          Tipe, API, dan cetak surat pesanan A4
  reports.ts            Periode laporan, CSV, dan cetak A4
  devMock.ts            Data tiruan saat `npm run dev` di browser
src-tauri/
  src/*.rs              Perintah Tauri (auth, products, sales, purchases, debts, reports, printer, bluetooth, settings)
  migrations            Dibangun di masing-masing modul via `init_schema`
  gen/android           Proyek Android (Tauri mobile) dan plugin Kotlin printer Bluetooth
scripts/
  release-notes.mjs     Membuat catatan rilis dari CHANGELOG.md
.github/
  workflows/ci.yml      CI: tipe, build, clippy, test
  workflows/android.yml Build APK Android yang ditandatangani dan dilampirkan ke rilis
  workflows/release.yml Build multi-platform dan publikasi rilis
  dependabot.yml        Pembaruan dependensi mingguan
```

## Penyimpanan data

Database SQLite tersimpan di folder data aplikasi sesuai platform dan tidak terhapus saat aplikasi diperbarui:

- **Windows**: `%APPDATA%\com.rizkimotor.app\rizkimotor.db`
- **macOS**: `~/Library/Application Support/com.rizkimotor.app/rizkimotor.db`
- **Linux**: `~/.local/share/com.rizkimotor.app/rizkimotor.db`
- Android: folder data privat aplikasi, tidak terlihat dari file manager. Data ikut terhapus saat aplikasi di-uninstall atau data aplikasinya dibersihkan.

Cadangkan berkas tersebut secara berkala, terutama sebelum melakukan reset riwayat penjualan.

Laporan CSV disimpan di `Documents/Rizki Motor/Laporan` pada folder pengguna, dengan cadangan di folder data aplikasi (`Laporan`) bila folder Dokumen tidak dapat ditulis. Di Android, laporan CSV selalu disimpan di folder `Laporan` dalam data aplikasi.

## Teknologi

- Tauri 2 + Rust (rusqlite bundled, argon2 untuk hash password)
- React 19 + TypeScript + Vite
- Cetak thermal via Windows spooler RAW, TCP printer jaringan (IP:9100), atau Bluetooth RFCOMM (Android)
- GitHub Actions CI + release multi-platform dengan Dependabot
