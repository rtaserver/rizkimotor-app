# Changelog

Semua perubahan penting pada **Rizki Motor POS** didokumentasikan di berkas ini.
Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/) dan versi mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## [Unreleased]

## [0.12.1] - 2026-12-29

### Diperbaiki

- **Label tercetak di tengah kertas.** Teks label kini diberi jarak kosong yang sama di atas dan di bawahnya sehingga berada di tengah label saat kertas dipotong, dan perintah rata tengah dikirim ulang setelah ukuran huruf diatur agar printer yang mereset perataan tetap menengahkan teks. Pratinjau label juga menampilkan teks di tengah kertas secara vertikal dan horizontal.

## [0.12.0] - 2026-12-29

### Ditambahkan

- **Cetak label teks bebas ke printer thermal.** Modul baru **Cetak Label** di grup Katalog (Owner dan Admin) mencetak label nama seperti "Supra X" langsung ke printer thermal yang diatur di Pengaturan (Windows, jaringan, atau Bluetooth). Teks dicetak rata tengah, tebal, dan besar (2x, 3x, atau 4x lebar dan tinggi huruf ESC/POS), dibungkus otomatis mengikuti lebar kertas (32 kolom untuk 58 mm, 48 kolom untuk 80 mm), dengan jumlah salinan 1–99 dan pratinjau kertas sesuai lebar kertas. Tidak terhubung ke daftar produk dan tidak mengubah database.

## [0.11.0] - 2026-12-28

### Ditambahkan

- **Riwayat stok per produk di halaman Produk.** Tombol riwayat pada setiap baris produk membuka daftar pergerakan stok (waktu, perubahan, saldo setelahnya, catatan, pengguna) dari perintah `list_stock_movements` yang sebelumnya belum pernah ditampilkan. Penyesuaian stok di halaman ini kini mewajibkan catatan agar setiap perubahan bisa ditelusuri.
- **Ubah password di dialog profil untuk semua peran.** Form ubah password dipindah dari halaman Pengaturan ke dialog profil, sesuai aturan akses bahwa setiap peran mengganti password sendiri dan hanya Owner dan Admin yang dapat membuka Pengaturan.
- **Batas galat tampilan.** Galat saat merender satu halaman kini ditampilkan sebagai pesan dengan tombol coba lagi, bukan layar kosong, dan berpindah menu memulihkan aplikasi.
- **Tombol kembali Android menutup dialog lebih dulu.** Dialog, lembar keranjang, dan menu samping yang sedang terbuka ditutup saat tombol kembali ditekan (`src/backButton.ts`), dan perilaku bawaan sistem tetap dipakai saat tidak ada yang terbuka.

### Diubah

- **Build rilis hanya Windows x64 dan Android universal.** Build macOS dan Linux dihapus dari workflow **Release**, `scripts/update-manifest.mjs`, `scripts/release-notes.mjs`, serta dokumentasi rilis, karena build macOS gagal dijalankan pada runner GitHub. Aset rilis kini: NSIS `.exe`, MSI, portable `.exe` Windows, dan APK Android universal; `latest.json` hanya memuat platform `windows-x86_64`.
- **Daftar transaksi memberi tahu batas 200 baris.** Bila daftar berisi 200 transaksi terbaru, halaman menampilkan petunjuk untuk memakai pencarian atau rentang tanggal.
- **Stok contoh di pratinjau browser.** `devMock.ts` kini mencatat pergerakan stok untuk penyesuaian, penjualan, penerimaan barang, dan produk baru, serta memakai subtotal utang dan total transaksi yang sama dengan backend.

### Diperbaiki

- **Laporan, daftar transaksi, dan dashboard memakai indeks tanggal.** Filter `date(created_at) BETWEEN ...` yang memaksa pemindaian seluruh tabel diganti perbandingan rentang `created_at >= awal AND created_at < hari berikutnya`, sehingga query memakai indeks `idx_sales_created`. Pada 100.000 baris uji, satu query laporan turun dari sekitar 13 ms menjadi sekitar 0,003 ms. Tanggal yang tidak berformat `YYYY-MM-DD` tetap ditolak dengan pesan "Format tanggal tidak valid.".
- **Kasir menolak transaksi yang bisa meluap atau tidak masuk akal.** Perkalian harga dan jumlah, penjumlahan subtotal, jumlah item, panjang nama/kode, dan harga item manual kini diperiksa sebelum disimpan, sehingga nilai sangat besar menghasilkan pesan galat alih-alih membuat aplikasi panic (build rilis memakai `panic = "abort"`). Produk yang harga jualnya belum diisi ditolak dengan pesan "Harga jual ... belum diisi." alih-alih terjual dengan harga Rp 0.
- **Transaksi utang harus menyisakan utang.** Transaksi `utang` dengan uang muka sama dengan atau melebihi total kini ditolak, karena sebelumnya tidak membuat catatan utang tetapi tetap tercatat sebagai metode utang dengan kembalian 0. Tombol bayar di Kasir juga nonaktif dan menampilkan peringatan pada kondisi itu.
- **Barang manual dari Daftar Belanja memakai kode perangkat saat toko online.** Produk yang dibuat dari barang manual kini memakai akhiran kode perangkat (`RM-001-0001`), sama seperti pembuatan produk biasa, sehingga dua perangkat tidak membuat kode yang sama.
- **Jumlah produk kategori tidak lagi dihitung ganda.** `list_categories_with_counts` sudah menghitung produk sub-kategori pada kategori induknya; halaman Kategori tidak lagi menambahkan jumlah sub-kategori satu kali lagi pada kartu induk maupun badge total. Teks konfirmasi hapus kategori juga kini sesuai perilaku sebenarnya (produk menjadi tanpa kategori).
- **Pencarian kasir mengurutkan hasil terbaik lebih dulu.** Hasil pencarian diurutkan berdasarkan skor pencocokan sehingga Enter menambahkan barang yang paling cocok. Enter saat kolom pencarian kosong tidak lagi menambahkan produk pertama.
- **Tombol aksi modal tidak lagi terpotong di ponsel.** Baris tombol dialog di layar sempit kini membungkus dan boleh menyusut, sehingga tombol **Tutup** tidak keluar dari sisi kiri layar pada struk setelah pembayaran.
- **Semua menu tampil di jendela desktop setinggi 720 px.** Jarak menu samping dirapatkan pada jendela desktop yang pendek, sedangkan ukuran sentuh di ponsel tidak berubah. Sebelumnya menu **Pengaturan** perlu digulir.
- **Validasi akun konsisten saat mengubah pengguna.** `update_user` kini memakai aturan username yang sama dengan pembuatan akun, dan Owner yang mengubah akunnya sendiri langsung melihat data barunya di sesi berjalan.
- **Pemulihan cadangan tidak berjalan bersamaan dengan sinkronisasi.** `backup_restore` menahan kunci sinkronisasi selama isi database diganti.
- **Perintah berat tidak lagi membekukan jendela.** Login, pembuatan/ubah pengguna (hash Argon2), tes/simpan konfigurasi database, sinkronisasi manual, dan cadangan/pemulihan kini dijalankan di thread pool Tauri (`#[tauri::command(async)]`), bukan di thread utama UI.
- **Berkas token sesi dibatasi untuk pemiliknya di Unix** (mode `0600`), sama seperti `database.json`.
- **Label metode pembayaran di tampilan struk dan ekspor PNG konsisten** ("Bayar (Tunai)", bukan "Bayar (tunai)").
- **Kategori yang dipilih harus masih ada.** Membuat atau mengubah produk dengan kategori yang sudah tidak ada menghasilkan pesan "Kategori yang dipilih tidak ditemukan." alih-alih galat foreign key mentah.
- **Produk tanpa harga jual tidak bisa masuk keranjang.** `addProduct` menolak produk yang harga jualnya belum diisi dengan pesan "Harga ... belum diisi." agar kasir tidak menjual barang dengan harga Rp 0.

