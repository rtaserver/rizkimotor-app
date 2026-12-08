#!/usr/bin/env node
/**
 * Membuat catatan rilis dari CHANGELOG.md untuk tag tertentu.
 *
 * Pemakaian: node scripts/release-notes.mjs v0.1.0
 * Output  : Markdown catatan rilis ke stdout.
 */
import { readFileSync } from "node:fs";

const rawTag = process.argv[2];
if (!rawTag) {
  console.error("Pemakaian: node scripts/release-notes.mjs <tag>");
  process.exit(1);
}

const version = rawTag.replace(/^v/, "");
if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error('Tag "' + rawTag + '" bukan versi SemVer yang valid (contoh: v0.1.0).');
  process.exit(1);
}

const packageJson = JSON.parse(readFileSync("package.json", "utf8"));
const tauriConfig = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const cargoToml = readFileSync("src-tauri/Cargo.toml", "utf8");
const cargoVersion = cargoToml.match(/^version = "([^"]+)"/m)?.[1];

const versions = {
  "package.json": packageJson.version,
  "src-tauri/tauri.conf.json": tauriConfig.version,
  "src-tauri/Cargo.toml": cargoVersion,
};

const mismatches = Object.entries(versions).filter(([, value]) => value !== version);
if (mismatches.length > 0) {
  console.error("Versi pada tag (" + version + ") tidak sama dengan berkas berikut:");
  for (const [file, value] of mismatches) {
    console.error("  - " + file + ": " + (value ?? "tidak ditemukan"));
  }
  process.exit(1);
}

const changelog = readFileSync("CHANGELOG.md", "utf8");
const lines = changelog.split(/\r?\n/);
const headingPrefix = "## [" + version + "]";
const start = lines.findIndex((line) => line.startsWith(headingPrefix));

if (start === -1) {
  console.error('Bagian "## [' + version + ']" tidak ditemukan di CHANGELOG.md.');
  process.exit(1);
}

const nextHeading = lines.findIndex(
  (line, index) => index > start && /^##\s+/.test(line),
);
const body = lines
  .slice(start + 1, nextHeading === -1 ? lines.length : nextHeading)
  .join("\n")
  .trim();

if (!body) {
  console.error("Bagian changelog untuk versi " + version + " masih kosong.");
  process.exit(1);
}

const tick = String.fromCharCode(96);
const code = (value) => tick + value + tick;
const footer = [
  "",
  "## Unduhan",
  "",
  "| Platform | Berkas |",
  "| --- | --- |",
  "| Windows 10/11 (x64) | " +
    [version + "_x64_setup.exe", version + "_x64.msi", version + "_x64_portable.exe"]
      .map((name) => code("RizkiMotor_" + name))
      .join(", ") +
    " |",
  "| macOS universal (Apple Silicon + Intel) | " +
    code("RizkiMotor_" + version + "_universal.dmg") +
    " |",
  "| Linux (x64) | " +
    [
      "RizkiMotor_" + version + "_amd64.AppImage",
      "RizkiMotor_" + version + "_amd64.deb",
      "RizkiMotor_" + version + "_amd64.rpm",
    ]
      .map(code)
      .join(", ") +
    " |",
  "| Android 7.0+ (universal: arm64-v8a, armeabi-v7a, x86, x86_64) | " +
    code("RizkiMotor_" + version + "_android-universal.apk") +
    " |",
  "",
  "## Catatan pemasangan",
  "",
  "Build desktop **belum ditandatangani** (unsigned) dan tidak melewati notarization. Sistem operasi akan menampilkan peringatan saat pertama kali dijalankan. APK Android ditandatangani dengan kunci rilis proyek.",
  "",
  "### Windows",
  "",
  "1. Unduh dan jalankan installer NSIS (.exe) atau MSI.",
  '2. Bila muncul "Windows protected your PC", pilih **More info** lalu **Run anyway**.',
  "3. Versi portable tidak perlu dipasang: ekstrak lalu jalankan " +
    code("RizkiMotor_" + version + "_x64_portable.exe") +
    ".",
  "",
  "### macOS",
  "",
  "1. Buka DMG lalu seret **Rizki Motor** ke folder **Applications**.",
  "2. Klik kanan aplikasi dan pilih **Open** pada peluncuran pertama.",
  "3. Bila tetap diblokir, jalankan:",
  "",
  "   " + code("xattr -cr " + JSON.stringify("/Applications/Rizki Motor.app")),
  "",
  "### Linux",
  "",
  "AppImage:",
  "",
  code(
    "chmod +x RizkiMotor_" +
      version +
      "_amd64.AppImage && ./RizkiMotor_" +
      version +
      "_amd64.AppImage",
  ),
  "",
  "Debian/Ubuntu (sekalian memasang dependensi WebKitGTK):",
  "",
  code("sudo apt install ./RizkiMotor_" + version + "_amd64.deb"),
  "",
  "Fedora/RHEL:",
  "",
  code("sudo dnf install ./RizkiMotor_" + version + "_amd64.rpm"),
  "",
  "Linux memerlukan WebKitGTK 4.1 (Ubuntu 22.04 atau lebih baru).",
  "",
  "### Android",
  "",
  "1. Unduh " + code("RizkiMotor_" + version + "_android-universal.apk") + " dari halaman rilis ini di perangkat Android.",
  "2. Jika sistem meminta, izinkan pemasangan dari sumber tersebut, lalu lanjutkan pemasangan.",
  "3. Jika Rizki Motor sudah terpasang, APK baru memperbarui instalasi lama dan data tetap tersimpan selama APK ditandatangani dengan kunci yang sama.",
  "4. Printer Bluetooth harus sudah dipasangkan dari pengaturan Bluetooth Android. Izinkan akses Bluetooth saat diminta.",
  "5. ABI arm64-v8a, armeabi-v7a, x86, dan x86_64 didukung pada Android 7.0 atau lebih baru.",
  "6. Laporan CSV disimpan di data aplikasi dan belum bisa dibuka dari file manager. Cetak PDF memakai dialog cetak sistem dan belum diuji di Android.",
  "7. APK ini belum diuji di perangkat Android fisik.",
  "",
  "## Verifikasi unduhan",
  "",
  "Unduh juga " +
    code("SHA256SUMS.txt") +
    ", lalu jalankan dari folder yang sama:",
  "",
  code("sha256sum -c SHA256SUMS.txt") + " (Linux)",
  "",
  code("shasum -a 256 -c SHA256SUMS.txt") + " (macOS)",
  "",
  "Windows (PowerShell), bandingkan hasilnya dengan isi " +
    code("SHA256SUMS.txt") +
    ":",
  "",
  code("Get-FileHash .\\RizkiMotor_*.exe -Algorithm SHA256"),
  "",
];

process.stdout.write("# Rizki Motor " + version + "\n\n" + body + "\n" + footer.join("\n") + "\n");
