//! Unduhan dan pemasangan pembaruan APK di Android.
//!
//! Berkas APK diunduh oleh Rust ke folder cache aplikasi, lalu pemasang sistem
//! dibuka lewat plugin native `ApkInstallerPlugin.kt`. Desktop tidak memakai
//! jalur ini; desktop memasang pembaruan dengan `tauri-plugin-updater`.

#[cfg(target_os = "android")]
use serde::Serialize;

/// Aset APK hanya dilayani dari rilis GitHub milik proyek ini.
const APK_URL_PREFIX: &str = "https://github.com/rtaserver/rizkimotor-app/releases/download/";
/// Batas ukuran agar unduhan yang salah tidak memenuhi penyimpanan perangkat.
#[cfg(target_os = "android")]
const MAX_APK_BYTES: u64 = 200 * 1024 * 1024;

#[cfg(target_os = "android")]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgress {
    downloaded: u64,
    total: Option<u64>,
    percent: Option<u32>,
}

/// Hanya tautan aset rilis berakhiran `.apk` yang boleh diunduh.
fn allowed_apk_url(url: &str) -> bool {
    url.starts_with(APK_URL_PREFIX) && url.to_ascii_lowercase().ends_with(".apk")
}

/// Unduh APK ke `destination` sambil mengirim kemajuan ke frontend. Android
/// memanggil ini di thread terpisah karena `reqwest::blocking`.
#[cfg(target_os = "android")]
fn download_apk(
    app: &tauri::AppHandle,
    url: &str,
    destination: &std::path::Path,
) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::time::Duration;
    use tauri::Emitter;

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("Gagal menyiapkan unduhan APK: {e}"))?;
    let mut response = client
        .get(url)
        .send()
        .map_err(|e| format!("Unduhan APK gagal dimulai: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "GitHub membalas {} saat mengunduh APK.",
            response.status().as_u16()
        ));
    }

    let total = response.content_length();
    if total.is_some_and(|size| size > MAX_APK_BYTES) {
        return Err("Berkas APK lebih besar dari batas unduhan.".into());
    }

    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Folder unduhan APK tidak bisa dibuat: {e}"))?;
    }
    let mut file = std::fs::File::create(destination)
        .map_err(|e| format!("Berkas APK tidak bisa dibuat: {e}"))?;

    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_percent: Option<u32> = None;
    let mut last_reported = 0u64;
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|e| format!("Unduhan APK terputus: {e}"))?;
        if read == 0 {
            break;
        }
        downloaded += read as u64;
        if downloaded > MAX_APK_BYTES {
            drop(file);
            let _ = std::fs::remove_file(destination);
            return Err("Berkas APK lebih besar dari batas unduhan.".into());
        }
        file.write_all(&buffer[..read])
            .map_err(|e| format!("Berkas APK tidak bisa ditulis: {e}"))?;

        let percent = total
            .filter(|size| *size > 0)
            .map(|size| ((downloaded.saturating_mul(100)) / size).min(100) as u32);
        // Kirim perubahan persen, atau tiap 1 MB bila server tanpa content-length.
        if percent != last_percent || downloaded - last_reported >= 1024 * 1024 {
            last_percent = percent;
            last_reported = downloaded;
            let _ = app.emit(
                "apk-download-progress",
                DownloadProgress {
                    downloaded,
                    total,
                    percent,
                },
            );
        }
    }
    file.flush()
        .map_err(|e| format!("Berkas APK tidak bisa disimpan: {e}"))?;
    drop(file);

    if downloaded == 0 {
        let _ = std::fs::remove_file(destination);
        return Err("Berkas APK kosong. Coba lagi.".into());
    }
    Ok(())
}