## [0.10.3] - 2026-12-10

### Diubah

- **Aturan Firestore tanpa syarat isi field.** `firebase/firestore.rules` kini hanya memeriksa status login pada `stores/{id-toko}/events/{id-event}`. Syarat `request.resource.data.id is string` dan `storeId is string` dihapus karena membuat penulisan ditolak HTTP 403, sedangkan aturan longgar berhasil. Pesan galat sinkronisasi juga menyebut langkah yang gagal (**Saat mengirim event** atau **Saat mengambil event**).
- **Pesan HTTP 403 Firestore lebih menuntun.** Pesan kini menyebut **Firestore Database > Rules** (bukan **Realtime Database**) dan langkah **Publish**, karena aturan yang belum dipublikasikan menghasilkan galat yang sama. `firebase/README.md` menambah bagian pemecahan masalah berisi aturan uji sementara.

## [0.10.2] - 2026-12-10

### Diperbaiki

- **Mengambil event dari Firestore tidak lagi ditolak HTTP 400.** Endpoint `:runQuery` hanya menerima parent berupa dokumen, tetapi aplikasi menaruh koleksi di URL (`/stores/{toko}/events:runQuery`), sehingga Firestore membalas `Document parent name ... lacks "/" at index ...`. Permintaan kini dikirim ke `documents:runQuery` dengan `parent` berisi dokumen toko (`.../documents/stores/{toko}`) dan `collectionId: "events"` di `structuredQuery`. Tes koneksi dan pengambilan event memakai jalur yang sama.

## [0.10.1] - 2026-12-10

### Diperbaiki

- **Menulis event ke Firestore tidak lagi ditolak HTTP 400.** `Write.update.name` dulu berisi URL penuh (`https://firestore.googleapis.com/v1/...`), sehingga Firestore membalas `Document parent name ... lacks "/" at index ...`. Nama dokumen kini memakai bentuk resource `projects/{project}/databases/(default)/documents/stores/{toko}/events/{id}`, sedangkan URL penuh hanya dipakai untuk alamat permintaan.

## [0.10.0] - 2026-12-10

### Ditambahkan

- **Cadangan database otomatis dengan tombol pulihkan.** Aplikasi menulis salinan database lewat `VACUUM INTO` ke folder `Cadangan` di samping `rizkimotor.db`, sekali setiap 24 jam dan setiap kali tombol **Cadangkan sekarang** ditekan. Lima cadangan terakhir disimpan, sisanya dihapus. Kartu **Pengaturan > Database > Cadangan database** menampilkan waktu dan ukuran tiap cadangan, serta tombol **Pulihkan** yang meminta konfirmasi. Sebelum memulihkan, aplikasi membuat cadangan pengaman, lalu mengganti seluruh isi database dan mengakhiri sesi agar pengguna login lagi. Pemulihan hanya tersedia untuk Owner.
- **Pembaruan Android diunduh dan dipasang dari dalam aplikasi.** Tombol **Unduh & Pasang** pada kartu **Pengaturan > Pembaruan Aplikasi** dan dialog pembaruan kini mengunduh `RizkiMotor_<versi>_android-universal.apk` dari rilis GitHub di dalam aplikasi, menampilkan persentase unduhan, lalu membuka pemasang paket Android. Pemakaian pertama meminta izin **Pasang aplikasi tak dikenal** untuk RIZKI MOTOR; setelah diizinkan, tekan tombol sekali lagi. Browser dan file manager tidak diperlukan lagi. Desktop tetap memakai pembaruan bawaan seperti sebelumnya.

- **Sinkronisasi lewat Firebase Firestore.** Mode database baru **Firestore** memakai Firestore REST v1 dan login Firebase Authentication email/password. Event disimpan di `stores/{id-toko}/events`, `serverAt` diisi server, dan gambar yang terlalu besar dikirim ulang tanpa gambar. Tidak ada realtime, dan status menampilkan **Polling Firestore**. Aturan keamanan serta panduan pasang ada di `firebase/`.
- **Sinkronisasi lewat Google Sheets.** Mode database baru **Google Sheets** mengirim event perubahan ke Web App Apps Script dan menarik event perangkat lain, dengan token rahasia pada setiap permintaan. SQLite tetap menjadi database lokal, sedangkan Spreadsheet menyimpan sheet `events` dan salinan per entitas agar mudah dibaca. Skrip dan panduan pasang ada di `google-sheets/`. Tidak ada realtime, dan gambar tidak ikut tersinkron karena batas satu sel Spreadsheet.

### Diubah

