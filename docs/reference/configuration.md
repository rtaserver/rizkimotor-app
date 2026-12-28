# Reference

Aplikasi ini tidak mengekspos antarmuka programatik. Reference mencakup **permukaan konfigurasi**: variabel lingkungan, berkas konfigurasi, pengaturan yang disimpan, dan objek database.

Setiap entri menjelaskan apa yang diatur dan nilainya yang sah. Penjelasan mengapa ada di [Learn](../learn/README.md).

## Variabel lingkungan Android

Dibaca oleh `cargo` dan Gradle saat membangun APK, bukan oleh aplikasi yang berjalan.

| Variabel | Isi |
| --- | --- |
| `ANDROID_HOME` | Folder Android SDK. Butuh platform `android-37.0` dan build-tools `36.0.0`. |
| `NDK_HOME` | Folder NDK `28.2.13676358`. |
| `JAVA_HOME` | JDK 17. |

Build debug lokal arm64 memerlukan target Rust `aarch64-linux-android` (`rustup target add aarch64-linux-android`). Workflow rilis memasang target `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, dan `x86_64-linux-android`, lalu membangun tanpa pembatasan target atau pemisahan ABI agar menghasilkan satu APK universal. Perintah build tanpa target memerlukan semua target Rust Android tersebut.

Learn: [membangun APK](../quick-start/android.md).

## Variabel toolchain Windows

Hanya dipakai bila kompilasi kode C pada dependensi native gagal untuk target Android di Windows. Arahkan ke binary di `toolchains/llvm/prebuilt/windows-x86_64/bin` dalam folder NDK.

| Variabel | Nilai |
| --- | --- |
| `CC_aarch64_linux_android` | `clang.exe` |
| `AR_aarch64_linux_android` | `llvm-ar.exe` |
| `CFLAGS_aarch64_linux_android` | `--target=aarch64-linux-android24` |

Ketiganya opsional. Pada mesin yang toolchain-nya sudah ditemukan otomatis, mengisinya tidak mengubah hasil build.

Learn: [membangun APK](../quick-start/android.md).

## database.json

Berkas konfigurasi koneksi, dibuat otomatis di folder data aplikasi pada peluncuran pertama. Aplikasi menulisnya lewat halaman **Pengaturan > Database**; mengubahnya manual hanya aman saat aplikasi tertutup.

| Field | Tipe | Arti |
| --- | --- | --- |
| `mode` | `"local"`, `"supabase"`, `"sheets"`, atau `"firestore"` | Sumber data. `local` berarti SQLite saja. |
| `supabaseUrl` | string | Project URL. Kosong pada mode lokal. |
| `supabaseKey` | string | Publishable/anon key. Kosong pada mode lokal. |
| `sheetsUrl` | string | URL `/exec` Web App Apps Script. Kosong pada mode lain. |
| `sheetsToken` | string | Token rahasia Apps Script, sama dengan Script Property `TOKEN`. |
| `firebaseProject` | string | Project ID Firebase untuk mode `firestore`. |
| `firebaseApiKey` | string | Web API key Firebase, dipakai untuk login email/password. |
| `firebaseEmail` | string | Email akun Firebase toko. |
| `firebasePassword` | string | Password akun Firebase. Tidak pernah ditampilkan di status. |
| `storeId` | string | UUID toko. Kunci akses data antar perangkat. |
| `storeName` | string | Nama toko pada mode online. |
| `deviceId` | string | Identitas perangkat ini. |
| `deviceName` | string | Nama perangkat yang terlihat di perangkat lain. |
| `deviceCode` | string | Kode pendek perangkat untuk nomor otomatis. |
| `configured` | boolean | `true` setelah pemilihan database disimpan. |
| `joined` | boolean | `true` bila perangkat bergabung ke toko yang sudah ada, bukan membuat toko baru. |

`service_role`, `sb_secret_*`, dan JWT secret ditolak. Hanya publishable/anon key yang sah untuk field `supabaseKey`.

Learn: [sinkronisasi](../learn/README.md#sinkronisasi).

## Pengaturan printer

Disimpan di tabel `settings` pada SQLite lokal sebagai satu nilai JSON dengan kunci `app`, dan diubah dari halaman **Pengaturan**. Identitas toko (`storeName`, `storeAddress`, `storePhone`, `receiptFooter`) disimpan di tabel `store_profile` dan ikut tersinkronisasi antar perangkat; pengaturan printer hanya berlaku di perangkat yang menyimpannya.

| Field | Tipe | Arti |
| --- | --- | --- |
| `printerMode` | `"windows"`, `"network"`, atau `"bluetooth"` | Jalur pengiriman struk. Bawaan `windows` di desktop, `network` di Android. |
| `printerName` | string | Nama printer spooler Windows. Dipakai mode `windows`. |
| `printerIp` | string | Alamat printer jaringan. Dipakai mode `network`. |
| `printerPort` | number | Port printer jaringan. Bawaan `9100`. |
| `printerBluetoothAddress` | string | Alamat perangkat Bluetooth. Dipakai mode `bluetooth`. |
| `printerBluetoothName` | string | Nama perangkat Bluetooth, untuk ditampilkan. |
| `paperWidth` | `58` atau `80` | Lebar kertas dalam milimeter. |
| `autoPrint` | boolean | Cetak otomatis setelah transaksi disimpan. |
| `receiptLogo` | boolean | Cetak logo toko di atas struk. |
| `storeName`, `storeAddress`, `storePhone` | string | Identitas toko pada struk dan surat pesanan. |
| `receiptFooter` | string | Kalimat penutup struk. |

Learn: [struk dan printer](../learn/README.md#struk-dan-printer).

## Skema Supabase

Dibuat dengan menjalankan [`supabase/schema.sql`](../../supabase/schema.sql) sekali di SQL Editor. Aman dijalankan ulang.

- Tabel `rizkimotor_events`: `id` (primary key), `store_id`, `device_id`, `entity`, `row_id`, `op` (`upsert` atau `delete`), `payload` (jsonb), `created_at`, `server_at` (bawaan `now()`).
- Batasan `store_id` harus UUID kanonik huruf kecil. Baris dengan bentuk lain ditolak.
- Indeks `idx_rizkimotor_events_store_time` pada `(store_id, server_at, id)`.
- RLS dipaksa aktif dengan policy `rizkimotor store access` untuk `anon` dan `authenticated`, memakai header `x-store-id` sebagai kapabilitas toko.
- Trigger menulis notifikasi Broadcast ke channel `store:<id-toko>` setelah insert. Tabel sengaja tidak masuk publication `supabase_realtime`.
- Grant hanya `select` dan `insert`. Tidak ada update atau delete event.

Event yang lebih tua dari 90 hari boleh dipindahkan ke `rizkimotor_events_archive` dan dihapus dari tabel utama. Lakukan hanya saat semua perangkat sudah membacanya; lihat [membersihkan event lama](../../supabase/README.md#6-membersihkan-event-lama).

Learn: [sinkronisasi](../learn/README.md#sinkronisasi).

## Backend Google Sheets

Mode `sheets` memakai Google Spreadsheet sebagai backend sinkronisasi. SQLite tetap database lokal; Spreadsheet menerima event yang sama seperti mode Supabase.

- Skrip ada di [`google-sheets/Code.gs`](../../google-sheets/Code.gs). Panduan pasang ada di [`google-sheets/README.md`](../../google-sheets/README.md).
- Skrip memakai aksi `ping`, `push`, dan `pull`. Setiap permintaan harus membawa token yang sama dengan Script Property `TOKEN`.
- Sheet `events` menyimpan seluruh event. Sheet per entitas (`sales`, `products`, dan seterusnya) adalah salinan yang mudah dibaca, bukan sumber kebenaran.
- Tidak ada websocket. Perangkat mengambil event baru lewat polling, dan status **Realtime** selalu `off`.
- Karena satu sel dibatasi 50.000 karakter, `image` dan `avatar` tidak ikut dikirim. Gambar tetap ada di perangkat yang membuatnya.
- `sheetsToken` disimpan sebagai teks biasa di `database.json`, sama seperti key Supabase. Jaga berkas itu tetap pribadi.

## Backend Firebase Firestore

Mode `firestore` memakai Firestore REST v1 sebagai backend sinkronisasi. SQLite tetap database lokal; Firestore menerima event yang sama seperti mode Supabase.

- Aturan keamanan ada di [`firebase/firestore.rules`](../../firebase/firestore.rules). Panduan pasang ada di [`firebase/README.md`](../../firebase/README.md).
- Login memakai Firebase Authentication email/password. Satu akun dipakai semua perangkat toko.
- Event disimpan di `stores/{storeId}/events/{eventId}`. Field `serverAt` diisi server lewat `REQUEST_TIME`.
- Kiriman memakai satu permintaan `commit` per batch, maksimal 100 event. Pengambilan memakai `runQuery` dengan `serverAt >= cursor` dan maksimal 200 dokumen, lalu disaring lewat tabel `sync_seen`.
- Tidak ada websocket. Status **Realtime** selalu `off` dan UI menampilkan **Polling Firestore**.
- `firebasePassword` disimpan sebagai teks biasa di `database.json`, sama seperti key Supabase. Jaga berkas itu tetap pribadi.

## rizkimotor.db

Database SQLite berisi seluruh data toko. Tidak terhapus saat aplikasi diperbarui, tetapi terhapus saat aplikasi di-uninstall atau data aplikasinya dibersihkan.

| Platform | Lokasi |
| --- | --- |
| Windows | `%APPDATA%\com.rizkimotor.app\rizkimotor.db` |
| macOS | `~/Library/Application Support/com.rizkimotor.app/rizkimotor.db` |
| Linux | `~/.local/share/com.rizkimotor.app/rizkimotor.db` |
| Android | folder data privat aplikasi, tidak terlihat dari file manager |

`database.json` berada di folder yang sama. Cadangan database dibuat otomatis, jadi kedua berkas tidak perlu disalin manual; lihat [Cadangan database](#cadangan-database).

## Cadangan database

Folder `Cadangan` di dalam folder data aplikasi menyimpan salinan database. Aplikasi membuat satu salinan setiap 24 jam selama aplikasi terbuka, dan setiap kali tombol **Cadangkan sekarang** ditekan di **Pengaturan > Database**. Hanya lima salinan terakhir yang disimpan; salinan paling lama dihapus otomatis.

| Hal | Nilai |
| --- | --- |
| Lokasi | `Cadangan` di dalam folder data aplikasi, samping `rizkimotor.db` |
| Nama berkas | `rizkimotor-YYYYMMDD-HHMMSS.db` |
| Isi | Salinan penuh database dari `VACUUM INTO`, satu berkas tanpa berkas WAL |
| Jumlah simpan | 5 berkas terbaru |
| Pemulihan | Tombol **Pulihkan** pada kartu **Cadangan database**, hanya untuk Owner |
| Sebelum memulihkan | Aplikasi membuat berkas `rizkimotor-<waktu>-sebelum-pulih.db` |
| Sesudah memulihkan | Sesi berakhir dan pengguna harus login lagi |

Salinan hanya berguna bila berkasnya utuh. Pemulihan memeriksa `PRAGMA integrity_check` dan tabel `users` sebelum menyalin, dan menolak berkas lain. Pada mode Supabase, data dari cadangan ikut dikirim ulang oleh sinkronisasi setelah pemulihan, jadi pastikan cadangan memang data yang diinginkan.

Laporan CSV disimpan di `Documents/Rizki Motor/Laporan` pada folder pengguna, dengan cadangan di `Laporan` dalam folder data aplikasi bila folder Dokumen tidak dapat ditulis.

Learn: [laporan](../learn/README.md#laporan).

## Skrip npm

| Skrip | Menjalankan |
| --- | --- |
| `npm run dev` | Vite saja, tanpa shell Tauri. |
| `npm run tauri:dev` | Aplikasi lengkap dengan hot reload. |
| `npm run build` | Pemeriksaan tipe dan build frontend. |
| `npm run test` | Vitest untuk modul TypeScript murni. |
| `npm run tauri:build` | Installer untuk platform saat ini. |
| `npm run tauri:key` | Membuat pasangan kunci pembaruan. |

Learn: [pengujian](../guides/pengujian.md).