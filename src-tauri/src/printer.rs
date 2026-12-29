use crate::auth::{AppState, MANAGERS, require_role};
use crate::settings::Settings;
use tauri::{AppHandle, State};

const ESC: u8 = 0x1b;
const GS: u8 = 0x1d;

/// Ukuran huruf label: kelipatan lebar & tinggi karakter ESC/POS.
pub const LABEL_SIZE_MIN: u8 = 2;
pub const LABEL_SIZE_MAX: u8 = 4;
/// Batas jumlah salinan per perintah cetak label.
pub const LABEL_COPIES_MAX: u32 = 99;
pub const STRUK: &str = "Struk";
pub const LABEL: &str = "Label";

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterInfo {
    pub name: String,
    pub is_default: bool,
}

pub struct ReceiptItem {
    pub name: String,
    pub qty: i64,
    pub price: i64,
    pub total: i64,
}

/// Ringkasan utang yang dicetak pada struk khusus utang.
pub struct ReceiptDebt {
    pub amount: i64,
    pub paid: i64,
    pub remaining: i64,
}

pub struct Receipt {
    /// Cetak logo toko di atas nama toko.
    pub logo: bool,
    pub store_name: String,
    pub store_address: String,
    pub store_phone: String,
    pub footer: String,
    pub invoice: String,
    pub date: String,
    pub cashier: String,
    /// Nama pelanggan. Kosong berarti tidak dicetak.
    pub customer: String,
    pub method: String,
    /// Label tipe harga, mis. "Reseller". Kosong berarti tidak dicetak.
    pub price_type: String,
    /// Label tipe harga, mis. "Reseller". Kosong berarti tidak dicetak.
    pub items: Vec<ReceiptItem>,
    pub subtotal: i64,
    pub discount: i64,
    pub total: i64,
    pub paid: i64,
    pub change: i64,
    /// Ringkasan utang. Kosong berarti struk penjualan biasa.
    pub debt: Option<ReceiptDebt>,
    /// Jumlah karakter per baris: 32 untuk kertas 58 mm, 48 untuk 80 mm.
    pub width: usize,
}

/// Lebar karakter untuk printer thermal: 58 mm = 32 kolom, 80 mm = 48 kolom.
pub fn char_width(paper_width: u16) -> usize {
    if paper_width >= 80 { 48 } else { 32 }
}

/// Format angka gaya Indonesia: 35000 -> "35.000".
pub fn money(value: i64) -> String {
    let negative = value < 0;
    let digits = value.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(0x2e as char);
        }
        out.push(ch);
    }
    if negative { format!("-{out}") } else { out }
}

fn ascii(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii() && !c.is_control() {
                c
            } else {
                0x3f as char
            }
        })
        .collect()
}

/// Potong teks agar tidak melebihi lebar kertas.
fn clip(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        text.to_string()
    } else {
        text.chars()
            .take(width.saturating_sub(1))
            .collect::<String>()
            + "~"
    }
}

/// Baris dua kolom: teks kiri, angka rata kanan.
fn two_cols(left: &str, right: &str, width: usize) -> String {
    let right = clip(right, width);
    let right_len = right.chars().count();
    let left = clip(left, width.saturating_sub(right_len + 1));
    let pad = width.saturating_sub(left.chars().count() + right_len);
    format!("{left}{}{right}", " ".repeat(pad.max(1)))
}

fn push_line(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(ascii(text).as_bytes());
    out.push(b'\n');
}

/// Raster logo toko 384x216 piksel, 1 bit per piksel (1 = titik hitam).
const LOGO_WIDTH: usize = 384;
const LOGO_HEIGHT: usize = 216;
static LOGO_RASTER: &[u8] = include_bytes!("../assets/receipt-logo.bin");

