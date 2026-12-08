//! Penjagaan satu instance per folder data.
//!
//! Dua proses yang membuka `rizkimotor.db` yang sama akan menulis bersamaan dan
//! bisa bentrok nomor dokumen. Kunci berkas di folder data mencegahnya, sehingga
//! retry UNIQUE di aplikasi hanya tersisa sebagai jaring pengaman untuk
//! penulisan dari mesin lain.
//!
//! Setiap platform mengunci tepat satu kali: desktop sebelum jendela dibuat
//! ([`acquire_before_build`]), Android/iOS dari app handle setelah build
//! ([`acquire_from_app`]) karena `dirs::data_dir()` bisa kosong di sana.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::Path;
// `PathBuf` hanya dipakai saat folder dihitung dari `dirs`, yaitu di desktop.
#[cfg(any(desktop, test))]
use std::path::PathBuf;
use std::sync::Mutex;
// `app.path()` hanya dipakai cabang mobile; di desktop impor ini tidak terpakai.
#[cfg(any(target_os = "android", target_os = "ios"))]
use tauri::Manager;

/// Kunci ditahan oleh handle di sini selama proses hidup. Disimpan di static
/// agar berkas tidak ditutup (dan kuncinya tidak dilepas) sebelum aplikasi
/// berhenti.
static INSTANCE_LOCKS: Mutex<Vec<File>> = Mutex::new(Vec::new());

const LOCK_FILE: &str = "rizkimotor.lock";

#[derive(Debug)]
pub enum LockError {
    /// Proses lain sudah memegang kunci untuk folder data yang sama.
    Running,
    Io(String),
}

#[cfg(any(desktop, test))]
fn data_dir_from(base: Option<PathBuf>, identifier: &str) -> Result<PathBuf, LockError> {
    let base = base.ok_or_else(|| LockError::Io("Folder data pengguna tidak ditemukan.".into()))?;
    Ok(base.join(identifier))
}

/// Mengunci folder data sebelum jendela dibuat.
///
/// Hanya desktop: di Android `dirs::data_dir()` bisa kosong (folder data baru
/// diketahui lewat app handle), sehingga pemanggil mobile memakai
/// [`acquire_from_app`] setelah aplikasi dibangun. Kunci hanya diambil sekali
/// per platform, tepat di folder yang memang dipakai aplikasi.
#[cfg(desktop)]
pub fn acquire_before_build(config: &tauri::Config) -> Result<(), LockError> {
    let dir = data_dir_from(dirs::data_dir(), &config.identifier)?;
    acquire(&dir)
}

/// Mengunci folder data yang dilaporkan app handle. Dipakai mobile, tempat
/// folder data hanya bisa dihitung setelah aplikasi dibangun.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn acquire_from_app(app: &tauri::AppHandle) -> Result<(), LockError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| LockError::Io(e.to_string()))?;
    acquire(&dir)
}

/// Mengambil kunci eksklusif di folder data dan menahannya sampai proses
/// berakhir.
pub fn acquire(dir: &Path) -> Result<(), LockError> {
    std::fs::create_dir_all(dir).map_err(|e| LockError::Io(format!("{}: {e}", dir.display())))?;
    let file = lock_dir(dir)?;
    let mut locks = INSTANCE_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    locks.push(file);
    Ok(())
}

fn lock_dir(dir: &Path) -> Result<File, LockError> {
    let path = dir.join(LOCK_FILE);
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| LockError::Io(format!("{}: {e}", path.display())))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Err(LockError::Running),
        Err(TryLockError::Error(e)) => return Err(LockError::Io(e.to_string())),
    }
    // Isi berkas hanya untuk diagnostik; kunci tetap dipegang oleh handle ini.
    let _ = file.set_len(0);
    let _ = writeln!(file, "{}", std::process::id());
    Ok(file)
}

/// Melaporkan kegagalan kunci lalu menghentikan proses ini.
pub fn report_lock_failure(err: LockError) -> ! {
    match err {
        LockError::Running => report_already_running(),
        LockError::Io(message) => {
            eprintln!("Gagal menyiapkan kunci folder data: {message}");
            std::process::exit(1);
        }
    }
}

fn report_already_running() -> ! {
    #[cfg(windows)]
    bring_running_window_to_front();
    eprintln!("Rizki Motor sudah berjalan. Gunakan jendela yang sudah terbuka.");
    std::process::exit(0);
}

/// Memfokuskan jendela instans yang sudah berjalan, atau menampilkan peringatan
/// bila jendelanya tidak ditemukan.
#[cfg(windows)]
fn bring_running_window_to_front() {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, MB_ICONINFORMATION, MB_OK, MessageBoxW, SW_RESTORE, SetForegroundWindow,
        ShowWindow,
    };
    use windows::core::w;

    // Judul jendela utama ada di tauri.conf.json ("RIZKI MOTOR").
    unsafe {
        if let Ok(hwnd) = FindWindowW(None, w!("RIZKI MOTOR"))
            && !hwnd.is_invalid()
        {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
            return;
        }
        let _ = MessageBoxW(
            None,
            w!("Rizki Motor sedang berjalan. Gunakan jendela yang sudah terbuka."),
            w!("Rizki Motor"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rizkimotor-instance-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn data_dir_reports_missing_user_folder() {
        // Android bisa melaporkan folder data pengguna yang kosong; pemanggil
        // harus menerima galat, bukan memakai folder yang salah.
        let error = data_dir_from(None, "com.rizkimotor.app").unwrap_err();
        match error {
            LockError::Io(message) => assert!(
                message.contains("Folder data pengguna tidak ditemukan"),
                "pesan: {message}"
            ),
            LockError::Running => panic!("jenis galat tidak sesuai"),
        }
    }

    #[test]
    fn data_dir_joins_identifier_under_base() {
        let base = PathBuf::from("base");
        let dir = data_dir_from(Some(base.clone()), "com.rizkimotor.app").unwrap();
        assert_eq!(dir, base.join("com.rizkimotor.app"));
    }

    #[test]
    fn second_instance_for_same_folder_is_rejected() {
        let dir = temp_dir("same");
        let first = lock_dir(&dir).unwrap();

        assert!(matches!(lock_dir(&dir), Err(LockError::Running)));

        // Setelah instance pertama berhenti, kunci boleh diambil lagi.
        drop(first);
        assert!(lock_dir(&dir).is_ok());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn different_folders_get_separate_locks() {
        let first_dir = temp_dir("first");
        let second_dir = temp_dir("second");
        let first = lock_dir(&first_dir).unwrap();

        assert!(lock_dir(&second_dir).is_ok());

        drop(first);
        std::fs::remove_dir_all(&first_dir).ok();
        std::fs::remove_dir_all(&second_dir).ok();
    }

    #[test]
    fn lock_file_records_process_id() {
        use std::io::{Read, Seek, SeekFrom};

        let dir = temp_dir("pid");
        let mut first = lock_dir(&dir).unwrap();

        // Dibaca lewat handle pemegang kunci: di Windows, handle lain tidak
        // boleh membaca berkas yang sedang dikunci.
        first.seek(SeekFrom::Start(0)).unwrap();
        let mut content = String::new();
        first.read_to_string(&mut content).unwrap();
        assert_eq!(content.trim(), std::process::id().to_string());

        drop(first);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn acquire_holds_lock_for_process_lifetime() {
        let dir = temp_dir("acquire");

        // Kunci sengaja ditahan static sampai proses test berakhir, jadi folder
        // sementara ini tidak dibersihkan di sini.
        acquire(&dir).unwrap();
        assert!(matches!(lock_dir(&dir), Err(LockError::Running)));
    }
}