- **Build Android diperiksa di CI.** Job **Android** memasang SDK dan NDK, menyiapkan `ANDROID_NDK_HOME`, `CC_aarch64_linux_android`, dan PATH agar `ring` menemukan clang NDK, lalu menjalankan `cargo check` untuk target `aarch64-linux-android`. Job frontend kini juga menjalankan `npx vitest run`. Workflow **Release** hanya berjalan setelah CI hijau, jadi kesalahan build Android tidak sampai ke rilis.

### Diperbaiki

- **`gradlew` dapat dijalankan di Linux.** Berkas `src-tauri/gen/android/gradlew` dulu tercatat dengan mode `100644`, sehingga `./gradlew` ditolak dengan pesan *Permission denied*. Berkas kini tercatat sebagai `100755`.

## [0.9.6] - 2026-12-08

### Keamanan

- **Satu instance per folder data.** Kunci `rizkimotor.lock` di folder data mencegah dua proses menulis ke `rizkimotor.db` yang sama. Setiap platform mengunci tepat sekali: di desktop sebelum jendela dan webview dibuat sehingga peluncuran kedua tidak sempat memuat UI atau memanggil IPC, dan di Android dari app handle setelah build — `dirs::data_dir()` bisa kosong di sana — tetapi tetap sebelum database dibuka. Proses kedua langsung berhenti, lalu jendela yang sudah terbuka difokuskan (atau peringatan ditampilkan).
- **CSP aktif di webview.** Build produksi memakai `script-src 'self'` tanpa skrip inline, mengizinkan gaya inline untuk `style={{…}}` React dan iframe cetak, serta membatasi koneksi ke `'self'`, IPC Tauri, dan `api.github.com` untuk cek pembaruan APK. Skrip boot tema dipindah dari `index.html` ke `public/theme.js`, dan mode dev memakai `devCsp` yang lebih longgar untuk Vite HMR.

### Diperbaiki

- **Penomoran dokumen tahan penyimpanan bersamaan.** Nomor pesanan pembelian, invoice, dan kode produk otomatis yang ditolak database karena sudah dipakai (UNIQUE) kini dibuat ulang lalu dicoba lagi, maksimal empat percobaan di transaksi yang sama, dengan pesan yang meminta menyimpan ulang bila tetap bentrok. Kode produk yang diketik manual tetap ditolak dengan pesan "Kode produk sudah dipakai."
- **Nomor pesanan pembelian berputar sampai bebas.** Penomoran memeriksa nomor yang sudah terpakai sebelum dipakai, sehingga nomor hasil sinkron dari perangkat lain — termasuk perangkat dengan kode yang sama — tidak lagi membuat penyimpanan gagal.
- **Pragma SQLite dipasang eksplisit.** Setiap koneksi database kini menyalakan penegakan foreign key, memberi masa tunggu 5 detik saat berkas sedang dikunci koneksi lain, dan memakai mode WAL agar pembacaan laporan tidak memblokir penulisan kasir. Foreign key ternyata sudah ditegakkan lewat opsi kompilasi SQLite bawaan (`SQLITE_DEFAULT_FOREIGN_KEYS=1`); pragma dipasang agar perilakunya tidak bergantung pada opsi itu. Bila folder data menolak WAL, aplikasi tetap terbuka dengan mode jurnal lama.

## [0.9.5] - 2026-12-08

### Diperbaiki

- **Informasi toko kini tersinkron antarperangkat.** Nama, alamat, telepon, dan footer struk disimpan sebagai profil toko bersama; pengaturan printer tetap lokal per perangkat.
- **Nomor invoice tidak lagi bentrok.** Nomor urut hari ini melewati nomor yang sudah terpakai, sehingga transaksi tidak gagal dengan galat UNIQUE setelah riwayat penjualan direset atau ada nomor yang hilang.
- **Draft transaksi terlindungi antar kasir.** Kasir hanya dapat menghapus draft miliknya sendiri; manajer tetap dapat merapikan semua draft. Mencetak struk dan membuka detail transaksi kasir lain juga ditolak untuk peran Pegawai.
- **Menghapus produk tidak lagi merusak daftar belanja.** Produk yang masih dipakai di daftar belanja yang belum diterima ditolak dengan pesan jelas, dan tautan produk pada pesanan yang sudah diterima dilepas agar foreign key tetap sah.
- **Tombol "Buka folder" laporan bekerja di macOS dan Linux.** Perintah pembuka folder mengikuti sistem operasi, dan folder cadangan memakai folder data aplikasi, bukan `APPDATA` yang hanya ada di Windows.
- **Printer bawaan mengikuti sistem operasi.** macOS dan Linux memakai mode printer jaringan, dan pilihan "Printer Windows" hanya tampil di Windows.
- **Tema awal mengikuti preferensi sistem.** Tema yang sudah ditetapkan skrip di `index.html` dipakai React, sehingga tidak ada kedipan terang/gelap saat aplikasi dibuka.
- **Ekspor CSV laporan aman dari formula.** Sel teks yang diawali `=`, `+`, `-`, `@`, tab, atau CR ditulis dengan awalan apostrof, sehingga Excel dan LibreOffice tidak menjalankannya sebagai formula. Sel angka tetap ditulis sebagai angka.

## [0.9.4] - 2026-12-08

### Ditambahkan

- **Diagnostik event gagal di Pengaturan > Database.** Owner dapat melihat dan menyalin ringkasan pesan error beserta jumlah event tanpa menampilkan ID atau payload.

### Diubah

- **APK rilis Android kini universal.** Satu APK mendukung ABI arm64-v8a, armeabi-v7a, x86, dan x86_64 pada Android 7.0 atau lebih baru.

### Diperbaiki

- **Sinkronisasi mencoba ulang event yang gagal karena urutan foreign key.** Setelah semua halaman event diterapkan, sinkronisasi memutar ulang sekali jika muncul kegagalan foreign key baru. Ini menangani event anak yang tiba sebelum parent karena urutan ID event tidak menjamin urutan penyimpanan; parent yang benar-benar tidak ada tetap dilaporkan.

## [0.9.3] - 2026-12-08

### Ditambahkan