/// Menambahkan logo sebagai perintah raster ESC/POS (GS v 0). Logo dicetak
/// selebar 384 titik (48 mm) dan dipusatkan pada kertas 80 mm agar tidak
/// memenuhi seluruh struk.
fn push_logo(out: &mut Vec<u8>, printable_width: usize) {
    let target_width = LOGO_WIDTH;
    let target_height = LOGO_HEIGHT;
    let row_bytes = target_width / 8;
    let paper_bytes = (printable_width / 8).max(row_bytes);
    let left_bytes = (paper_bytes - row_bytes) / 2;
    out.extend_from_slice(&[GS, b'v', b'0', 0]);
    out.extend_from_slice(&[(paper_bytes & 0xff) as u8, (paper_bytes >> 8) as u8]);
    out.extend_from_slice(&[(target_height & 0xff) as u8, (target_height >> 8) as u8]);
    let source_row_bytes = LOGO_WIDTH / 8;
    for y in 0..target_height {
        let source_y = (y * LOGO_HEIGHT) / target_height;
        let row = &LOGO_RASTER[source_y * source_row_bytes..(source_y + 1) * source_row_bytes];
        out.extend(std::iter::repeat_n(0u8, left_bytes));
        out.extend_from_slice(row);
        out.extend(std::iter::repeat_n(
            0u8,
            paper_bytes - left_bytes - row_bytes,
        ));
    }
}

/// Menyusun struk ESC/POS siap kirim ke printer thermal.
pub fn render(receipt: &Receipt) -> Vec<u8> {
    let w = receipt.width.max(24);
    let mut out: Vec<u8> = Vec::new();

    // Inisialisasi printer (ESC @) dan pusatkan teks.
    out.extend_from_slice(&[ESC, b'@']);
    out.extend_from_slice(&[ESC, b'a', 1]);
    if receipt.logo {
        // Logo toko sebagai bitmap 1-bit, diskalakan ke lebar kertas.
        push_logo(&mut out, if w >= 48 { 576 } else { 384 });
        push_line(&mut out, "");
    }
    // Teks ganda lebar & tinggi (ESC ! 0x30) untuk nama toko.
    out.extend_from_slice(&[ESC, b'!', 0x30]);
    push_line(&mut out, &clip(receipt.store_name.trim(), w / 2));
    out.extend_from_slice(&[ESC, b'!', 0x00]);

    if !receipt.store_address.trim().is_empty() {
        push_line(&mut out, &clip(receipt.store_address.trim(), w));
    }
    if !receipt.store_phone.trim().is_empty() {
        push_line(&mut out, &format!("Telp: {}", receipt.store_phone.trim()));
    }

    out.extend_from_slice(&[ESC, b'a', 0]);
    push_line(&mut out, &"-".repeat(w));
    if receipt.debt.is_some() {
        out.extend_from_slice(&[ESC, b'E', 1]);
        push_line(&mut out, "STRUK UTANG");
        out.extend_from_slice(&[ESC, b'E', 0]);
    }
    push_line(&mut out, &format!("No   : {}", receipt.invoice));
    push_line(&mut out, &format!("Tgl  : {}", receipt.date));
    if !receipt.cashier.trim().is_empty() {
        push_line(&mut out, &format!("Kasir: {}", receipt.cashier));
    }
    if !receipt.customer.trim().is_empty() {
        push_line(&mut out, &format!("Pelanggan: {}", receipt.customer));
    }
    if !receipt.price_type.trim().is_empty() {
        push_line(&mut out, &format!("Harga: {}", receipt.price_type));
    }
    push_line(&mut out, &"-".repeat(w));

    for item in &receipt.items {
        for chunk in item.name.split('\n') {
            push_line(&mut out, &clip(&chunk.trim().to_uppercase(), w));
        }
        let left = format!("  {} x {}", item.qty, money(item.price));
        push_line(&mut out, &two_cols(&left, &money(item.total), w));
    }

    push_line(&mut out, &"-".repeat(w));
    if receipt.debt.is_none() {
        push_line(&mut out, &two_cols("Subtotal", &money(receipt.subtotal), w));
        if receipt.discount > 0 {
            push_line(
                &mut out,
                &two_cols("Diskon", &format!("-{}", money(receipt.discount)), w),
            );
        }
    }
    out.extend_from_slice(&[ESC, b'E', 1]);
    push_line(&mut out, &two_cols("TOTAL", &money(receipt.total), w));
    out.extend_from_slice(&[ESC, b'E', 0]);
    push_line(
        &mut out,
        &two_cols(
            &format!("Bayar ({})", receipt.method),
            &money(receipt.paid),
            w,
        ),
    );
    if let Some(debt) = &receipt.debt {
        push_line(&mut out, &two_cols("Total utang", &money(debt.amount), w));
        push_line(&mut out, &two_cols("Sudah dibayar", &money(debt.paid), w));
        out.extend_from_slice(&[ESC, b'E', 1]);
        push_line(&mut out, &two_cols("Sisa utang", &money(debt.remaining), w));
        out.extend_from_slice(&[ESC, b'E', 0]);
    } else {
        push_line(&mut out, &two_cols("Kembali", &money(receipt.change), w));
    }
    push_line(&mut out, &"-".repeat(w));

    out.extend_from_slice(&[ESC, b'a', 1]);
    for line in receipt.footer.lines() {
        if !line.trim().is_empty() {
            push_line(&mut out, &clip(line.trim(), w));
        }
    }
    push_line(&mut out, "");
    push_line(&mut out, "");

    // Potong kertas (GS V 66 0) setelah memberi jarak.
    out.extend_from_slice(&[GS, b'V', 66, 0]);
    out
}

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
/// diperbesar lebar & tinggi sesuai `size` (2–4 kali). Teks diberi jarak
/// kosong yang sama di atas dan di bawahnya agar berada di tengah label
/// saat kertas dipotong. Setiap salinan diakhiri perintah potong kertas.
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
        // Jarak kosong di atas teks sama dengan jarak di bawahnya supaya
        // tulisan berada di tengah label saat kertas dipotong.
        push_line(&mut out, "");
        push_line(&mut out, "");
        out.extend_from_slice(&[ESC, b'a', 1]);
        out.extend_from_slice(&[ESC, b'E', 1]);
        out.extend_from_slice(&[GS, b'!', scale]);
        // Kirim ulang perintah rata tengah setelah memperbesar huruf, agar
        // printer yang mereset perataan saat ukuran berubah tetap menengahkan.
        out.extend_from_slice(&[ESC, b'a', 1]);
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

