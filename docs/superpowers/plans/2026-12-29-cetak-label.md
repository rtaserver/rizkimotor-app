# Rencana Implementasi: Cetak Label Thermal

> **Untuk pelaksana otomatis:** SUB-SKILL WAJIB: gunakan superpowers:subagent-driven-development atau superpowers:executing-plans untuk menjalankan rencana ini tugas demi tugas. Langkah memakai kotak centang (`- [ ]`).

**Goal:** Menambah halaman **Cetak Label** yang mencetak teks bebas (mis. "Supra X") langsung ke printer thermal lewat ESC/POS dengan huruf besar, tebal, rata tengah, jumlah salinan, dan pratinjau.

**Architecture:** Halaman `src/pages/LabelPage.tsx` memakai logika murni `src/label.ts` untuk pratinjau, lalu memanggil perintah Tauri `print_label`. Rust (`src-tauri/src/printer.rs`) memvalidasi masukan, menyusun byte ESC/POS dengan `GS ! n` dan `ESC E 1`, lalu mengirim lewat `printer::print_document` yang juga dipakai struk (Windows/network/Bluetooth). Modul baru `label` didaftarkan di `MODULES` (`src-tauri/src/auth.rs`), menu di `src/auth.ts` dan `src/pages/Dashboard.tsx`, serta dokumentasi izin.

