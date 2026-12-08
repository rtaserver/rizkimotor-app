# Quick start: Android

Tujuan: APK terpasang di perangkat Android dan bisa mencetak ke printer Bluetooth.

Bangun APK dari mesin yang sudah bisa menjalankan aplikasi secara lokal ([Quick start: lokal](lokal.md)).

Prasyarat tambahan:

- Android SDK dengan platform `android-37.0`, build-tools `36.0.0`, dan NDK `28.2.13676358` (dapat dipasang lewat SDK Manager Android Studio).
- JDK 17, dengan `ANDROID_HOME`, `NDK_HOME`, dan `JAVA_HOME` sudah diatur.
- Target Rust Android untuk build debug lokal arm64: `rustup target add aarch64-linux-android`.

Folder `src-tauri/gen/android` sudah ada di repositori.

```bash
npm run tauri -- android dev                         # jalankan di emulator atau perangkat yang terhubung
npm run tauri -- android build --debug --apk --target aarch64
```

Build debug di atas hanya menyertakan ABI arm64. APK debug berada di `src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`; APK ini memakai kunci debug dan tidak dapat dipasang sebagai pembaruan di atas APK rilis. Build rilis universal tersedia di [panduan rilis](../guides/rilis.md#apk-android).

Di Windows, jika kompilasi kode C pada dependensi native gagal untuk target Android, set variabel berikut ke toolchain di `toolchains/llvm/prebuilt/windows-x86_64/bin` pada folder NDK: `CC_aarch64_linux_android` ke `clang.exe`, `AR_aarch64_linux_android` ke `llvm-ar.exe`, dan `CFLAGS_aarch64_linux_android` ke `--target=aarch64-linux-android24`. Lihat [variabel toolchain Windows](../reference/configuration.md#variabel-toolchain-windows).

## Hasil

Pasang APK debug arm64 yang dihasilkan di perangkat:

```bash
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
```

Setelah aplikasi terbuka, buka **Pengaturan**, pilih mode printer `bluetooth`, lalu pasangkan printer thermal-nya. APK rilis yang ditandatangani dibuat oleh CI; lihat [Rilis](../guides/rilis.md#memasang-apk-android).