- **Pemeriksaan pembaruan di aplikasi Android.** Kartu **Pengaturan > Pembaruan Aplikasi** kini tampil di ponsel. Aplikasi memeriksa rilis terbaru di GitHub saat dibuka dan lewat tombol **Cek Pembaruan**, menampilkan versi serta catatan rilisnya, lalu tombol **Unduh APK** membuka browser ke berkas `RizkiMotor_<versi>_android-arm64.apk` di halaman rilis GitHub untuk diunduh dan dipasang manual. Jika rilis belum melampirkan APK, tombol membuka halaman rilis. Desktop tetap memasang pembaruan langsung dari dalam aplikasi.
- **Catatan rilis tampil rapi di kartu Pengaturan.** Judul dan butir Markdown kini dirender seperti di dialog pembaruan, bukan teks mentah.

### Diubah

- Kartu pembaruan di layar sempit memakai judul dan penjelasan selebar kartu, tombol setinggi 44 px, dan dialog pembaruan memakai tombol **Unduh APK** di Android.
- Nomor versi tidak lagi dibandingkan saat versi terpasang belum diketahui, sehingga tidak muncul tawaran pembaruan palsu ketika aplikasi belum selesai membaca versinya.

## [0.9.2] - 2026-12-08

### Diperbaiki

- **Halaman Pengaturan tidak lagi bergeser ke samping di Android.** Baris tombol **Sinkron sekarang**, **Salin ID toko**, dan **Ubah koneksi** dulu dipaksa satu baris sehingga total lebarnya melebihi layar ponsel, dan seluruh halaman ikut bisa digeser ke kiri-kanan sampai isinya terpotong di kedua sisi. Baris tombol kini memakai kelas `.action-row` yang membungkus di layar sempit dan di bawah 560 px berubah menjadi tombol selebar kartu dengan tinggi sentuh 44 px; baris **Tes Cetak** dan **Simpan Pengaturan** ikut memakai aturan yang sama.
- **Kartu status database lebih mudah dibaca di ponsel.** Di bawah 520 px label dan nilai kini sejajar dalam satu baris ringkas (bukan lima kotak bertumpuk), label tidak terpotong dua baris, dan ID toko ditampilkan utuh dengan pembungkusan kata alih-alih dipotong elipsis.
- **Halaman Laporan tidak lagi melebar di layar sangat sempit.** Deretan tombol periode laporan sekarang bisa digeser mendatar di dalam kartunya sendiri, dan kartu rekap boleh menyusut mengikuti lebar layar karena kolom kisi tidak lagi menahan lebar minimum.

## [0.9.1] - 2026-12-08

### Diperbaiki

- **Aplikasi Android tidak lagi berhenti dengan galat "state not managed for field `state` on command `auth_status`" saat dibuka.** State aplikasi (koneksi database, sesi login, konfigurasi sinkronisasi) dulu didaftarkan di hook `setup`, yang baru berjalan saat `RunEvent::Ready`. Di Android, webview dibuat oleh activity dan sudah memanggil `auth_status` sebelum hook itu sempat selesai, sehingga layar awal gagal memuat. Pendaftaran state kini dipindah ke `src-tauri/src/lib.rs` tepat setelah `Builder::build()` dan sebelum event loop berjalan, jadi seluruh command selalu menemukan state-nya.

### Diubah

- **Seluruh dependensi diperbarui ke versi terbaru.** Rust: `argon2` 0.5 → 0.6 (salt kini dibuat sendiri lewat feature `getrandom`, tipe PHC pindah ke `password_hash::phc`), `base64` 0.22 → 0.23, dan `windows` 0.62 → 0.101 (fitur `Win32_Graphics_Gdi` ikut diaktifkan karena `OpenPrinterW` dipindah ke balik fitur itu). Hash Argon2 yang tersimpan di database tetap bisa diverifikasi karena format PHC dan parameter default tidak berubah. Frontend: `typescript` 6.0 → 7.0 (compiler native) dan `@vitejs/plugin-react` 6.3.1. CI: `actions/setup-java` v5 → v6.

## [0.9.0] - 2026-12-07

### Ditambahkan

- **Struk bisa disimpan sebagai gambar PNG.** Modal struk setelah pembayaran di **Kasir**, detail **Transaksi**, dan **Struk Utang** punya tombol **Simpan PNG** yang membuka dialog simpan bawaan sistem. Gambar dibuat dengan ukuran kertas 58 mm dan skala 2x supaya tajam saat diperbesar atau dicetak, isinya sama persis dengan struk yang dicetak. Isi struk kini disusun sekali di `src/receiptBlocks.ts` lalu dipakai tampilan struk, ekspor PNG (`src/receiptPng.ts`), dan dialog simpan (`src/receiptSave.ts`), sehingga tampilan dan gambar tidak bisa berbeda. Folder tujuan awal adalah folder **Downloads**; jika dialog simpan tidak tersedia (pratinjau web) berkas langsung diunduh. Izin baru: `dialog:allow-save` dan `fs:allow-write-file` untuk folder Downloads, Documents, Pictures, dan Desktop.

### Diperbaiki

- **Memilih foto produk dan foto profil tidak membuka galeri di Android.** Pemilih berkas sebelumnya berupa `<input type="file">` tersembunyi yang diklik dari tombol; WebView Android mengabaikan klik programatik pada input tersembunyi, jadi galeri tidak pernah terbuka. Keduanya kini memakai tombol berlabel dengan input berkas transparan selebar tombol (`.file-pick`), cara yang didukung WebView Android.
- **Foto dari kamera ponsel tidak lagi ditolak.** Batas ukuran foto produk naik dari 3 MB (dan foto profil 8 MB) menjadi 12 MB, berkas tanpa keterangan tipe MIME dari pengelola berkas Android tetap dicoba, dan pesan galat dibuat jelas. Pemrosesan gambar sekarang satu jalur di `src/image.ts` (dibaca lewat `FileReader` lalu diperkecil ke JPEG) dengan tes untuk batas ukuran dan tipe berkas.

## [0.8.4] - 2026-12-07

### Diubah

- **Pencarian produk memahami kata kunci yang tidak berurutan dan salah ketik.** Setiap kata yang diketik harus ditemukan pada nama, nama kedua, kode, atau kategori produk, sehingga “spool verza” menemukan “Spool Assy - Verza 150 / Megapro New FI 2014”, “starter spool megapro” menemukan produk yang sama lewat nama kedua “Stator Assy …”, dan “roler vario 150” menemukan “Roller Set - Vario 125 / 150 / Genio”. Awalan kata ikut dicari, angka harus sama persis, dan kecocokan pada nama utama diutamakan. Aturan yang sama dipakai halaman **Produk**, **Kasir**, **Cetak Barcode**, dan **Daftar Belanja** lewat `src/search.ts`, dengan aturan setara di `src-tauri/src/search.rs` untuk pencarian di backend.