**Tech Stack:** Tauri 2, Rust (serde, tauri), React 19 + TypeScript + Vite, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-29-cetak-label-design.md`

## Global Constraints

- Semua teks UI, pesan galat, komentar, dan dokumentasi berbahasa Indonesia.
- Tidak ada perubahan database, tabel, atau sinkronisasi. Tidak menyentuh `products.stock`.
- Lebar kolom thermal: `char_width(58) = 32`, `char_width(80) = 48`.
- Ukuran huruf label `2..=4` (kelipatan lebar & tinggi). Byte `GS ! n` = `((size - 1) << 4) | (size - 1)`: 2x = `0x11`, 3x = `0x22`, 4x = `0x33`.
- Jumlah salinan `1..=99`.
- Pesan galat persis: `Teks label wajib diisi.`, `Jumlah salinan harus 1 sampai 99.`, `Ukuran teks harus 2 sampai 4.`
- `src/label.ts` wajib mencerminkan `src-tauri/src/printer.rs`: `labelColumns` ↔ `char_width`, `labelLines` ↔ `label_lines`.
- `MODULES` di `src-tauri/src/auth.rs` adalah satu-satunya sumber kebijakan menu; setiap perintah Tauri dijaga `require_role`.
- Jalankan `npm run build` sebelum perintah Cargo (`tauri::generate_context!()` menyematkan `../dist`).
- Format TS: indentasi 2 spasi, tanda kutip ganda, titik koma. Rust: `cargo fmt`.

## Review Focus

1. Teks berisi kata lebih panjang dari satu baris (mis. `SUPRAX123456` pada 4x/58 mm) → dipecah per karakter, setiap baris muat di lebar kolom, tidak terpotong atau hilang.
2. Teks multi-baris, baris kosong, dan spasi berlebih → baris kosong dilewati, baris lain tetap tercetak rata tengah.
3. Jumlah salinan 0, 100, kosong, atau bukan angka → ditolak di frontend dan Rust dengan pesan Indonesia; bawaan 1.
4. Karakter non-ASCII (emoji, aksen) → tidak membuat backend gagal; diganti `?` oleh `ascii()` seperti struk.
5. Printer belum diatur atau gagal terhubung → pesan galat yang sudah ada tampil sebagai toast, halaman tidak crash; pratinjau tetap memakai kertas 58 mm bila `get_settings` gagal.
6. Pengguna baru: Admin/Owner melihat menu **Cetak Label**, Pegawai tidak, dan `npm run docs:check` tetap lolos karena tabel izin di Learn sama dengan `MODULES`.

---

### Task 1: Penyusun ESC/POS label di `printer.rs`

**Files:**
- Modify: `src-tauri/src/printer.rs` (fungsi baru `label_lines`, `render_label`, konstanta `LABEL_SIZE_MIN`, `LABEL_SIZE_MAX`, `LABEL_COPIES_MAX`; uji di `mod tests`)

**Interfaces:**
- Consumes: `char_width(paper_width: u16) -> usize`, `ascii(&str) -> String`, `push_line(&mut Vec<u8>, &str)`, helper uji `printable_lines(&[u8]) -> Vec<String>`, konstanta `ESC`, `GS` yang sudah ada di `printer.rs`.
- Produces:
  - `pub const LABEL_SIZE_MIN: u8 = 2;`
  - `pub const LABEL_SIZE_MAX: u8 = 4;`
  - `pub const LABEL_COPIES_MAX: u32 = 99;`
  - `fn label_lines(text: &str, columns: usize) -> Vec<String>`
  - `pub fn render_label(text: &str, copies: u32, size: u8, paper_width: u16) -> Result<Vec<u8>, String>`

- [ ] **Step 1: Tulis uji yang gagal di `mod tests` `src-tauri/src/printer.rs`**

Tambahkan helper dan uji berikut di dalam `mod tests` (pada akhir berkas, setelah uji `non_ascii_is_replaced_not_dropped`):

```rust
    fn count_cuts(bytes: &[u8]) -> usize {
        bytes
            .windows(4)
            .filter(|w| *w == [GS, b'V', 66, 0])
            .count()
    }

    #[test]
    fn label_prints_big_bold_centered_text() {
        let bytes = render_label("Supra X", 1, 4, 58).unwrap();
        assert!(bytes.starts_with(&[ESC, b'@']));
        assert!(bytes.windows(3).any(|w| w == [ESC, b'a', 1]));
        assert!(bytes.windows(3).any(|w| w == [ESC, b'E', 1]));
        assert!(bytes.windows(3).any(|w| w == [GS, b'!', 0x33]));
        assert_eq!(printable_lines(&bytes), vec!["Supra X"]);
    }

    #[test]
    fn label_size_bytes_follow_multiplier() {
        for (size, scale) in [(2u8, 0x11u8), (3, 0x22), (4, 0x33)] {
            let bytes = render_label("Supra X", 1, size, 58).unwrap();
            assert!(bytes.windows(3).any(|w| w == [GS, b'!', scale]));
            assert!(bytes.windows(3).any(|w| w == [GS, b'!', 0]));
        }
    }

    #[test]
    fn label_wraps_within_paper_columns() {
        for (paper, size) in [(58u16, 2u8), (58, 3), (58, 4), (80, 2), (80, 4)] {
            let columns = char_width(paper) / size as usize;
            let bytes = render_label("Kampas Rem Depan Original Yamaha", 1, size, paper).unwrap();
            let lines = printable_lines(&bytes);
            assert!(lines.len() > 1);
            for line in lines {
                assert!(
                    line.chars().count() <= columns,
                    "{paper}mm {size}x terlalu panjang: {line}"
                );
            }
        }
    }

    #[test]
    fn label_cuts_once_per_copy() {
        let bytes = render_label("Supra X", 3, 3, 58).unwrap();
        assert_eq!(count_cuts(&bytes), 3);
    }

    #[test]
    fn label_splits_words_longer_than_a_line() {
        assert_eq!(
            label_lines("SUPRAX123456", 4),
            vec!["SUPR", "AX12", "3456"]
        );
        let bytes = render_label("SUPRAX123456", 1, 4, 58).unwrap();
        assert_eq!(printable_lines(&bytes), vec!["SUPRAX12", "3456"]);
    }

    #[test]
    fn label_lines_keep_explicit_lines_and_skip_blank() {
        assert_eq!(
            label_lines("Supra X\n\n  Beat  ", 8),
            vec!["Supra X", "Beat"]
        );
    }

    #[test]
    fn label_rejects_empty_text_and_invalid_input() {
        assert_eq!(
            render_label("   ", 1, 3, 58).unwrap_err(),
            "Teks label wajib diisi."
        );
        assert_eq!(
            render_label("Supra X", 0, 3, 58).unwrap_err(),
            "Jumlah salinan harus 1 sampai 99."
        );
        assert_eq!(
            render_label("Supra X", 100, 3, 58).unwrap_err(),
            "Jumlah salinan harus 1 sampai 99."
        );
        assert_eq!(
            render_label("Supra X", 1, 1, 58).unwrap_err(),
            "Ukuran teks harus 2 sampai 4."
        );
        assert_eq!(
            render_label("Supra X", 1, 5, 58).unwrap_err(),
            "Ukuran teks harus 2 sampai 4."
        );
    }
