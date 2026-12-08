# Rizki Motor POS

Aplikasi point of sale (POS) untuk toko sparepart motor, dibangun dengan Tauri 2, React 19, TypeScript, dan SQLite. Tampilan berbahasa Indonesia dengan mode terang dan gelap, tersedia untuk **Windows**, **macOS**, **Linux**, dan **Android**.

[![CI](https://github.com/rtaserver/rizkimotor-app/actions/workflows/ci.yml/badge.svg)](https://github.com/rtaserver/rizkimotor-app/actions/workflows/ci.yml)
[![Release](https://github.com/rtaserver/rizkimotor-app/actions/workflows/release.yml/badge.svg)](https://github.com/rtaserver/rizkimotor-app/actions/workflows/release.yml)

## Mulai

| Cara memakai | Baca |
| --- | --- |
| Menjalankan di komputer sendiri | [Quick start: lokal](docs/quick-start/lokal.md) |
| Berbagi data antar perangkat | [Quick start: Supabase](docs/quick-start/supabase.md) |
| Memasang di Android | [Quick start: Android](docs/quick-start/android.md) |
| Memahami cara kerjanya | [Learn](docs/learn/README.md) |
| Konfigurasi dan variabel lingkungan | [Reference](docs/reference/configuration.md) |

Dokumentasi lengkap ada di [`docs/`](docs/README.md). Yang dijelaskan di sana: peran dan izin, katalog, stok, kasir, utang, daftar belanja, laporan, sinkronisasi, dan printer.

## Platform yang didukung

| Platform | Berkas rilis | Catatan |
| --- | --- | --- |
| Windows 10/11 (x64) | NSIS `.exe`, MSI, portable `.exe` | Cetak thermal langsung lewat Windows spooler atau printer jaringan IP:9100 |
| macOS 11+ (universal) | DMG untuk Apple Silicon & Intel | Printer jaringan IP:9100; cetak langsung hanya di Windows |
| Linux x64 (glibc 2.35+) | AppImage, DEB, RPM | WebKitGTK 4.1 (Ubuntu 22.04 atau lebih baru); printer jaringan IP:9100 |
| Android 7.0+ (universal: arm64-v8a, armeabi-v7a, x86, x86_64) | APK | Printer Bluetooth (sudah dipasangkan) atau jaringan IP:9100; pembaruan diperiksa dari aplikasi, APK diunduh lewat browser lalu dipasang manual |

Build desktop **belum ditandatangani** (unsigned). Tidak ada sertifikat code signing Windows, Developer ID macOS, maupun notarization. APK Android ditandatangani dengan keystore rilis proyek. Cara memasang build unsigned ada di [Rilis](docs/guides/rilis.md#menjalankan-build-unsigned).

## Pengujian

```bash
npm run test                                           # modul TypeScript murni
cargo test --manifest-path src-tauri/Cargo.toml        # unit test backend
```

Pemeriksaan lengkap yang dijalankan CI ada di [Pengujian](docs/guides/pengujian.md).

## Teknologi

- Tauri 2 + Rust (rusqlite bundled, argon2 untuk hash password)
- React 19 + TypeScript + Vite
- Cetak thermal via Windows spooler RAW, TCP printer jaringan (IP:9100), atau Bluetooth RFCOMM (Android)
- GitHub Actions CI + release multi-platform dengan Dependabot

Riwayat perubahan ada di [`CHANGELOG.md`](CHANGELOG.md).