pub fn sample_receipt(settings: &Settings) -> Receipt {
    Receipt {
        logo: settings.receipt_logo,
        store_name: settings.store_name.clone(),
        store_address: settings.store_address.clone(),
        store_phone: settings.store_phone.clone(),
        footer: settings.receipt_footer.clone(),
        invoice: "INV-TEST-0001".into(),
        date: "01/01/2026 10:00".into(),
        cashier: "Tes Printer".into(),
        customer: String::new(),
        method: "Tunai".into(),
        price_type: String::new(),
        items: vec![
            ReceiptItem {
                name: "Kampas Rem Depan".into(),
                qty: 2,
                price: 35_000,
                total: 70_000,
            },
            ReceiptItem {
                name: "Oli Mesin 1L".into(),
                qty: 1,
                price: 55_000,
                total: 55_000,
            },
        ],
        subtotal: 125_000,
        discount: 5_000,
        total: 120_000,
        paid: 150_000,
        change: 30_000,
        debt: None,
        width: char_width(settings.paper_width),
    }
}

pub fn list_printers() -> Result<Vec<PrinterInfo>, String> {
    #[cfg(windows)]
    {
        windows_printers()
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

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

/// Mencetak label teks bebas ke printer thermal sesuai pengaturan.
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

/// Menjalankan I/O printer (jaringan atau spooler) di thread khusus agar tidak menahan runtime async.
async fn blocking<T, F>(job: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
}

fn print_network(ip: &str, port: u16, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;

    if ip.trim().is_empty() {
        return Err("Alamat IP printer belum diatur.".into());
    }
    let addr = format!("{}:{}", ip.trim(), port);
    let target = addr
        .to_socket_addrs()
        .map_err(|e| format!("Alamat printer tidak valid: {e}"))?
        .next()
        .ok_or_else(|| "Alamat printer tidak ditemukan.".to_string())?;
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(5))
        .map_err(|e| format!("Gagal terhubung ke printer {addr}: {e}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    stream
        .write_all(bytes)
        .and_then(|_| stream.flush())
        .map_err(|e| format!("Gagal mengirim data ke printer: {e}"))
}

#[cfg(windows)]
fn windows_printers() -> Result<Vec<PrinterInfo>, String> {
    use windows::Win32::Graphics::Printing::{
        EnumPrintersW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W,
    };
    use windows::core::PCWSTR;

    // Panggilan pertama hanya untuk mengetahui ukuran buffer yang dibutuhkan.
    // PRINTER_ENUM_LOCAL juga mencakup printer yang ditambahkan lewat "Add Printer".
    let mut needed = 0u32;
    let mut returned = 0u32;
    let first = unsafe {
        EnumPrintersW(
            PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS,
            PCWSTR::null(),
            4,
            None,
            &mut needed,
            &mut returned,
        )
    };
    if needed == 0 {
        if let Err(error) = first {
            return Err(printer_detection_error(&error));
        }
        return Ok(Vec::new());
    }

    // Gunakan Vec<usize> agar buffer selaras untuk struct PRINTER_INFO_4W.
    let mut buffer = vec![0usize; (needed as usize).div_ceil(std::mem::size_of::<usize>())];
    {
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(buffer.as_mut_ptr() as *mut u8, needed as usize)
        };
        unsafe {
            EnumPrintersW(
                PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS,
                PCWSTR::null(),
                4,
                Some(bytes),
                &mut needed,
                &mut returned,
            )
            .map_err(|e| printer_detection_error(&e))?;
        }
    }

    let mut names: Vec<String> = Vec::new();
    let ptr = buffer.as_ptr() as *const PRINTER_INFO_4W;
    let capacity = (needed as usize) / std::mem::size_of::<PRINTER_INFO_4W>();
    for i in 0..(returned as usize).min(capacity) {
        let info = unsafe { &*ptr.add(i) };
        if let Ok(name) = unsafe { info.pPrinterName.to_string() } {
            let name = name.trim().to_string();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();

    let default = windows_default_printer();
    Ok(names
        .into_iter()
        .map(|name| PrinterInfo {
            is_default: default.as_deref() == Some(name.as_str()),
            name,
        })
        .collect())
}

#[cfg(windows)]
fn printer_detection_error(error: &windows::core::Error) -> String {
    let message = error.message();
    if message.to_lowercase().contains("rpc") {
        return "Layanan Print Spooler Windows tidak berjalan. Nyalakan layanan Print Spooler, lalu coba lagi.".into();
    }
    format!(
        "Gagal mendeteksi printer: {message}. Pastikan layanan Print Spooler Windows berjalan dan printer sudah terpasang."
    )
}

/// Nama printer default Windows, dipakai untuk menandai pilihan di Pengaturan.
#[cfg(windows)]
fn windows_default_printer() -> Option<String> {
    use windows::Win32::Graphics::Printing::GetDefaultPrinterW;
    use windows::core::PWSTR;

    let mut size = 0u32;
    // Panggilan pertama untuk mendapatkan panjang nama (ERROR_INSUFFICIENT_BUFFER).
    let _ = unsafe { GetDefaultPrinterW(None, &mut size) };
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0u16; size as usize];
    let ok = unsafe { GetDefaultPrinterW(Some(PWSTR::from_raw(buffer.as_mut_ptr())), &mut size) };
    if !ok.as_bool() {
        return None;
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let name = String::from_utf16_lossy(&buffer[..end]).trim().to_string();
    if name.is_empty() { None } else { Some(name) }
}

#[cfg(windows)]
fn windows_print_raw(printer_name: &str, bytes: &[u8], doc_title: &str) -> Result<(), String> {
    use windows::Win32::Graphics::Printing::{
        ClosePrinter, DOC_INFO_1W, EndDocPrinter, EndPagePrinter, OpenPrinterW, PRINTER_HANDLE,
        StartDocPrinterW, StartPagePrinter, WritePrinter,
    };
    use windows::core::{PCWSTR, PWSTR};

    if printer_name.trim().is_empty() {
        return Err("Pilih printer Windows terlebih dahulu di Pengaturan.".into());
    }

    let name: Vec<u16> = printer_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut handle = PRINTER_HANDLE::default();
    unsafe { OpenPrinterW(PCWSTR::from_raw(name.as_ptr()), &mut handle, None) }.map_err(|e| {
        format!(
            "Printer \"{printer_name}\" tidak bisa dibuka: {}",
            e.message()
        )
    })?;

    let result = (|| -> Result<(), String> {
        let mut doc_name: Vec<u16> = doc_title.encode_utf16().chain(std::iter::once(0)).collect();
        let mut datatype: Vec<u16> = "RAW".encode_utf16().chain(std::iter::once(0)).collect();
        let doc = DOC_INFO_1W {
            pDocName: PWSTR::from_raw(doc_name.as_mut_ptr()),
            pOutputFile: PWSTR::null(),
            pDatatype: PWSTR::from_raw(datatype.as_mut_ptr()),
        };

        let job = unsafe { StartDocPrinterW(handle, 1, &doc) };
        if job == 0 {
            return Err(format!(
                "Gagal memulai pekerjaan cetak: {}",
                std::io::Error::last_os_error()
            ));
        }
        let mut page_started = false;
        let outcome = (|| -> Result<(), String> {
            if unsafe { StartPagePrinter(handle) }.as_bool() {
                page_started = true;
            } else {
                return Err(format!(
                    "Gagal memulai halaman: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let mut written = 0u32;
            let ok = unsafe {
                WritePrinter(
                    handle,
                    bytes.as_ptr() as *const core::ffi::c_void,
                    bytes.len() as u32,
                    &mut written,
                )
            };
            if !ok.as_bool() || written as usize != bytes.len() {
                return Err(format!(
                    "Gagal mengirim data ke printer: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(())
        })();
        if page_started {
            unsafe {
                let _ = EndPagePrinter(handle);
            }
        }
        unsafe {
            let _ = EndDocPrinter(handle);
        }
        outcome
    })();

    unsafe {
        let _ = ClosePrinter(handle);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receipt(width: u16) -> Receipt {
        Receipt {
            logo: false,
            store_name: "RIZKI MOTOR".into(),
            store_address: "Kp. Rancapasung - RT01/RW07".into(),
            store_phone: "085697734978".into(),
            footer: "Terima kasih".into(),
            invoice: "INV-20260101-0001".into(),
            date: "01/01/2026 10:00".into(),
            cashier: "Budi".into(),
            customer: String::new(),
            method: "Tunai".into(),
            price_type: String::new(),
            items: vec![ReceiptItem {
                name: "Kampas Rem Depan Original Yamaha".into(),
                qty: 2,
                price: 35_000,
                total: 70_000,
            }],
            subtotal: 70_000,
            discount: 5_000,
            total: 65_000,
            paid: 100_000,
            change: 35_000,
            debt: None,
            width: char_width(width),
        }
    }

    fn has_logo(bytes: &[u8]) -> bool {
        bytes.windows(4).any(|w| w == [GS, b'v', b'0', 0])
    }

    #[test]
    fn logo_follows_the_setting() {
        let mut r = receipt(58);
        let plain = render(&r);
        assert!(!has_logo(&plain));
        r.logo = true;
        let with_logo = render(&r);
        assert!(has_logo(&with_logo));
        assert!(with_logo.len() > plain.len());
    }

    #[test]
    fn logo_is_centered_on_wide_paper() {
        let mut r = receipt(80);
        r.logo = true;
        let bytes = render(&r);
        let start = bytes
            .windows(4)
            .position(|w| w == [GS, b'v', b'0', 0])
            .unwrap();
        // Header raster: 72 byte per baris (576 titik) agar tetap di tengah.
        assert_eq!(&bytes[start + 4..start + 6], &[72, 0]);
        let data = &bytes[start + 8..start + 8 + 72 * 216];
        assert!(data.chunks(72).all(|row| row[..12].iter().all(|b| *b == 0)));
        assert!(
            data.chunks(72)
                .any(|row| row[12..60].iter().any(|b| *b != 0))
        );
    }

    /// Mengurai struk menjadi baris teks, dengan melewati perintah ESC/POS.
    fn printable_lines(bytes: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        let mut current = String::new();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == 0x1b || b == 0x1d {
                let cmd = bytes.get(i + 1).copied().unwrap_or(0);
                i += match (b, cmd) {
                    (0x1b, b'@') => 2,
                    (0x1d, b'V') => 4,
                    _ => 3,
                };
                continue;
            }
            if b == b'\n' {
                if !current.trim().is_empty() {
                    lines.push(current.clone());
                }
                current.clear();
            } else if (0x20u8..0x7f).contains(&b) {
                current.push(b as char);
            }
            i += 1;
        }
        if !current.trim().is_empty() {
            lines.push(current);
        }
        lines
    }

    #[test]
    fn money_uses_indonesian_separator() {
        assert_eq!(money(0), "0");
        assert_eq!(money(950), "950");
        assert_eq!(money(35_000), "35.000");
        assert_eq!(money(1_250_000), "1.250.000");
        assert_eq!(money(-5_000), "-5.000");
    }

    #[test]
    fn lines_fit_58_and_80_mm_paper() {
        for paper in [58u16, 80] {
            let bytes = render(&receipt(paper));
            for line in printable_lines(&bytes) {
                let len = line.chars().count();
                assert!(
                    len <= char_width(paper),
                    "baris terlalu panjang ({len}): {line}"
                );
            }
        }
    }

    #[test]
    fn receipt_contains_key_fields() {
        let bytes = render(&receipt(58));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("RIZKI MOTOR") || text.contains("Rizki Motor"));
        assert!(text.contains("INV-20260101-0001"));
        assert!(text.contains("TOTAL"));
        assert!(text.contains("65.000"));
        assert!(text.contains("35.000"));
    }

    #[test]
    fn item_names_are_uppercase() {
        let bytes = render(&receipt(58));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("KAMPAS REM DEPAN ORIGINAL YAMAHA"));
        assert!(!text.contains("Kampas Rem Depan Original Yamaha"));
    }

    #[test]
    fn debt_receipt_shows_current_outstanding() {
        let mut r = receipt(58);
        r.debt = Some(ReceiptDebt {
            amount: 80_000,
            paid: 30_000,
            remaining: 50_000,
        });
        let text = String::from_utf8_lossy(&render(&r)).to_string();
        assert!(text.contains("STRUK UTANG"));
        assert!(text.contains("TOTAL UTANG") || text.contains("Total utang"));
        assert!(text.contains("SUDAH DIBAYAR") || text.contains("Sudah dibayar"));
        assert!(text.contains("SISA UTANG") || text.contains("Sisa utang"));
        assert!(text.contains("50.000"));
        assert!(!text.contains("Kembali"));
    }

    #[test]
    fn non_ascii_is_replaced_not_dropped() {
        assert_eq!(ascii("Oli 5W-30 ✓"), "Oli 5W-30 ?");
    }

    fn count_cuts(bytes: &[u8]) -> usize {
        bytes.windows(4).filter(|w| *w == [GS, b'V', 66, 0]).count()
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
    fn label_centers_text_with_equal_blank_space() {
        let bytes = render_label("Supra X", 1, 4, 58).unwrap();
        let text_start = bytes
            .windows(7)
            .position(|w| w == b"Supra X")
            .expect("teks label tidak ditemukan");
        let cut = bytes
            .windows(4)
            .position(|w| w == [GS, b'V', 66, 0])
            .expect("perintah potong tidak ditemukan");
        let blank_before = bytes[..text_start].iter().filter(|b| **b == b'\n').count();
        // Satu baris baru milik baris teks itu sendiri, sisanya baris kosong.
        let blank_after = bytes[text_start..cut]
            .iter()
            .filter(|b| **b == b'\n')
            .count()
            - 1;
        assert_eq!(blank_before, 2);
        assert_eq!(blank_after, blank_before);
    }

    #[test]
    fn label_reasserts_center_after_size_change() {
        let bytes = render_label("Supra X", 1, 4, 58).unwrap();
        let size_pos = bytes
            .windows(3)
            .position(|w| w == [GS, b'!', 0x33])
            .expect("perintah ukuran tidak ditemukan");
        assert!(
            bytes[size_pos..].windows(3).any(|w| w == [ESC, b'a', 1]),
            "rata tengah harus dikirim setelah ukuran huruf diatur"
        );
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
        assert_eq!(label_lines("SUPRAX123456", 4), vec!["SUPR", "AX12", "3456"]);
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
}
