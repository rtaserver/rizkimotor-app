# Pengujian

Menjalankan pemeriksaan yang sama dengan CI sebelum mengirim perubahan.

Modul murni (`src/cart.ts`, `src/reportPeriod.ts`, `src-tauri/src/stock.rs`) diuji tanpa memuat aplikasi; lihat [stok](../learn/README.md#stok-dan-pergerakan).

```bash
npx tsc --noEmit                                       # pemeriksaan tipe frontend
npx vitest run                                         # unit test frontend
npm run build                                          # build frontend
cargo test --manifest-path src-tauri/Cargo.toml        # unit test backend
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Perubahan kode Android sebaiknya juga diperiksa seperti CI:

```bash
cargo check --manifest-path src-tauri/Cargo.toml --target aarch64-linux-android --lib
cd src-tauri/gen/android && ./gradlew :app:compileUniversalDebugKotlin
```

CI [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) menjalankan pemeriksaan tipe, **vitest**, dan build frontend di **Node 22 & 24**, **clippy** dan **test Rust** di Windows, serta job **Android** yang memasang NDK, menjalankan `cargo check` untuk `aarch64-linux-android`, lalu mengompilasi Kotlin dengan Gradle. Job Android juga menahan rilis, karena workflow **Release** hanya berjalan setelah CI selesai tanpa galat. Dependabot memantau pembaruan npm, Cargo, dan GitHub Actions setiap minggu.
