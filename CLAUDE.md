# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project overview

**Rizki Motor POS** is an offline-first point-of-sale app for a motorcycle spare-part shop: a Tauri 2 application (desktop: Windows/macOS/Linux; mobile: Android) with a React 19 + TypeScript + Vite frontend (`src/`) and a Rust backend (`src-tauri/`) backed by a local SQLite database (`rizkimotor.db`, rusqlite bundled). SQLite is always the working database; optional sync replicates row changes to Supabase, Google Sheets, or Firebase Firestore.

All user-facing UI text, error messages, docs, and code comments are **Indonesian**. Keep new strings, comments, docs, and commit messages in Indonesian (commits follow Conventional Commits: `feat:`, `fix:`, `chore(release): x.y.z`).

Detailed design and configuration docs live in `docs/` (`docs/learn/README.md` for concepts, `docs/reference/configuration.md` for env vars/config fields, `docs/guides/pengujian.md` for test commands, `docs/guides/rilis.md` for releases).

## Commands

Prerequisites: Node.js 22+ and Rust stable (edition 2024, rustc 1.85+).

```bash
npm install
npm run dev                 # Vite only in a browser; src/devMock.ts fakes the Tauri backend
npm run tauri:dev          # full Tauri app with hot reload
npm run build              # tsc -b && vite build  (required before Rust checks, see gotchas)
npx tsc --noEmit           # frontend type check

npm run test               # vitest run (8 test files, pure TS modules only)
npx vitest run src/cart.test.ts        # single frontend test file
npx vitest run -t "name"               # single frontend test by name

cargo test --manifest-path src-tauri/Cargo.toml                 # Rust unit tests (inline in each src/*.rs)
cargo test --manifest-path src-tauri/Cargo.toml <name>          # single Rust test
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check

npm run docs:check         # node scripts/docs-check.mjs
npm run tauri:build        # installer for the current platform
npm run tauri -- android build --apk   # local Android APK (needs SDK/NDK, see docs/quick-start/android.md)
```