## [0.8.3] - 2026-12-07

### Ditambahkan

- **Barang manual di Daftar Belanja langsung menjadi produk.** Barang yang diketik manual (belum ada di katalog) kini dibuatkan produknya saat daftar belanja disimpan, memakai kode otomatis `RM-xxxx` dan harga normal dari harga estimasi di daftar. Hasilnya muncul sebagai notifikasi, dan baris daftar belanja langsung memakai produk tersebut sehingga stoknya ikut bertambah saat barang datang. Data lainnya (harga jual, kategori, stok minimum) tinggal dilengkapi di halaman **Produk**. Perintah baru: `create_products_from_purchase`; baris daftar belanja kini membawa `id` agar produk bisa dibuat per baris.
- **Harga normal dan harga jual normal boleh dikosongkan saat menambah produk**, lalu diisi kapan saja lewat **Edit Produk**. Form memberi catatan bahwa harga boleh diisi nanti, daftar produk menampilkan “Belum diisi”, dan label barcode tidak mencetak harga kosong. Saat mengedit, kolom harga yang dikosongkan berarti harga lama dipertahankan.

## [0.8.2] - 2026-12-07

### Diperbaiki

- **Layar setup database tidak bisa digulir di Android.** Halaman pilih database, masuk, dan daftar akun memakai `min-height` tanpa tinggi tetap, sehingga di layar ponsel isi yang lebih tinggi dari layar (misalnya form Supabase) terpotong dan tidak bisa di-scroll. Layar tersebut kini menjadi kontainer gulir setinggi layar: isi pendek tetap di tengah, isi panjang bisa digulir sampai tombol terakhir.
- Area konten utama diberi `min-height: 0`, `overscroll-behavior`, dan `-webkit-overflow-scrolling` agar daftar dan halaman tetap bisa digulir wajar di WebView Android tanpa “mentok” atau menyeret halaman di belakangnya.
## [0.8.1] - 2026-12-07

### Diperbaiki

- **Ikon aplikasi Android** kini memakai logo Rizki Motor yang sama dengan aplikasi desktop. APK sebelumnya memakai ikon bawaan Tauri karena folder ikon Android belum pernah dibuat ulang setelah ikon aplikasi diganti. Ikon adaptif (Android 8+), ikon bulat, dan semua kerapatan layar ikut diperbarui; vektor ikon bawaan Tauri yang tidak terpakai dihapus.
## [0.8.0] - 2026-12-07

### Ditambahkan

- **Pencarian di Daftar Belanja**: kolom cari untuk memeriksa apakah barang sudah ada sebelum menambahkannya. Produk yang sudah masuk daftar ditandai, dan klik berikutnya hanya menambah jumlah, jadi satu barang tidak tercatat dua kali. Aturan draft dipisah ke `src/purchaseDraft.ts` dan diuji.
- **Tes otomatis**: 56 tes Vitest untuk keranjang kasir (`cart.ts`), periode laporan (`reportPeriod.ts`), dan draft belanja (`purchaseDraft.ts`) lewat `npm test`, ditambah tes Rust untuk kebijakan peran dan sinkronisasi.
- **Pemeriksaan dokumentasi** `npm run docs:check` dan job CI **Dokumentasi** yang memeriksa tautan, anchor, dan tabel izin.

### Diubah

- **Hak akses modul satu sumber**: `src-tauri/src/auth.rs` menghitung daftar modul per pengguna (`modules_for`) dan menu di `src/auth.ts` mengikuti `AuthUser.modules`, sehingga menu dan penjaga perintah tidak bisa berbeda.
- **Aritmetika stok** dipusatkan di `src-tauri/src/stock.rs`; modul produk, penjualan, pembelian, dan sinkronisasi memakai jalur yang sama.
- **Halaman Daftar Belanja**: panel editor selalu berada di bawah daftar barang dan selebar kartu, dengan form supplier yang lega serta tombol aksi halaman rata kanan saat barisnya terlipat.
- **README dipecah** ke folder `docs/` (quick start, panduan, referensi, dan materi belajar) agar halaman depan ringkas.

### Diperbaiki

- Sinkronisasi hanya mengirim snapshot awal sekali (`sync::bootstrap`), tidak berulang setiap aplikasi dibuka.
- Antarmuka: deretan kategori kasir bisa digeser dengan penanda yang terlihat; notifikasi tidak lagi menutupi bar keranjang di ponsel; stok terbaca "24 / min 5"; produk tanpa foto tidak lagi menampilkan kotak kosong; aksi baris dan riwayat punya nama aksesibel; filter **Transaksi** dan metrik **Dashboard** tersusun rapi di layar sempit.
## [0.7.0] - 2026-12-06

### Ditambahkan

- Aplikasi **Android** (APK arm64, Android 7.0 atau lebih baru) berbasis Tauri 2 dengan fitur POS yang sama seperti desktop: login, kasir, produk, transaksi, utang piutang, dan laporan.
- Cetak struk dan struk utang di Android melalui **printer Bluetooth** yang sudah dipasangkan di pengaturan Bluetooth Android, selain printer jaringan IP:9100. Di pengaturan aplikasi, pilih mode **Printer Bluetooth**, lalu pilih perangkat dari daftar.

### Diubah

- Di Android, opsi printer Windows, bagian pembaruan aplikasi, dan tombol **Buka folder** laporan disembunyikan karena tidak tersedia di perangkat mobile. Laporan CSV disimpan di folder data aplikasi.
- Tata letak Android menghormati area aman (status bar dan area gestur), sehingga tidak tertutup elemen sistem.

### Catatan

- Pembaruan otomatis dari dalam aplikasi hanya tersedia di desktop. Di Android, unduh APK versi terbaru dan pasang di atas instalasi lama; data tetap tersimpan selama APK ditandatangani dengan kunci yang sama.
- APK Android belum diuji di perangkat fisik. Di Android, daftar printer Bluetooth hanya menampilkan perangkat yang sudah dipasangkan, laporan CSV disimpan di data aplikasi, dan cetak PDF memakai dialog cetak sistem yang belum diuji.

