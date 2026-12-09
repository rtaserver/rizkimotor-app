# Rilis

Membuat versi baru, memasang APK, dan mengirim pembaruan ke perangkat yang sudah terpasang.

Rilis hanya mengganti aplikasi; database SQLite lokal tiap perangkat tetap tersimpan. Dalam mode Supabase, perubahan data disinkronkan antarperangkat; lihat [sinkronisasi](../learn/README.md#sinkronisasi).

Changelog lengkap ada di [`CHANGELOG.md`](../../CHANGELOG.md), mengikuti format Keep a Changelog dan Semantic Versioning.

## Membuat rilis baru

1. Perbarui versi di `package.json`/`package-lock.json`, `src-tauri/tauri.conf.json`, dan `src-tauri/Cargo.toml`/`src-tauri/Cargo.lock` (harus sama).
2. Tambahkan bagian `## [versi] - YYYY-MM-DD` di `CHANGELOG.md`.
3. Commit dan push ke `master`.

Workflow [`.github/workflows/release.yml`](../../.github/workflows/release.yml) akan otomatis:

- membaca versi dari `package.json` dan membuat tag `v<versi>` sesuai versi aplikasi,
- memvalidasi versi di semua berkas serta bagian changelog sebelum build dimulai,
- membangun **Windows x64** (NSIS, MSI, portable EXE),
- membangun **macOS universal** (DMG dengan ad-hoc signature, tanpa sertifikat),
- membangun **Linux x64** (AppImage, DEB, RPM),
- membuat manifest pembaruan `latest.json` beserta tanda tangan minisign,
- membuat checksum `SHA256SUMS.txt` untuk semua aset rilis, termasuk `latest.json` dan APK Android,
- mempublikasikan GitHub Release beserta semua berkas.

APK Android universal juga dibangun oleh workflow **Release** ini dan termasuk dalam `SHA256SUMS.txt`; lihat [APK Android](#apk-android).

Rilis otomatis berjalan setelah CI sukses untuk push ke branch default `master`; workflow tidak dipicu oleh push tag saja. Tag `v<versi>` dibuat saat rilis dipublikasikan. Jika versi tersebut sudah dirilis, workflow hanya memvalidasi lalu berhenti tanpa build ulang.

Untuk menerbitkan ulang atau memperbaiki rilis versi saat ini, jalankan workflow **Release** secara manual (`workflow_dispatch`) dari **Actions > Release > Run workflow**. Mode manual selalu menimpa rilis dan aset dengan tag yang sama (termasuk `latest.json` dan signature), sehingga cocok untuk memulihkan rilis yang asetnya hilang. Pada mode manual, semua build tetap dijalankan.

Catatan rilis juga dapat dibuat secara lokal:

```bash
node scripts/release-notes.mjs v0.1.0
```

## Memasang APK Android

Cara termudah: buka **Pengaturan > Pembaruan Aplikasi** di aplikasi, tekan **Unduh & Pasang**, lalu setujui pemasangan saat pemasang Android muncul. APK diunduh di dalam aplikasi. Langkah manual berikut dipakai untuk pemasangan pertama atau bila pembaruan dari aplikasi gagal:

1. Unduh `RizkiMotor_<versi>_android-universal.apk` dari [halaman rilis terbaru](https://github.com/rtaserver/rizkimotor-app/releases/latest) di perangkat Android.
2. Buka berkas APK dari notifikasi unduhan atau aplikasi file manager. Jika sistem meminta, izinkan pemasangan dari sumber tersebut.
3. Lanjutkan pemasangan. Jika Rizki Motor sudah terpasang, APK baru memperbarui instalasi lama dan data tetap tersimpan selama APK ditandatangani dengan kunci yang sama.

Catatan:

- APK universal mendukung ABI arm64-v8a, armeabi-v7a, x86, dan x86_64 pada Android 7.0 atau lebih baru.
- Printer Bluetooth harus sudah dipasangkan dari pengaturan Bluetooth Android. Di pengaturan aplikasi, pilih mode **Printer Bluetooth**, lalu pilih printer dari daftar. Daftar hanya menampilkan perangkat yang sudah dipasangkan. Izinkan akses Bluetooth saat diminta.
- Android memeriksa versi terbaru, mengunduh APK, dan membuka pemasang sistem dari dalam aplikasi (lihat [Pembaruan aplikasi](#pembaruan-aplikasi)). Pemasangan tetap butuh persetujuan pengguna di layar Android.
- Laporan CSV disimpan di data aplikasi dan belum bisa dibuka dari file manager. Cetak laporan dan simpan sebagai PDF memakai dialog cetak sistem.
- APK ini belum diuji di perangkat Android fisik.

## APK Android

Workflow **Release** (`.github/workflows/release.yml`) membangun satu APK universal bertanda tangan yang mencakup ABI arm64-v8a, armeabi-v7a, x86, dan x86_64, lalu melampirkannya ke GitHub Release `v<versi>` sebagai `RizkiMotor_<versi>_android-universal.apk`. Untuk membangun ulang dan menimpa aset rilis, jalankan **Release > Run workflow** secara manual.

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

Simpan cadangan keystore beserta password-nya di tempat aman. Tanpa keystore yang sama, pengguna tidak bisa memasang APK baru di atas instalasi lama. Di Android, aplikasi memeriksa versi terbaru, mengunduh APK di dalam aplikasi, lalu membuka pemasang sistem; pengguna cukup menyetujui pemasangan.

Build APK universal lokal (membutuhkan Android SDK, NDK, JDK, dan keempat target Rust Android di [Reference](../reference/configuration.md#variabel-lingkungan-android)):

```bash
npm run tauri -- android build --apk
```

Untuk build lokal satu ABI saja, tambahkan `--target aarch64`; hasilnya bukan APK universal.

Keystore lokal dibaca dari `src-tauri/gen/android/app/keystore.properties` jika berkas tersebut ada; jika tidak, APK dibangun tanpa tanda tangan. Gunakan path absolut ke keystore dan jangan commit berkas ini (sudah diabaikan oleh `.gitignore`):

```properties
storeFile=C:/path/ke/rizkimotor-release.jks
storePassword=...
keyAlias=rizkimotor
keyPassword=...
```

## Pembaruan aplikasi

Halaman **Pengaturan > Pembaruan Aplikasi** memeriksa rilis terbaru di GitHub, menampilkan catatan rilis, dan menyediakan tombol pembaruan. Pemeriksaan berjalan otomatis saat aplikasi dibuka; jika ada versi baru, dialog pembaruan muncul dengan pilihan **Nanti** atau memasang.

- **Desktop (Windows, macOS, Linux)** — mulai v0.2.0, tombol **Perbarui Sekarang** mengunduh dan memasang pembaruan langsung dari dalam aplikasi, lalu memulai ulang aplikasi secara otomatis.
- **Android** — tombol **Unduh & Pasang** mengunduh `RizkiMotor_<versi>_android-universal.apk` dari rilis GitHub di dalam aplikasi, menampilkan persentase unduhan, lalu membuka pemasang paket Android. Pemakaian pertama meminta izin **Pasang aplikasi tak dikenal** untuk RIZKI MOTOR; setelah diizinkan, tekan tombol sekali lagi. Pemeriksaan memakai GitHub API tanpa token, sehingga tunduk pada batas 60 permintaan per jam per alamat IP; jika batas tercapai, unduh APK langsung dari halaman rilis.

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

## Menjalankan build unsigned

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