/// Unduh pembaruan APK lalu buka pemasang Android. Hanya tersedia di Android.
#[tauri::command]
pub async fn apk_update_install(app: tauri::AppHandle, url: String) -> Result<(), String> {
    let url = url.trim().to_string();
    if !allowed_apk_url(&url) {
        return Err("Tautan pembaruan bukan berkas APK dari rilis RIZKI MOTOR.".into());
    }

    #[cfg(target_os = "android")]
    {
        let destination = android::apk_destination(&app).await?;
        let handle = app.clone();
        let target = destination.clone();
        let link = url.clone();
        tauri::async_runtime::spawn_blocking(move || download_apk(&handle, &link, &target))
            .await
            .map_err(|e| format!("Unduhan APK berhenti: {e}"))??;
        android::open_installer(&app, &destination).await
    }

    #[cfg(not(target_os = "android"))]
    {
        let _ = (&app, &url);
        Err("Pemasangan APK hanya tersedia di aplikasi Android.".into())
    }
}

#[cfg(target_os = "android")]
mod android {
    use serde::Deserialize;
    use std::path::{Path, PathBuf};
    use tauri::plugin::mobile::PluginInvokeError;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    const PLUGIN_IDENTIFIER: &str = "com.rizkimotor.app";
    const PLUGIN_CLASS: &str = "ApkInstallerPlugin";

    pub struct ApkInstaller(PluginHandle<Wry>);

    #[derive(Deserialize)]
    struct DestinationResponse {
        path: String,
    }

    #[derive(serde::Serialize)]
    struct InstallRequest<'a> {
        path: &'a str,
    }

    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("apk-installer")
            .setup(|app, api| {
                let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, PLUGIN_CLASS)?;
                app.manage(ApkInstaller(handle));
                Ok(())
            })
            .build()
    }

    fn describe(error: PluginInvokeError) -> String {
        match error {
            PluginInvokeError::InvokeRejected(response) => response
                .message
                .unwrap_or_else(|| "Pemasang APK tidak bisa dibuka.".into()),
            other => format!("Pemasang APK tidak bisa dibuka: {other}"),
        }
    }

    /// Minta lokasi berkas APK di cache aplikasi. Plugin juga membuka pengaturan
    /// izin sumber tidak dikenal bila pemasangan belum diizinkan.
    pub async fn apk_destination(app: &AppHandle) -> Result<PathBuf, String> {
        let plugin = app.state::<ApkInstaller>();
        let response: DestinationResponse = plugin
            .0
            .run_mobile_plugin_async("prepare", ())
            .await
            .map_err(describe)?;
        Ok(PathBuf::from(response.path))
    }

    /// Buka pemasang paket Android untuk berkas APK yang sudah diunduh.
    pub async fn open_installer(app: &AppHandle, path: &Path) -> Result<(), String> {
        let path = path.to_string_lossy().into_owned();
        let plugin = app.state::<ApkInstaller>();
        plugin
            .0
            .run_mobile_plugin_async::<serde_json::Value>(
                "installApk",
                InstallRequest { path: &path },
            )
            .await
            .map(|_| ())
            .map_err(describe)
    }
}

#[cfg(target_os = "android")]
pub use android::init;

#[cfg(test)]
mod tests {
    use super::allowed_apk_url;

    const VALID: &str = "https://github.com/rtaserver/rizkimotor-app/releases/download/v0.9.7/RizkiMotor_0.9.7_android-universal.apk";

    #[test]
    fn accepts_release_asset() {
        assert!(allowed_apk_url(VALID));
    }

    #[test]
    fn rejects_other_hosts_and_protocols() {
        assert!(!allowed_apk_url("https://example.com/pembaruan.apk"));
        assert!(!allowed_apk_url(
            "https://github.com/lain/repo/releases/download/v0.9.7/RizkiMotor.apk"
        ));
        assert!(!allowed_apk_url(
            "http://github.com/rtaserver/rizkimotor-app/releases/download/v0.9.7/RizkiMotor.apk"
        ));
    }

    #[test]
    fn rejects_files_that_are_not_apk() {
        assert!(!allowed_apk_url(
            "https://github.com/rtaserver/rizkimotor-app/releases/download/v0.9.7/latest.json"
        ));
        assert!(!allowed_apk_url(
            "https://github.com/rtaserver/rizkimotor-app/releases/download/v0.9.7/RizkiMotor.apk.txt"
        ));
    }
}
