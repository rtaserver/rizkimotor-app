/** Perangkat mobile (Android/iOS) yang menjalankan aplikasi Tauri. */
export function isMobilePlatform() {
  return typeof navigator !== "undefined" && /android|iphone|ipad|ipod/i.test(navigator.userAgent);
}

/** Desktop Windows, satu-satunya platform dengan cetak langsung via spooler. */
export function isWindowsPlatform() {
  return typeof navigator !== "undefined" && /windows/i.test(navigator.userAgent);
}
