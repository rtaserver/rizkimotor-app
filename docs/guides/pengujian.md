# Pengujian

Menjalankan pemeriksaan yang sama dengan CI sebelum mengirim perubahan.

Modul murni (`src/cart.ts`, `src/reportPeriod.ts`, `src-tauri/src/stock.rs`) diuji tanpa memuat aplikasi; lihat [stok](../learn/README.md#stok-dan-pergerakan).

```bash
npx tsc --noEmit                                       # pemeriksaan tipe frontend
npm run build                                          # build frontend
cargo test --manifest-path src-tauri/Cargo.toml        # unit test backend
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

CI [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) menjalankan pemeriksaan tipe dan build frontend di **Node 22 & 24**, serta **clippy** dan **test Rust** di Windows. Dependabot memantau pembaruan npm, Cargo, dan GitHub Actions setiap minggu.