## [0.6.1] - 2026-12-06

### Diperbaiki

- Interaksi dan aksesibilitas antarmuka: backdrop drawer/sidebar kini memakai elemen tombol semantik (dengan dukungan tombol `Escape` untuk keranjang mobile), baris tabel **Transaksi** dan **Cetak Barcode** tidak lagi menggunakan `<tr onClick>` non-semantik, serta baris pratinjau barcode ditandai jelas dengan `.is-selected`.
- Kontras warna dan tipografi: kartu produk/pembelian yang stoknya habis tidak lagi meredupkan seluruh kartu dengan `opacity`, label tanggal grafik dashboard dan teks mikro (`.pt-alt`, `.purchase-*`, label sel tabel mobile) dinaikkan agar terbaca jelas minimal 12 px dan lolos WCAG AA di tema terang maupun gelap.
- Ukuran target sentuh dan tata letak responsif: tombol switch, chip sub-kategori, pil filter, opsi barcode, tautan baris, dan tombol ikon kini menjaga ukuran sentuh nyaman; tabel **Utang Piutang** dan **Cetak Barcode** tidak lagi meluap horizontal pada desktop maupun layar mobile `390px`, serta grid produk kasir tersusun 2 kolom pada layar sempit.
- Menambahkan dukungan `prefers-reduced-motion` untuk animasi dan transisi UI di `App.css`, serta merapikan konsistensi tombol aksi dan bayangan di beberapa halaman modul.

## [0.6.0] - 2026-12-06

### Ditambahkan

- Halaman **Utang** kini menyediakan struk utang yang dapat dilihat, disimpan sebagai PDF, dan dicetak langsung ke printer thermal. Struk menampilkan total transaksi, pembayaran saat transaksi, total utang, jumlah yang sudah dibayar, dan sisa utang terkini.

### Diubah

- Nama produk kini ditampilkan dengan huruf kapital di struk, katalog, keranjang, laporan, daftar belanja, dan tabel transaksi agar lebih rapi dan mudah dibaca.

## [0.5.0] - 2026-12-06

### Ditambahkan

- Pencatatan utang manual langsung dari halaman **Utang** tanpa membuka kasir: pilih pelanggan, isi keterangan dan nominal, lalu sistem membuat invoice utang baru. Stok tidak berubah karena tidak ada produk yang dipotong.
- Input item manual di kasir kini cukup **nama dan jumlah**. Harga dapat diisi saat menambah item atau dikosongkan (0), lalu tetap dapat diisi atau diubah langsung di keranjang sebelum pembayaran; tombol pesanan terkunci sampai semua item manual memiliki harga.

## [0.4.0] - 2026-12-06

### Ditambahkan

- Draft transaksi di halaman kasir: keranjang dapat disimpan sebagai draft lokal, lalu keranjang dikosongkan untuk transaksi baru tanpa kehilangan item sebelumnya. Draft dapat dilanjutkan atau dihapus dari tombol **Draft**; jika keranjang aktif diganti, keranjang lama otomatis disimpan sebagai draft terlebih dahulu.

## [0.3.0] - 2026-12-06

### Ditambahkan

- Langkah pemilihan database pada instalasi baru, sebelum pembuatan akun Owner: **SQLite lokal** (default, offline penuh) atau **Supabase online**.
- Sinkronisasi Supabase antar perangkat memakai event log: trigger SQLite mencatat perubahan ke `sync_outbox`, aplikasi mengirim/mengambil event, dan konflik ID diselesaikan dengan upsert. Perubahan tertunda pada baris yang sama digabung agar urutan update/hapus tetap benar.
- Notifikasi **Supabase Realtime Broadcast** dari trigger database per statement INSERT event, dengan klien websocket di aplikasi. Outbox lokal langsung dibangunkan saat trigger SQLite menulis perubahan, sehingga pengiriman tidak menunggu interval polling.
- Status Realtime di **Pengaturan > Database** (aktif via websocket, menghubungkan, menyambung ulang, atau polling). Jika websocket terputus, polling 4 detik tetap berjalan sebagai fallback.
- Halaman **Pengaturan > Database** untuk melihat status sinkronisasi dan Realtime, menguji koneksi, menyinkronkan manual, menyalin ID toko, dan mengubah koneksi (khusus Owner).
- Skema Supabase siap tempel di `supabase/schema.sql`, lengkap dengan RLS berbasis `x-store-id` dan trigger Broadcast Realtime; panduan ada di `supabase/README.md`.
- Layar **Mengambil data toko** saat perangkat kedua belum memiliki akun, sehingga tidak membuat Owner duplikat sebelum sinkronisasi awal selesai.

### Diubah

- ID baris baru memakai slot perangkat dan bagian acak agar tidak bertabrakan antar perangkat. Saat memakai ID toko, kode produk otomatis menjadi `RM-{kode perangkat}-0001`, nomor surat pesanan `PO-{tanggal}-{kode perangkat}-0001`, dan nomor invoice mendapat akhiran kode perangkat.
- Stok disimpan sebagai `stock_base` + total `stock_movements`; setelah menerima event pergerakan stok, stok dihitung ulang dan dibatasi minimal nol. Event produk yang datang terlambat tidak menimpa stok hasil hitung ulang.
- Event yang gagal diterapkan dicatat dan dapat diulang lewat **Terapkan ulang event gagal** di Pengaturan > Database; cursor dimundurkan agar event diproses ulang berurutan.
- Sinkronisasi awal mengirim dan mengambil beberapa batch per putaran; pembuatan Owner di perangkat pertama menunggu outbox kosong dan tidak ada event gagal.
- Cursor sinkronisasi memakai pasangan waktu server dan ID event agar event dengan waktu server sama tidak terlewat.
- Tes koneksi menolak ID toko yang belum punya akun pengguna tersinkron, sehingga salah ketik saat bergabung tidak membuat Owner duplikat; pemilik toko tetap dapat memindahkan proyek dengan ID toko yang sama.
- Perubahan konfigurasi database ditolak dengan pesan jelas saat sinkronisasi sedang berjalan, bukan menunggu tanpa batas.
- Database lokal murni tidak menumpuk outbox; pencatatan perubahan aktif saat mode online, atau saat toko online pernah disiapkan lalu dipakai offline.
- Pengulangan event gagal memutar ulang event perangkat ini juga agar perubahan lokal yang lebih baru tidak tertimpa event perangkat lain.
- Batch outbox dibatasi ukuran; bila Supabase menolak karena body terlalu besar, gambar/avatar dilewati agar data lain tetap tersinkron.
- Publishable key dikirim lewat header `apikey`; URL proyek menolak path, query, dan kredensial.
- Penerapan event remote berhenti bila ada perubahan lokal baru yang belum terkirim, dan thread latar belakang menampilkan peringatan (bukan mencoba terus) bila key yang tersimpan ternyata service_role/secret.