CI (`.github/workflows/ci.yml`) runs, on every push/PR to `master`: type check, vitest, and build on Node 22 & 24; `docs:check`; Rust `cargo check --all-targets`, `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` on Windows; and `cargo check --target aarch64-linux-android --lib` for Android. The Release workflow only runs after CI succeeds on `master` (or manually via `workflow_dispatch`) and validates that the version matches across `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, and `CHANGELOG.md` (see `scripts/release-notes.mjs`).

## Architecture

### Process startup (`src-tauri/src/lib.rs`, `src-tauri/src/auth.rs`)

- `lib.rs::run()` registers all Tauri commands in one `generate_handler!` list, then:
  - Desktop: `instance::acquire_before_build()` locks `rizkimotor.lock` before the window/webview is created. Android/iOS: `instance::acquire_from_app()` locks after build, still before the DB opens (only one process per data folder).
  - `auth::AppState::open()` opens `rizkimotor.db`, runs each module's `init_schema` (auth, products, settings, customers, debts, sales, purchases, sync), loads/creates `database.json`, bootstraps sync triggers, and installs a SQLite update hook that wakes the sync thread whenever `sync_outbox` changes.
  - `backup::start_daily()` (daily `VACUUM INTO` backups, keep 5, restorable by Owner), `database::start_sync()` (sync loop), and `realtime::start()` (Supabase websocket acceleration) are spawned.
- `AppState` is the single shared state: `Mutex<Connection>`, current session, `DatabaseConfig`, `SyncStatus`, `sync_lock`, `sync_wake` condvar, `config_path`, session token. Commands take `State<AppState>`.
- Commands are grouped per domain in `src-tauri/src/*.rs`: `auth`, `products`, `customers`, `debts`, `sales`, `purchases`, `reports`, `settings`, `printer`, `bluetooth`, `database`, `sync`, `firebase`, `realtime`, `backup`, `apk`, `instance`, `search`, `stock`.

### Frontend (`src/`)

- `src/App.tsx` is the gate: it calls `authApi.status()` and `databaseApi.status()` and renders setup / login / database setup / connecting / dashboard. `src/pages/Dashboard.tsx` maps the active module key to its page.
- Each domain has a typed API wrapper (`src/auth.ts`, `products.ts`, `sales.ts`, `purchases.ts`, `customers.ts`, `debts.ts`, `reports.ts`, `settings.ts`, `database.ts`, `backup.ts`) that calls `invoke("<rust_command>")` from `@tauri-apps/api/core`. Rust commands use `#[serde(rename_all = "camelCase")]` structs, so TS types mirror Rust field names in camelCase.
- Pages live in `src/pages/`. Pure logic shared with the backend or unit-tested lives at `src/*.ts`: `cart.ts`, `search.ts` (must mirror `src-tauri/src/search.rs`), `reportPeriod.ts`, `reports.ts`, `receiptBlocks.ts` (receipt content model), `receiptPng.ts` (canvas rendering), `receiptSave.ts`, `priceCode.ts`, `image.ts`, `apkUpdate.ts`.
- `src/ui.tsx` holds shared UI primitives (toasts, modals, error state, theme toggle); `src/errors.ts` translates raw backend/SQLite errors into Indonesian messages via regex rules.
- `src/devMock.ts` intercepts `invoke` only when running `npm run dev` outside Tauri (`src/main.tsx` checks `import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)`). It duplicates the backend's module keys (`MENU_KEYS` mirrors `MODULES` in `auth.rs`) and sample data — browser dev only.
- Theme boot script is `public/theme.js` (production CSP forbids inline scripts). Fonts/colors live in `src/theme.css`, `src/App.css`.

### Authorization

- Roles: `owner`, `admin`, `pegawai`. `MODULES` in `src-tauri/src/auth.rs` is the single source of truth for which module each role may open; every command guards with `require_role(&state, ALL | MANAGERS | OWNER)`.
- The frontend never stores a role policy: `AuthUser.modules` is computed by Rust (`modules_for`) and `modulesFor(user)` in `src/auth.ts` filters the menu by those keys. Because of this, closing a module only needs changing `MODULES` + command guards.
- `scripts/docs-check.mjs` parses `MODULES` from `auth.rs` and fails if the permission table in `docs/learn/README.md` disagrees or if any doc link/anchor is broken.

### Stock (`src-tauri/src/stock.rs`)

- Stock is a ledger, not a single overwritten number: stock = `stock_base` + sum of `stock_movements.change` after sync. `stock.rs` is the only module that writes `products.stock`; other modules (sales, purchases, products) call into it. Negative stock is refused (DB has `CHECK (stock >= 0)`).

### Sync (`src-tauri/src/sync.rs`, `database.rs`, `realtime.rs`, `firebase.rs`)

- Modes in `database.json`: `local` (SQLite only), `supabase`, `sheets`, `firestore`. Configuration and validation live in `database.rs`; `looks_like_service_role()` rejects `service_role`/`sb_secret_*`/JWT secrets for `supabaseKey`.
- Local triggers on every table listed in `sync.rs::TABLES` write JSON row payloads to `sync_outbox` (coalescing pending changes per entity + row via DELETE then INSERT). `sync_meta.applying = '1'` suppresses triggers while remote events are applied.
- `database::start_sync()` loops every 4 seconds (a condvar wakes it earlier when the update hook or Realtime fires). `sync::sync_once()` sends outbox batches (backend-specific: Supabase REST, Apps Script `push`/`pull`, Firestore REST `commit`/`runQuery`) and then pulls events from a cursor, applying them with `INSERT ... ON CONFLICT(id) DO UPDATE`; `sync_seen` deduplicates, `sync_errors` records failures with retry support (`database_retry_failed`).
- `realtime.rs` is only a Supabase Realtime websocket accelerator; Google Sheets and Firestore are poll-only (`realtime = "off"`, UI shows **Polling Firestore** / Sheets online). Backend setup material and server-side schemas: `supabase/schema.sql` (+ `supabase/README.md`), `google-sheets/Code.gs` (+ README), `firebase/firestore.rules` (+ README). `database_schema_sql` embeds `supabase/schema.sql` via `include_str!`.
- Row IDs use a 12-bit device slot + 39-bit device hash/random component, and auto-generated numbers embed the device code (`INV-251205-0001-001`, `RM-001-0001`, `PO-20251205-001-0001`) so devices don't collide.

### Platform-specific code

- **Printing** (`printer.rs`): `windows` mode uses the Windows spooler (Win32 APIs, `#[cfg(windows)]`), `network` sends raw ESC/POS to IP:9100 on all platforms, `bluetooth` sends SPP on Android via the Kotlin plugin `src-tauri/gen/android/app/src/main/java/com/rizkimotor/app/BluetoothPrinterPlugin.kt` (`bluetooth.rs` wraps it). Paper width 58/80 mm.
- **Updates**: desktop uses `tauri-plugin-updater` + `tauri-plugin-process` (registered under `#[cfg(desktop)]`, permissions in `src-tauri/capabilities/desktop.json`); Android checks GitHub releases, downloads the APK in Rust (`apk.rs`) and opens the system installer via `ApkInstallerPlugin.kt`. UI: `src/updater.ts`, `UpdateProvider.tsx`, `UpdateDialog.tsx`, `apkUpdate.ts`.
- **Backup** (`backup.rs`): `VACUUM INTO` snapshots in `<app data>/Cadangan/rizkimotor-YYYYMMDD-HHMMSS.db`, kept to 5, restore validates with `PRAGMA integrity_check` and the `users` table, then forces re-login.
- **Android project**: `src-tauri/gen/android/` is checked in, including build intermediates; hand-edit only the app Kotlin sources (`src/main/java/com/rizkimotor/app/...`) and `gradle` config, not generated build output.
- Product data location: `<app data>\rizkimotor.db` (Windows: `%APPDATA%\com.rizkimotor.app\`), alongside `database.json` and `Cadangan/`.

## Gotchas

- **Build the frontend before any Rust command**: `tauri::generate_context!()` embeds `../dist`, so run `npm run build` (or at least have a fresh `dist/`) before `cargo check`/`clippy`/`test`. CI does exactly that.
- Rust tests are inline `#[cfg(test)] mod tests` blocks at the bottom of each `src-tauri/src/*.rs` file, using in-memory/temp SQLite connections; there is no `src-tauri/tests/` directory.
- Frontend tests cover pure modules only (no React, no `invoke`); see `src/*.test.ts`. There is no ESLint/Prettier config in the repo — follow the existing formatting (2-space indentation, double quotes, semicolons in TS).
- Never write `products.stock` outside `stock.rs`; every stock change must create a `stock_movements` row.
- When adding a table/column that must sync, update `TABLES` (and column allowlists) in `src-tauri/src/sync.rs`, the module's `init_schema`, and the backend schema/READMEs if relevant.
- Permission changes require updating both `MODULES` in `src-tauri/src/auth.rs` and the table in `docs/learn/README.md` (and `MENU_KEYS` in `src/devMock.ts` for browser dev), or `npm run docs:check` fails.
- Documentation is treated as part of the product: every fact should have exactly one canonical place (Quick start / Learn / Reference), and `docs:check` validates all relative links and anchors in `docs/` and `README.md`.
- Release version bumps must touch `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, plus a `## [x.y.z] - YYYY-MM-DD` section in `CHANGELOG.md`.
- Updater signing keys: `tauri-updater.key` / `.pub` are gitignored; only the public key in `src-tauri/tauri.conf.json` is committed. Never commit private keys or real credentials.
- UI strings and error messages are Indonesian and use plain everyday wording; `src/errors.ts` maps raw SQLite/Tauri errors to friendly Indonesian messages, so backend errors should stay human-readable too.