```

- [ ] **Step 2: Jalankan uji untuk memastikan gagal**

Run: `cargo test --manifest-path src-tauri/Cargo.toml label_`
Expected: FAIL saat kompilasi dengan pesan `cannot find function 'render_label'` / `'label_lines'`.

- [ ] **Step 3: Implementasikan `label_lines` dan `render_label` di `src-tauri/src/printer.rs`**

Tambahkan dekat konstanta `ESC`/`GS`:

```rust
/// Ukuran huruf label: kelipatan lebar & tinggi karakter ESC/POS.
pub const LABEL_SIZE_MIN: u8 = 2;
pub const LABEL_SIZE_MAX: u8 = 4;
/// Batas jumlah salinan per perintah cetak label.
pub const LABEL_COPIES_MAX: u32 = 99;
```

Tambahkan fungsi (misalnya setelah `render`):

```rust
/// Memecah teks label menjadi baris yang muat pada jumlah kolom tertentu.
/// Baris eksplisit dipertahankan, baris kosong dilewati, dan kata yang lebih
/// panjang dari satu baris dipecah per karakter. Harus sama dengan
/// `labelLines` di `src/label.ts`.
fn label_lines(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let words: Vec<&str> = raw.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        let mut current = String::new();
        for word in words {
            if current.is_empty() {
                let mut rest = word.to_string();
                while rest.chars().count() > columns {
                    let chunk: String = rest.chars().take(columns).collect();
                    let consumed = chunk.chars().count();
                    lines.push(chunk);
                    rest = rest.chars().skip(consumed).collect();
                }
                current = rest;
                continue;
            }
            if current.chars().count() + 1 + word.chars().count() <= columns {
                current.push(' ');
                current.push_str(word);
                continue;
            }
            lines.push(std::mem::take(&mut current));
            let mut rest = word.to_string();
            while rest.chars().count() > columns {
                let chunk: String = rest.chars().take(columns).collect();
                let consumed = chunk.chars().count();
                lines.push(chunk);
                rest = rest.chars().skip(consumed).collect();
            }
            current = rest;
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

/// Menyusun label teks ESC/POS. Huruf dicetak rata tengah, tebal, dan
/// diperbesar lebar & tinggi sesuai `size` (2–4 kali). Setiap salinan
/// diakhiri jarak dan perintah potong kertas.
pub fn render_label(
    text: &str,
    copies: u32,
    size: u8,
    paper_width: u16,
) -> Result<Vec<u8>, String> {
    if text.trim().is_empty() {
        return Err("Teks label wajib diisi.".into());
    }
    if !(1..=LABEL_COPIES_MAX).contains(&copies) {
        return Err(format!("Jumlah salinan harus 1 sampai {LABEL_COPIES_MAX}."));
    }
    if !(LABEL_SIZE_MIN..=LABEL_SIZE_MAX).contains(&size) {
        return Err(format!(
            "Ukuran teks harus {LABEL_SIZE_MIN} sampai {LABEL_SIZE_MAX}."
        ));
    }
    let columns = (char_width(paper_width) / size as usize).max(1);
    let lines = label_lines(text, columns);
    let scale = ((size - 1) << 4) | (size - 1);
    let mut out: Vec<u8> = Vec::new();
    for _ in 0..copies {
        out.extend_from_slice(&[ESC, b'@']);
        out.extend_from_slice(&[ESC, b'a', 1]);
        out.extend_from_slice(&[ESC, b'E', 1]);
        out.extend_from_slice(&[GS, b'!', scale]);
        for line in &lines {
            push_line(&mut out, line);
        }
        out.extend_from_slice(&[GS, b'!', 0]);
        out.extend_from_slice(&[ESC, b'E', 0]);
        push_line(&mut out, "");
        push_line(&mut out, "");
        out.extend_from_slice(&[GS, b'V', 66, 0]);
    }
    Ok(out)
}
```

- [ ] **Step 4: Jalankan uji untuk memastikan lulus**

Run: `cargo test --manifest-path src-tauri/Cargo.toml label_`
Expected: semua uji berawalan `label_` PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/printer.rs
git commit -m "feat: penyusun perintah ESC/POS cetak label thermal"
```

---

### Task 2: Perintah `print_label`, pengiriman jenis dokumen, dan modul izin

**Files:**
- Modify: `src-tauri/src/printer.rs` (`print_document`, `print`, `windows_print_raw`, perintah `print_label`, konstanta `STRUK`/`LABEL`)
- Modify: `src-tauri/src/lib.rs` (daftarkan `printer::print_label`)
- Modify: `src-tauri/src/auth.rs` (tambah modul `label` di `MODULES` dan sesuaikan uji)

**Interfaces:**
- Consumes: `render_label(text: &str, copies: u32, size: u8, paper_width: u16) -> Result<Vec<u8>, String>` (Task 1); `crate::auth::{AppState, MANAGERS, require_role}`; `crate::settings::load(&Connection) -> Settings`; `crate::bluetooth::print`.
- Produces:
  - `pub const STRUK: &str = "Struk";`
  - `pub const LABEL: &str = "Label";`
  - `pub async fn print_document(app: &AppHandle, settings: &Settings, bytes: &[u8], kind: &str) -> Result<String, String>`
  - `pub async fn print(app: &AppHandle, settings: &Settings, bytes: &[u8]) -> Result<String, String>` (tetap ada, memanggil `print_document(..., STRUK)`)
  - `#[tauri::command] pub async fn print_label(app: AppHandle, state: State<'_, AppState>, text: String, copies: u32, size: u8) -> Result<String, String>`
  - `MODULES` berisi `("label", MANAGERS)` setelah `("barcode", MANAGERS)`.

- [ ] **Step 1: Tulis uji yang gagal untuk kebijakan modul di `src-tauri/src/auth.rs`**

Ubah dua uji yang sudah ada di `mod tests` `src-tauri/src/auth.rs`:

Pada `module_keys_are_unique_and_ordered`, ganti `assert_eq!(MODULES.len(), 12);` menjadi:

```rust
        assert_eq!(MODULES.len(), 13);
```

Pada `every_role_gets_the_menu_its_guards_allow`, tambahkan `"label",` setelah `"barcode",` di daftar `modules_for(Role::Admin)`, dan tambahkan uji baru:

```rust
    #[test]
    fn label_module_is_for_managers_only() {
        assert!(modules_for(Role::Owner).contains(&"label".to_string()));
        assert!(modules_for(Role::Admin).contains(&"label".to_string()));
        assert!(!modules_for(Role::Pegawai).contains(&"label".to_string()));
    }
```

- [ ] **Step 2: Jalankan uji untuk memastikan gagal**

Run: `cargo test --manifest-path src-tauri/Cargo.toml auth::tests`
Expected: FAIL karena `MODULES.len()` masih 12 dan `"label"` belum ada.

- [ ] **Step 3: Implementasikan kebijakan modul di `src-tauri/src/auth.rs`**

Di `MODULES`, tambahkan setelah `("barcode", MANAGERS),`:

```rust
    ("label", MANAGERS),
```

- [ ] **Step 4: Refaktor `printer::print` menjadi `print_document` dengan jenis dokumen**

Di `src-tauri/src/printer.rs`, tambahkan dekat konstanta label:

```rust
pub const STRUK: &str = "Struk";
pub const LABEL: &str = "Label";
```

Ganti isi `print` menjadi:

```rust
/// Mengirim data mentah ke printer sesuai pengaturan. `kind` dipakai untuk
/// pesan hasil dan nama pekerjaan cetak: `STRUK` atau `LABEL`.
pub async fn print_document(
    app: &AppHandle,
    settings: &Settings,
    bytes: &[u8],
    kind: &str,
) -> Result<String, String> {
    if bytes.is_empty() {
        return Err(format!("Data {} kosong.", kind.to_lowercase()));
    }
    match settings.printer_mode.as_str() {
        "bluetooth" => {
            crate::bluetooth::print(app, &settings.printer_bluetooth_address, bytes).await?;
            Ok(format!(
                "{kind} dikirim ke printer Bluetooth {}.",
                settings.printer_bluetooth_name
            ))
        }
        "network" => {
            let (ip, port, data) = (
                settings.printer_ip.clone(),
                settings.printer_port,
                bytes.to_vec(),
            );
            blocking(move || print_network(&ip, port, &data)).await?;
            Ok(format!(
                "{kind} dikirim ke printer jaringan {}:{}.",
                settings.printer_ip, settings.printer_port
            ))
        }
        _ => {
            #[cfg(windows)]
            {
                let (name, data, title) = (
                    settings.printer_name.clone(),
                    bytes.to_vec(),
                    format!("{kind} Rizki Motor"),
                );
                blocking(move || windows_print_raw(&name, &data, &title)).await?;
                Ok(format!(
                    "{kind} dikirim ke printer {}.",
                    settings.printer_name
                ))
            }
            #[cfg(not(windows))]
            {
                Err(
                    "Cetak langsung hanya didukung di Windows. Gunakan mode printer jaringan."
                        .into(),
                )
            }
        }
    }
}

/// Mengirim data struk ke printer.
pub async fn print(app: &AppHandle, settings: &Settings, bytes: &[u8]) -> Result<String, String> {
    print_document(app, settings, bytes, STRUK).await
}
```

Ubah `windows_print_raw` agar menerima judul dokumen:

```rust
fn windows_print_raw(printer_name: &str, bytes: &[u8], doc_title: &str) -> Result<(), String> {
```

dan pada pembuatan `doc_name`, ganti

```rust
        let mut doc_name: Vec<u16> = "Struk Rizki Motor"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
```

menjadi

```rust
        let mut doc_name: Vec<u16> = doc_title
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
```

- [ ] **Step 5: Tambahkan perintah `print_label` di `src-tauri/src/printer.rs`**

Tambahkan impor di bagian atas berkas:

```rust
use crate::auth::{AppState, MANAGERS, require_role};
use tauri::{AppHandle, State};
```

(hapus `use tauri::AppHandle;` yang lama agar tidak ganda), lalu tambahkan:

```rust
#[tauri::command]
pub async fn print_label(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    copies: u32,
    size: u8,
) -> Result<String, String> {
    require_role(&state, MANAGERS)?;
    // Database dikunci hanya saat membaca pengaturan, agar tidak tertahan saat mencetak.
    let settings = {
        let conn = state.db.lock().map_err(|_| "Database tidak tersedia.")?;
        crate::settings::load(&conn)
    };
    let bytes = render_label(&text, copies, size, settings.paper_width)?;
    print_document(&app, &settings, &bytes, LABEL).await
}
```

- [ ] **Step 6: Daftarkan perintah di `src-tauri/src/lib.rs`**

Di `generate_handler!`, tambahkan setelah `settings::test_print,`:

```rust
        printer::print_label,
```

- [ ] **Step 7: Jalankan uji dan pemeriksaan Rust**

Run:
```bash
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
```
Expected: semua uji PASS, clippy tanpa peringatan, fmt lolos.

- [ ] **Step 8: Commit**

```bash
git add src-tauri/src/printer.rs src-tauri/src/lib.rs src-tauri/src/auth.rs
git commit -m "feat: perintah print_label dengan ukuran dan jumlah salinan"
```

---

### Task 3: Logika murni label di frontend

**Files:**
- Create: `src/label.ts`
- Test: `src/label.test.ts`

**Interfaces:**
- Consumes: tidak ada (hanya `invoke` dari `@tauri-apps/api/core`).
- Produces:
  - `export type LabelSizeKey = "sedang" | "besar" | "sangat-besar";`
  - `export type LabelSize = { key: LabelSizeKey; label: string; multiplier: number };`
  - `export const LABEL_SIZES: LabelSize[]`
  - `export const LABEL_COPIES_MAX = 99;`
  - `export const labelColumns = (paperWidth: number): number => paperWidth >= 80 ? 48 : 32;`
  - `export const labelLineChars = (paperWidth: number, multiplier: number): number => Math.max(1, Math.floor(labelColumns(paperWidth) / Math.max(1, multiplier)));`
  - `export function labelLines(text: string, columns: number): string[]`
  - `export function labelInputError(text: string, copies: number): string | null`
  - `export const labelApi = { print: (text: string, copies: number, size: number) => invoke<string>("print_label", { text, copies, size }) };`

- [ ] **Step 1: Tulis uji yang gagal di `src/label.test.ts`**

```ts
import { describe, expect, it } from "vitest";
import {
  LABEL_COPIES_MAX,
  LABEL_SIZES,
  labelColumns,
  labelInputError,
  labelLineChars,
  labelLines,
} from "./label";

describe("tata letak label thermal", () => {
  it("memakai lebar kolom kertas 58 dan 80 mm", () => {
    expect(labelColumns(58)).toBe(32);
    expect(labelColumns(80)).toBe(48);
  });

  it("membagi kolom sesuai kelipatan ukuran huruf", () => {
    expect(labelLineChars(58, 2)).toBe(16);
    expect(labelLineChars(58, 3)).toBe(10);
    expect(labelLineChars(58, 4)).toBe(8);
    expect(labelLineChars(80, 4)).toBe(12);
  });

  it("menyediakan ukuran 2x, 3x, dan 4x", () => {
    expect(LABEL_SIZES.map((size) => size.multiplier)).toEqual([2, 3, 4]);
  });

  it("teks pendek tetap satu baris", () => {
    expect(labelLines("Supra X", 8)).toEqual(["Supra X"]);
  });

  it("memecah teks per kata agar muat satu baris", () => {
    expect(labelLines("Kampas Rem Depan", 10)).toEqual(["Kampas Rem", "Depan"]);
  });

  it("memecah kata yang lebih panjang dari satu baris", () => {
    expect(labelLines("SUPRAX123456", 4)).toEqual(["SUPR", "AX12", "3456"]);
  });

  it("mempertahankan baris eksplisit dan melewati baris kosong", () => {
    expect(labelLines("Supra X\n\n  Beat  ", 8)).toEqual(["Supra X", "Beat"]);
  });

  it("memvalidasi teks dan jumlah salinan sebelum mencetak", () => {
    expect(labelInputError("   ", 1)).toBe("Teks label wajib diisi.");
    expect(labelInputError("Supra X", 0)).toBe(
      `Jumlah salinan harus 1 sampai ${LABEL_COPIES_MAX}.`,
    );
    expect(labelInputError("Supra X", 100)).toBe(
      `Jumlah salinan harus 1 sampai ${LABEL_COPIES_MAX}.`,
    );
    expect(labelInputError("Supra X", 1)).toBeNull();
  });
});
```

- [ ] **Step 2: Jalankan uji untuk memastikan gagal**

Run: `npx vitest run src/label.test.ts`
Expected: FAIL karena `src/label.ts` belum ada (`Cannot find module './label'`).

- [ ] **Step 3: Implementasikan `src/label.ts`**

Isi utama:

```ts
import { invoke } from "@tauri-apps/api/core";

export type LabelSizeKey = "sedang" | "besar" | "sangat-besar";

export type LabelSize = {
  key: LabelSizeKey;
  label: string;
  multiplier: number;
};

export const LABEL_SIZES: LabelSize[] = [
  { key: "sedang", label: "Sedang", multiplier: 2 },
  { key: "besar", label: "Besar", multiplier: 3 },
  { key: "sangat-besar", label: "Sangat Besar", multiplier: 4 },
];

export const LABEL_COPIES_MAX = 99;

/// Lebar kolom printer thermal: 32 untuk kertas 58 mm, 48 untuk 80 mm.
/// Harus sama dengan `char_width` di `src-tauri/src/printer.rs`.
export const labelColumns = (paperWidth: number) => (paperWidth >= 80 ? 48 : 32);

/// Jumlah karakter per baris setelah teks diperbesar.
export const labelLineChars = (paperWidth: number, multiplier: number) =>
  Math.max(1, Math.floor(labelColumns(paperWidth) / Math.max(1, multiplier)));

/// Memecah teks label menjadi baris yang muat, sama dengan `label_lines`
/// di `src-tauri/src/printer.rs`.
export function labelLines(text: string, columns: number): string[] {
  const limit = Math.max(1, columns);
  const lines: string[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const words = raw.trim().split(/\s+/).filter(Boolean);
    if (words.length === 0) continue;
    let current = "";
    const startWithWord = (word: string) => {
      let rest = word;
      while (Array.from(rest).length > limit) {
        const chars = Array.from(rest);
        lines.push(chars.slice(0, limit).join(""));
        rest = chars.slice(limit).join("");
      }
      current = rest;
    };
    for (const word of words) {
      if (!current) {
        startWithWord(word);
        continue;
      }
      if (Array.from(current).length + 1 + Array.from(word).length <= limit) {
        current = `${current} ${word}`;
        continue;
      }
      lines.push(current);
      startWithWord(word);
    }
    if (current) lines.push(current);
  }
  return lines;
}

/// Pesan galat masukan label, atau null bila valid. Sama dengan validasi di
/// `render_label`.
export function labelInputError(text: string, copies: number): string | null {
  if (!text.trim()) return "Teks label wajib diisi.";
  if (!Number.isInteger(copies) || copies < 1 || copies > LABEL_COPIES_MAX) {
    return `Jumlah salinan harus 1 sampai ${LABEL_COPIES_MAX}.`;
  }
  return null;
}

export const labelApi = {
  print: (text: string, copies: number, size: number) =>
    invoke<string>("print_label", { text, copies, size }),
};
```

- [ ] **Step 4: Jalankan uji untuk memastikan lulus**

Run: `npx vitest run src/label.test.ts`
Expected: semua uji PASS.

- [ ] **Step 5: Commit**

```bash
git add src/label.ts src/label.test.ts
git commit -m "feat: logika tata letak dan pratinjau label thermal"
```

---

### Task 4: Halaman Cetak Label dan pendaftaran menu

**Files:**
- Create: `src/pages/LabelPage.tsx`
- Modify: `src/icons.tsx` (tambah `IconLabel` dan entri `ICONS.label`)
- Modify: `src/auth.ts` (`IconName`, `ModuleKey`, `MODULES`)
- Modify: `src/pages/Dashboard.tsx` (impor, `NAV_GROUP`, `case "label"`)
- Modify: `src/App.css` (gaya halaman label)
- Modify: `src/devMock.ts` (`MENU_KEYS` dan mock `print_label`)

**Interfaces:**
- Consumes: `LABEL_SIZES`, `LABEL_COPIES_MAX`, `labelApi`, `labelInputError`, `labelLineChars`, `labelLines` dari `src/label.ts` (Task 3); `settingsApi.get()` dari `src/settings.ts`; `useToast`, `digitsOnly` dari `src/ui.tsx`; `humanError` dari `src/errors.ts`; `IconPrint`, `IconLabel` dari `src/icons.tsx`.
- Produces: komponen default `LabelPage` tanpa props, dipakai di `Dashboard.tsx` untuk kunci modul `"label"`.

- [ ] **Step 1: Tulis uji yang gagal (pemeriksaan tipe dan menu)**

Tambahkan di `src/label.test.ts` uji menu yang mencerminkan `auth.ts`:

```ts
import { MODULES } from "./auth";

describe("menu cetak label", () => {
  it("terdaftar sebagai modul Cetak Label di grup Katalog", () => {
    const menu = MODULES.find((item) => item.key === "label");
    expect(menu).toEqual({ key: "label", label: "Cetak Label", icon: "label" });
  });
});
```

Run: `npx vitest run src/label.test.ts`
Expected: FAIL karena modul `label` belum ada di `MODULES`.

- [ ] **Step 2: Tambahkan ikon `label` di `src/icons.tsx`**

Tambahkan setelah `IconBarcode`:

```tsx
export const IconLabel = (p: Props) => (
  <svg {...base(p)}>
    <path d="M20.6 13.4 13.4 20.6a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8z" />
    <circle cx="7.5" cy="7.5" r="1.2" />
    <path d="M9 12.5h5" />
  </svg>
);
```

Tambahkan `label: IconLabel,` di `ICONS` setelah `barcode: IconBarcode,`.

- [ ] **Step 3: Daftarkan modul di `src/auth.ts`**

- Tambahkan `| "label"` ke `ModuleKey` setelah `| "barcode"`.
- Tambahkan `| "label"` ke `IconName` setelah `| "barcode"`.
- Di `MODULES`, tambahkan setelah baris barcode:

```ts
  { key: "label", label: "Cetak Label", icon: "label" },
```

- [ ] **Step 4: Buat halaman `src/pages/LabelPage.tsx`**

Struktur dan nilai yang dipegang:

- State: `text` (`""`), `copies` (`"1"` sebagai string input), `sizeKey` (`"besar"`), `paperWidth` (`58`), `printing` (`false`).
- `useEffect` saat mount: `settingsApi.get().then((s) => setPaperWidth(s.paperWidth)).catch(() => {});`
- Ukuran terpilih: `LABEL_SIZES.find((item) => item.key === sizeKey) ?? LABEL_SIZES[1]`.
- Pratinjau: `const lines = labelLines(text, labelLineChars(paperWidth, size.multiplier));`
- Validasi saat cetak: `const error = labelInputError(text, Number(copies));` — bila ada, `toast("error", error)` dan berhenti. Jumlah kosong dianggap `1` saat validasi? Tidak: `digitsOnly` membuat input kosong menjadi `""`; gunakan `const copyCount = copies === "" ? 1 : Number(copies);` sehingga kosong = 1.
- Cetak: `setPrinting(true)`, `toast("success", await labelApi.print(text.trim(), copyCount, size.multiplier))`, tangkap galat dengan `toast("error", humanError(err))`, lalu `finally { setPrinting(false); }`.
- Markup utama:

```tsx
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Cetak Label</h1>
          <p>Cetak label nama untuk ditempel pada barang, langsung ke printer thermal.</p>
        </div>
        <div className="page-actions">
          <button
            type="button"
            className="btn btn-primary"
            onClick={print}
            disabled={printing || !text.trim()}
          >
            <IconPrint size={15} /> {printing ? "Mencetak..." : "Cetak Label"}
          </button>
        </div>
      </header>

      <div className="label-layout">
        <section className="card card-pad">
          <div className="stack">
            <label className="field">
              <span>Teks label</span>
              <textarea
                className="textarea"
                value={text}
                onChange={(event) => setText(event.target.value)}
                placeholder="mis. Supra X"
                rows={3}
              />
              <span className="field-help">
                Boleh beberapa baris. Teks dicetak rata tengah, tebal, dan besar.
              </span>
            </label>
            <label className="field" style={{ maxWidth: 180 }}>
              <span>Jumlah salinan</span>
              <input
                className="input"
                inputMode="numeric"
                value={copies}
                onChange={(event) => setCopies(digitsOnly(event.target.value))}
                placeholder="1"
              />
              <span className="field-help">1 sampai {LABEL_COPIES_MAX} salinan.</span>
            </label>
            <div className="field">
              <span>Ukuran teks</span>
              <div className="filter-pills" role="group" aria-label="Ukuran teks label">
                {LABEL_SIZES.map((item) => (
                  <button
                    key={item.key}
                    type="button"
                    className={item.key === sizeKey ? "active" : ""}
                    onClick={() => setSizeKey(item.key)}
                  >
                    {item.label} ({item.multiplier}x)
                  </button>
                ))}
              </div>
              <span className="field-help">
                Kertas {paperWidth} mm · maksimal {labelLineChars(paperWidth, size.multiplier)}{" "}
                karakter per baris.
              </span>
            </div>
          </div>
        </section>

        <section className="card card-pad">
          <h3 className="section-title" style={{ marginBottom: "0.7rem" }}>
            Pratinjau
          </h3>
          <div className={`label-paper label-paper-${paperWidth}`} aria-label="Pratinjau label">
            {lines.length === 0 ? (
              <p className="label-paper-empty">Teks label akan tampil di sini.</p>
            ) : (
              lines.map((line, index) => (
                <div key={index} className={`label-line label-scale-${size.multiplier}`}>
                  {line}
                </div>
              ))
            )}
          </div>
          <p className="small muted" style={{ marginTop: "0.5rem" }}>
            {lines.length > 0
              ? `${copyCount} salinan · ${lines.length} baris · kertas ${paperWidth} mm`
              : `Kertas ${paperWidth} mm`}
          </p>
        </section>
      </div>
    </div>
```

Impor yang diperlukan: `useEffect`, `useState` dari `react`, `IconPrint` dari `../icons`, `LABEL_COPIES_MAX`, `LABEL_SIZES`, `labelApi`, `labelInputError`, `labelLineChars`, `labelLines`, `type LabelSize` dari `../label`, `settingsApi` dari `../settings`, `humanError` dari `../errors`, `digitsOnly`, `useToast` dari `../ui`.

- [ ] **Step 5: Tambahkan gaya di `src/App.css`**

Letakkan dekat gaya `.receipt-paper` (sekitar baris 561) atau setelah gaya barcode:

```css
.label-layout { display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 0.9fr); gap: var(--space-4); align-items: start; }
.label-paper { background: var(--print-paper); color: var(--print-ink); border: 1px solid var(--outline-variant); border-radius: var(--radius-control); padding: 1.25rem 0.9rem; text-align: center; font-family: var(--font-mono); font-weight: 800; line-height: 1.2; min-height: 160px; }
.label-paper-58 { max-width: 58mm; margin-inline: auto; }
.label-paper-80 { max-width: 80mm; margin-inline: auto; }
.label-paper-empty { color: var(--print-muted); font-weight: 400; font-size: var(--font-size-sm); margin: 0; }
.label-line { overflow-wrap: anywhere; }
.label-scale-2 { font-size: 1.05rem; }
.label-scale-3 { font-size: 1.45rem; }
.label-scale-4 { font-size: 1.85rem; }
@media (max-width: 820px) { .label-layout { grid-template-columns: 1fr; } }
```

- [ ] **Step 6: Hubungkan halaman di `src/pages/Dashboard.tsx`**

- Tambahkan `import LabelPage from "./LabelPage";` setelah impor `BarcodePage`.
- Di `NAV_GROUP`, tambahkan `label: "Katalog",` setelah `barcode: "Katalog",`.
- Di `switch (active)`, tambahkan setelah `case "barcode":`:

```tsx
      case "label":
        return <LabelPage />;
```

- [ ] **Step 7: Perbarui `src/devMock.ts`**

- Tambahkan `"label"` ke `MENU_KEYS` setelah `"barcode"`.
- Tambahkan pada `switch (cmd)` dekat mock cetak (mis. setelah `case "test_print"`):

```ts
    case "print_label": {
      const text = String(a.text ?? "").trim();
      if (!text) throw new Error("Teks label wajib diisi.");
      const copies = Number(a.copies ?? 1);
      if (!Number.isInteger(copies) || copies < 1 || copies > 99) {
        throw new Error("Jumlah salinan harus 1 sampai 99.");
      }
      return `Label dikirim ke printer (${copies} salinan).`;
    }
```

- [ ] **Step 8: Jalankan uji, pemeriksaan tipe, dan build**

Run:
```bash
npx vitest run
npx tsc --noEmit
npm run build
```
Expected: semua uji PASS, tidak ada galat tipe, build berhasil.

- [ ] **Step 9: Periksa halaman di mode dev browser**

Run: `npm run dev`
Buka halaman dev di browser, pastikan menu **Cetak Label** muncul di grup Katalog, ketik `Supra X`, ubah ukuran dan jumlah, dan pastikan pratinjau berubah sesuai serta tombol Cetak menampilkan toast dari mock.
Expected: halaman tampil tanpa galat console dan pratinjau mengikuti lebar kertas 58 mm.

- [ ] **Step 10: Commit**

```bash
git add src/pages/LabelPage.tsx src/pages/Dashboard.tsx src/icons.tsx src/auth.ts src/App.css src/devMock.ts src/label.test.ts
git commit -m "feat: halaman cetak label thermal"
```

---

### Task 5: Dokumentasi dan pemeriksaan akhir

**Files:**
- Modify: `docs/learn/README.md` (tabel izin dan penjelasan di bagian "Struk dan printer")
- Modify: `scripts/docs-check.mjs` (`ROWS`)

**Interfaces:**
- Consumes: modul `label` di `src-tauri/src/auth.rs` (Task 2) dan halaman `src/pages/LabelPage.tsx` (Task 4).
- Produces: tabel izin Learn dan `ROWS` yang cocok dengan `MODULES`.

- [ ] **Step 1: Ubah tabel izin di `docs/learn/README.md`**

Ganti baris:

```markdown
| Produk, Kategori, Cetak Barcode | ✓ | ✓ | — |
```

menjadi:

```markdown
| Produk, Kategori, Cetak Barcode, Cetak Label | ✓ | ✓ | — |
```

- [ ] **Step 2: Tambahkan penjelasan cetak label di `docs/learn/README.md`**

Di bagian `## Struk dan printer`, setelah paragraf kalimat yang diawali `**Bekerja.** Pilih mode printer di Pengaturan`, tambahkan paragraf sebelum baris tentang Label barcode:

```markdown
Halaman **Cetak Label** (grup Katalog) mencetak label teks bebas seperti nama barang atau model motor ("Supra X") langsung ke printer thermal yang sama. Teks dicetak rata tengah, tebal, dengan ukuran 2x, 3x, atau 4x lebar dan tinggi huruf ESC/POS; teks dibungkus otomatis mengikuti lebar kertas (32 kolom untuk 58 mm, 48 kolom untuk 80 mm). Jumlah salinan bawaan 1 dan dapat diubah sampai 99. Halaman ini tidak terhubung ke daftar produk.
```

- [ ] **Step 3: Perbarui `ROWS` di `scripts/docs-check.mjs`**

Ganti:

```js
  "Produk, Kategori, Cetak Barcode": ["produk", "kategori", "barcode"],
```

menjadi:

```js
  "Produk, Kategori, Cetak Barcode, Cetak Label": ["produk", "kategori", "barcode", "label"],
```

- [ ] **Step 4: Jalankan pemeriksaan dokumentasi**

Run: `npm run docs:check`
Expected: tidak ada keluaran kegagalan (exit code 0).

- [ ] **Step 5: Jalankan seluruh pemeriksaan CI**

Run:
```bash
npx tsc --noEmit
npm run test
npm run build
npm run docs:check
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```
Expected: semua perintah exit code 0 dan seluruh uji PASS.

- [ ] **Step 6: Commit**

```bash
git add docs/learn/README.md scripts/docs-check.mjs
git commit -m "docs: dokumentasikan fitur cetak label thermal"
```