### Catatan

- Mode Supabase memerlukan tabel dan trigger dari `supabase/schema.sql`. Tanpa tabel tersebut, tes koneksi menampilkan instruksi dan sinkronisasi tidak diaktifkan; tanpa trigger Realtime, polling 4 detik tetap bekerja.
- Channel Realtime bersifat publik dan hanya membawa ID toko, bukan isi data. Siapa pun dengan URL, anon key, dan ID toko dapat berlangganan channel tersebut; ID toko tetap harus diperlakukan sebagai kapabilitas.
- Hanya publishable/anon key yang boleh dimasukkan ke aplikasi. Service role/secret key ditolak.
- ID toko berfungsi sebagai kunci akses data toko dan hanya ditampilkan pada sesi Owner atau sebelum akun pertama dibuat.

## [0.2.6] - 2026-12-05

### Diubah

- Tampilan kini memakai satu lapisan token semantik untuk warna, tipografi, spasi, radius, bayangan, dan status interaksi; palet kedua di `App.css` sudah dihapus.
- Warna aksen, permukaan, field, status, kode, dan print dipetakan ke token yang sama di mode terang dan gelap.
- Skala tipografi, jarak, radius, dan bayangan diperluas lalu diterapkan bertahap pada kartu, tabel, POS, login, dialog pembaruan, laporan, dan pengaturan.
- Grafik dashboard memakai isi batang yang lebih jelas di mode terang.

### Diperbaiki

- Cincin fokus keyboard 2px kini konsisten pada navigasi, tombol, input, select, textarea, dan tautan kartu, termasuk saat komponen lama memakai `outline: none`.
- Teks aksen pada badge, tag, dan tombol lembut memakai warna yang tetap lolos kontras pada permukaan bertint.
- Tabel transaksi terakhir di dashboard tidak lagi terpotong pada layar 360–390 px; kolom sekunder disembunyikan dan total tetap terlihat.
- Kontras teks pada 12 halaman diperiksa ulang di kedua tema tanpa temuan di bawah ambang WCAG AA.

## [0.2.5] - 2026-12-04

### Ditambahkan

- Pemeriksaan pembaruan otomatis saat aplikasi dibuka. Jika versi baru tersedia, dialog pembaruan muncul di halaman mana pun tanpa perlu membuka Pengaturan.
- Dialog menampilkan versi terpasang, versi baru, tanggal rilis, dan catatan rilis lengkap. Tombol **Perbarui Sekarang** mengunduh serta memasang pembaruan langsung dari dialog, sedangkan **Nanti** menutupnya tanpa mengganggu pekerjaan.
- Status pemeriksaan dan pemasangan dipakai bersama oleh dialog global dan Pengaturan > Pembaruan Aplikasi, sehingga tidak ada pemeriksaan ganda.

### Diperbaiki

- Dialog tidak dapat tertutup tanpa sengaja selama pembaruan sedang dipasang. Jika pemasangan gagal, tersedia aksi **Tutup** dan **Coba Lagi**.

## [0.2.4] - 2026-12-04

### Diperbaiki

- POS di layar sempit kini memakai bilah keranjang tetap di bawah beserta panel keranjang geser (bottom sheet), sehingga ringkasan belanja dan tombol checkout tidak lagi tenggelam di bawah daftar produk.
- Tabel Produk, Pelanggan, Transaksi, Utang Piutang, Pengguna, dan Cetak Barcode berubah menjadi kartu berlabel di layar kecil; informasi tidak lagi terpotong dan tidak perlu digeser ke samping.
- Hero dan pratinjau barcode tidak lagi terpotong di layar sempit, dan kolom stok seperti `24 / 5` tetap tampil dalam satu baris.
- Menu samping mobile kini tampil di atas keranjang, item menu yang aktif otomatis terlihat, dan bilah kategori POS bisa digeser tanpa scrollbar yang mengganggu.
- Ringkasan dashboard tidak lagi meluber ke samping pada lebar layar 360-390 px.

### Diubah

- Tombol aksi pada kartu tabel dibuat selebar kartu agar lebih mudah disentuh di perangkat sentuh.
- Tampilan desktop dipertahankan; penyesuaian kartu hanya aktif pada layar di bawah 820 px.

## [0.2.3] - 2026-12-04

### Diperbaiki

- Rilis GitHub sekarang otomatis memakai tag `v<versi>` dari `package.json`, sehingga versi aplikasi dan tag rilis tidak lagi bisa berbeda.
- Workflow **Release** manual kini dapat menimpa rilis versi yang sama beserta seluruh asetnya, termasuk `latest.json` dan berkas signature.
- Pemeriksaan pembaruan kembali menemukan manifest `latest.json` karena aset rilis tidak lagi hilang saat tag sudah ada.
- Workflow tidak lagi gagal ketika rilis untuk versi tersebut sudah ada; aset yang hilang atau belum lengkap akan diunggah ulang.

### Ditambahkan

- **Daftar Belanja / Surat Pesanan supplier**: barang yang habis atau menipis otomatis muncul di daftar saran, bisa ditambah satu per satu atau sekaligus, ditambah barang manual, diatur jumlah serta harga estimasinya, lalu disimpan sebagai draft.
- Surat pesanan A4/PDF berisi identitas toko, supplier, nomor pesanan, tanggal, daftar barang, total estimasi, catatan, dan kolom tanda tangan.
- Riwayat daftar belanja dengan status **Draft**, **Dipesan**, dan **Diterima**; aksi buka, cetak ulang, tandai dipesan, terima barang, dan hapus.
- Menerima barang dari daftar belanja otomatis menambah stok produk terkait dan mencatat pergerakan stok. Barang manual tidak mengubah stok katalog.

## [0.2.2] - 2026-12-03

### Diperbaiki

- Fix Logo background tidak transparant

### Ditambahkan

- Generate keypair dengan menjalankan `npm run tauri:key` atau jika menggunakan Bun `bun run tauri:key`

## [0.2.1] - 2026-12-03

### Diperbaiki

- Latar logo dan seluruh ikon aplikasi (Windows, macOS, Linux, favicon, dan installer) kini transparan sehingga tidak lagi menampilkan kotak hitam di taskbar, shortcut, atau dock.

## [0.2.0] - 2026-12-03

### Ditambahkan

- **Pemeriksaan pembaruan di dalam aplikasi** pada Pengaturan > Pembaruan Aplikasi: status versi terpasang, versi terbaru, tanggal rilis, dan catatan rilis.
- **Update langsung**: pembaruan diunduh dengan bilah progres, dipasang, lalu aplikasi dimulai ulang otomatis tanpa membuka browser.
- Pemeriksaan otomatis saat halaman Pengaturan dibuka beserta tombol **Cek Pembaruan** untuk memeriksa ulang kapan saja.
- Manifest pembaruan `latest.json` yang dibuat otomatis di setiap rilis beserta tanda tangan minisign untuk Windows, macOS (Intel & Apple Silicon), dan Linux.
- Dukungan pembaruan otomatis di macOS, Windows (NSIS), dan Linux AppImage.

### Catatan

- Build tetap **unsigned** (tanpa code signing OS). Tanda tangan pembaruan memakai kunci minisign terpisah, jadi tidak diperlukan sertifikat.
- Pembaruan otomatis hanya berlaku untuk instalasi yang dibangun mulai v0.2.0. Instalasi v0.1.1 perlu memasang v0.2.0 secara manual satu kali.
- Pada Linux, pembaruan otomatis hanya untuk paket **AppImage**; pengguna DEB/RPM memasang versi baru secara manual karena keterbatasan hak akses paket sistem.
- Aplikasi portable (EXE tanpa installer) tidak ikut diperbarui otomatis.
## [0.1.1] - 2026-12-03

### Diperbaiki

- Ikon aplikasi dan installer disegarkan dari logo Rizki Motor sehingga tidak lagi memakai ikon bawaan Tauri.
- Ikon NSIS installer dan uninstaller kini memakai `icons/icon.ico` milik aplikasi.
- Versi dinaikkan agar Windows memperbarui cache ikon dan shortcut setelah pemasangan ulang.

## [0.1.0] - 2026-12-03

### Ditambahkan

- Login dengan peran **Owner**, **Admin**, dan **Pegawai**. Menu dan aksi menyesuaikan peran; sesi tersimpan sehingga tidak perlu login ulang setiap membuka aplikasi.
- Dashboard berisi ringkasan pendapatan, grafik penjualan 7 hari, stok menipis, produk terlaris, dan transaksi terakhir.
- POS/Kasir: pencarian nama atau kode, filter kategori, harga normal dan reseller, item manual, diskon, pembayaran tunai/QRIS/transfer/kartu, serta utang pelanggan.
- Produk: CRUD, gambar produk, stok minimum, penyesuaian stok, riwayat pergerakan stok, dan kode otomatis `RM-0001` bila SKU dikosongkan.
- Kategori dua tingkat (kategori dan sub-kategori) beserta jumlah produk.
- Cetak barcode Code128 dan label barcode, dengan opsi harga normal dan/atau kode harga normal/reseller (A=0 sampai J=9; deretan nol disingkat, misalnya 100000 menjadi BA5).
- Transaksi: filter tanggal dan pencarian, detail struk, serta cetak ulang.
- Pelanggan dan utang piutang: pembayaran sebagian, status lunas, dan total outstanding.
- Pengguna: tambah, edit, reset password, foto profil, serta aktif/nonaktifkan akun.
- Laporan penjualan untuk Owner dan Admin dengan periode **mingguan**, **bulanan**, **tahunan**, atau **rentang tanggal kustom**.
- Ringkasan laporan: omzet, item terjual, rata-rata transaksi, diskon, metode pembayaran, produk terlaris, grafik tren, dan daftar transaksi.
- **Ekspor CSV** seluruh transaksi pada periode terpilih. Berkas memakai UTF-8 dengan BOM dan pemisah `;` agar langsung terbaca di Excel Indonesia.
- **Cetak laporan A4** atau simpan sebagai PDF, lengkap dengan header toko, ringkasan, metode pembayaran, produk terlaris, dan tabel transaksi.
- Pengaturan toko, logo pada struk, printer thermal, lebar kertas 58/80 mm, cetak otomatis, dan ganti password.
- Dukungan printer jaringan **IP:9100** di Windows, macOS, dan Linux.
- Build rilis untuk **Windows x64**, **macOS universal (Apple Silicon + Intel)**, dan **Linux x64** dalam bentuk NSIS, MSI, portable EXE, DMG, AppImage, DEB, dan RPM.
- CI GitHub Actions: pemeriksaan tipe dan build frontend di Node 22 & 24, serta clippy dan test Rust di Windows.
- Workflow rilis otomatis dari tag `v*`, lengkap dengan changelog, checksum SHA-256, dan catatan pemasangan.
- Konfigurasi Dependabot untuk npm, Cargo, dan GitHub Actions.

### Diubah

- Seluruh antarmuka menggunakan bahasa Indonesia dengan mode terang dan gelap.
- Penyimpanan data menggunakan SQLite di folder data aplikasi sesuai platform.
- Build rilis tidak memakai code signing (unsigned) agar dapat dibagikan tanpa sertifikat.

### Diperbaiki

- Peringatan clippy pada modul autentikasi, produk, printer, dan pengaturan agar CI tetap hijau.
- Konfigurasi Dependabot yang sebelumnya tidak memiliki ecosystem valid.

### Keamanan

- Password disimpan sebagai hash Argon2.
- Reset riwayat penjualan hanya untuk Owner, wajib mengetik `RESET`, dan ditolak selama masih ada utang belum lunas.
- Reset hanya menghapus data penjualan dan utang; produk, stok, pelanggan, pengguna, dan pengaturan tetap utuh.
