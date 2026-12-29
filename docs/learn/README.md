# Learn

Learn menjelaskan konsep yang perlu Anda pegang untuk memakai aplikasi ini. Bacalah berurutan: setiap bagian mengasumsikan bagian sebelumnya.

Kalau Anda hanya ingin menjalankan aplikasinya, lewati Learn dan buka [Quick start: lokal](../quick-start/lokal.md).

## Masalah yang dipecahkan

Toko sparepart mencatat penjualan di kertas. Nota bertumpuk, dan pada akhir bulan tidak ada yang tahu omzet sebenarnya.

Stok dihitung dengan melihat rak. Barang yang terjual dan barang yang baru datang tidak pernah menyeimbangkan angka di buku, sehingga barang hilang tidak terlihat.

Pelanggan langganan mengambil barang dan membayar kemudian. Utang itu tercatat di buku terpisah, dan ketika pelanggan datang membayar sebagian, tidak ada yang ingat sisa utangnya.

Aplikasi ini menjawab ketiganya dengan satu database di perangkat: satu catatan penjualan, satu catatan [stok](#stok-dan-pergerakan), dan satu catatan [utang](#utang-piutang).

## Peran dan izin

**Masalah.** Pemilik toko punya dua karyawan. Karyawan perlu melayani pembeli, tetapi tidak boleh melihat omzet atau menghapus riwayat penjualan.

**Konsep.** Aplikasi mengenal tiga peran: **Owner**, **Admin**, dan **Pegawai**. Sebuah peran menentukan modul menu yang boleh dibuka.

Izin tidak ditebak oleh tampilan. Server mengirim daftar modul yang boleh dibuka oleh pengguna yang sedang login, dan tampilan hanya menampilkan modul itu. Menutup sebuah modul cukup dilakukan di satu tempat, sehingga menu tidak mungkin berbeda dari penjaga perintahnya.

| Modul | Owner | Admin | Pegawai |
| --- | --- | --- | --- |
| Dashboard | ✓ | ✓ | — |
| POS / Kasir | ✓ | ✓ | ✓ |
| Transaksi | ✓ | ✓ | ✓ |
| Produk, Kategori, Cetak Barcode, Cetak Label | ✓ | ✓ | — |
| Daftar Belanja | ✓ | ✓ | — |
| Laporan | ✓ | ✓ | — |
| Pelanggan | ✓ | ✓ | — |
| Utang Piutang | ✓ | ✓ | — |
| Pengguna | ✓ | — | — |
| Pengaturan | ✓ | ✓ | — |

Pegawai tetap dapat **membaca** daftar pelanggan saat melayani kasir supaya pembelian utang bisa dibebankan ke pelanggan yang benar. Mengubah data pelanggan tetap hanya untuk Owner dan Admin.

Ganti password tidak ada di menu Pengaturan. Setiap peran mengganti passwordnya sendiri lewat dialog profil, dan peran tidak dapat mengubah perannya sendiri.

**Yang terbuka.** Peran menentukan modul mana yang boleh membuka [katalog](#katalog), [kasir](#kasir), dan [laporan](#laporan).

## Katalog

**Masalah.** Satu barang punya dua harga: harga normal untuk pembeli umum dan harga reseller untuk bengkel langganan. Barang juga perlu dikelompokkan supaya kasir menemukannya cepat.

**Konsep.** **Produk** adalah satu barang yang dijual, dengan harga normal, harga reseller, dan stok minimum. **Kategori** adalah pengelompokan dua tingkat: kategori dan sub-kategori.

Produk menyimpan **kode** sebagai identitas. Bila kode dikosongkan saat produk dibuat, aplikasi membuatnya sendiri. Pada mode satu perangkat, kode berurut `RM-0001`. Pada mode banyak perangkat, kode memuat kode perangkat sehingga dua perangkat tidak membuat kode yang sama: `RM-001-0001`.

**Bekerja.** Buat kategori, lalu produk di dalamnya. Isi harga reseller hanya bila barang itu memang dijual ke bengkel; kasir memakai harga reseller sebagai pilihan, bukan pengganti harga normal.

**Yang terbuka.** [Stok](#stok-dan-pergerakan) menghitung berapa banyak produk tersisa. [Kasir](#kasir) menjualnya.

## Stok dan pergerakan

**Masalah.** Angka stok di buku tidak pernah cocok dengan rak. Ketika selisih, tidak ada catatan yang bisa menjelaskan ke mana barangnya pergi.

**Konsep.** Stok bukan satu angka yang ditimpa. Stok adalah **stok awal** ditambah jumlah seluruh **pergerakan stok**. Setiap penjualan, penerimaan barang, dan penyesuaian stok menulis satu baris pergerakan.

Karena itu, selisih selalu bisa ditelusuri: riwayat pergerakan produk menunjukkan siapa mengubah apa, kapan, dan dengan catatan apa.

<details>
<summary>Mengapa stok tidak disimpan sebagai satu kolom</summary>

Satu kolom stok harus diperbarui pada setiap penjualan. Dua perangkat yang menjual barang yang sama pada waktu hampir bersamaan akan saling menimpa angka itu, dan salah satu penjualan hilang dari hitungan.

Dengan pergerakan, setiap penjualan menambah satu baris yang tidak menimpa baris lain. Angka stok dihitung dari `stok awal + jumlah pergerakan`, sehingga dua perangkat menghasilkan angka yang sama.

Stok tidak pernah ditampilkan negatif. Penjualan yang melebihi sisa stok ditolak, bukan dicatat sebagai angka minus.
</details>

**Bekerja.** Produk baru mencatat satu pergerakan pembuka berisi stok awal. Menyesuaikan stok menulis satu pergerakan penyesuaian yang wajib bercatatan, misalnya "stok opname".

**Yang terbuka.** [Kasir](#kasir) mengurangi stok lewat pergerakan. [Daftar belanja](#daftar-belanja) menambah stok saat barang diterima.

## Kasir

**Masalah.** Pembeli mengantre, dan mencari barang di daftar panjang memakan waktu. Sebagian barang tidak ada di katalog karena baru datang, dan sebagian pelanggan membayar kemudian.

**Konsep.** **Keranjang** adalah daftar barang pada satu transaksi. Keranjang menerima produk dari katalog maupun **item manual** yang diketik langsung tanpa produk.

Satu transaksi dapat memuat diskon dan satu metode pembayaran: tunai, QRIS, transfer, atau kartu. Bila pelanggan belum membayar penuh, sisa tagihan menjadi [utang](#utang-piutang) atas nama pelanggan itu.

**Bekerja.** Pilih pelanggan bila transaksi berutang, tambahkan barang, terapkan diskon bila ada, lalu simpan pembayaran. Setiap barang yang terjual menulis satu pergerakan stok keluar.

Keranjang dapat disimpan sebagai draft dan dibuka lagi, sehingga transaksi yang tertunda tidak hilang saat kasir berpindah pelanggan.

**Yang terbuka.** [Utang](#utang-piutang) menagih sisanya. [Struk](#struk-dan-printer) mencetak buktinya. [Laporan](#laporan) menjumlahkannya.

## Utang piutang

**Masalah.** Pelanggan langganan membayar sebagian hari ini dan sisanya minggu depan. Tanpa catatan, sisa utangnya hilang.

**Konsep.** Satu transaksi yang belum lunas menghasilkan satu **utang** dengan jumlah, jumlah yang sudah dibayar, dan status.

Status berubah mengikuti pembayaran: **UNPAID** sebelum ada pembayaran, **PARTIAL** setelah pembayaran sebagian, dan **PAID** setelah lunas. Total **outstanding** adalah jumlah seluruh utang yang belum lunas.

**Bekerja.** Buka Utang Piutang, pilih utang, masukkan jumlah yang dibayar. Pembayaran sebagian menambah `dibayar` dan mengubah status, tanpa membuat utang baru.

Riwayat penjualan tidak dapat direset selama masih ada utang yang belum lunas. Aturan ini menjaga agar catatan tagihan tidak hilang bersama transaksinya.

**Yang terbuka.** [Laporan](#laporan) memakai transaksi yang sudah lunas maupun belum.

## Daftar belanja

**Masalah.** Barang habis diketahui saat kasir mencari dan tidak menemukannya. Pesanan ke supplier ditulis di chat, lalu terlupakan.

**Konsep.** **Daftar belanja** adalah draft pesanan ke supplier, berisi barang yang menipis dan barang manual. Draft yang disetujui menjadi **surat pesanan** yang dapat dicetak dan dikirim.

Satu daftar bergerak melalui tiga keadaan: **draft**, **sudah dipesan**, dan **diterima**. Menerima pesanan menambah stok setiap barangnya lewat pergerakan stok, bukan dengan menimpa angka.

**Bekerja.** Tambahkan barang yang menyentuh stok minimum secara otomatis, atau tambahkan barang manual. Atur jumlah dan harga estimasi, simpan draft, tandai sudah dipesan, lalu terima saat barang datang.

Satu barang hanya punya satu baris dalam daftar. Klik barang yang sudah ada menambah jumlahnya, dan nama barang manual dicocokkan dengan katalog serta baris lain tanpa membedakan huruf besar-kecil, sehingga barang tidak dobel. Sebelum menambah barang manual, kolom nama menyarankan barang katalog yang mirip. Untuk memeriksa isi daftar yang sudah panjang, kolom **Cek barang di daftar ini** menyaring baris; bila yang dicari belum ada, kolom itu langsung menawarkan barang katalognya.

**Yang terbuka.** [Stok](#stok-dan-pergerakan) bertambah saat pesanan diterima.

## Laporan

**Masalah.** Pemilik ingin tahu omzet minggu ini, bukan bulan lalu, dan ingin mengirimnya ke akuntan.

**Konsep.** **Laporan** menjumlahkan transaksi pada satu **periode**: minggu, bulan, tahun, atau rentang tanggal pilihan sendiri.

Laporan memuat omzet, jumlah item terjual, rata-rata transaksi, diskon, sebaran metode pembayaran, produk terlaris, dan grafik tren. Grafik menampilkan satu titik per hari; bila periode lebih dari 31 hari, grafik meringkasnya per bulan.

**Bekerja.** Pilih periode, lalu ekspor CSV atau cetak. CSV memakai pemisah titik koma dan UTF-8 agar langsung terbaca di Excel Indonesia, dan disimpan di `Documents/Rizki Motor/Laporan`. Cetak menghasilkan halaman A4 atau PDF.

<details>
<summary>Di mana CSV disimpan bila folder Dokumen tidak dapat ditulis</summary>

Aplikasi mencadangkan berkas ke folder `Laporan` di dalam folder data aplikasi. Di Android, laporan selalu disimpan di sana dan belum dapat dibuka dari file manager. Lihat [rizkimotor.db](../reference/configuration.md#rizkimotordb).
</details>

## Sinkronisasi

**Masalah.** Toko punya dua perangkat: satu di kasir, satu di meja pemilik. Keduanya harus melihat data yang sama, dan koneksi internet tidak selalu ada.

**Konsep.** SQLite lokal tetap menjadi database kerja. Sinkronisasi hanya mengirim **perubahan** ke Supabase, bukan seluruh database.

Setiap perubahan baris dicatat trigger ke **outbox** lokal. Perubahan tertunda untuk baris yang sama digabung menjadi satu event terbaru, sehingga update lalu hapus tidak saling menimpa secara acak. Pengirim dibangunkan segera setelah outbox terisi, tanpa menunggu jadwal.

Event masuk ke tabel **event log** di Supabase. Trigger database mengirim satu notifikasi Broadcast ke channel `store:<id-toko>`, dan perangkat lain menarik event itu. Bila websocket terputus, **polling 4 detik** tetap menarik event. Realtime hanya jalur percepatan; data tetap diambil lewat REST dengan RLS.

Perangkat baru yang bergabung menerima **snapshot** awal berisi seluruh data toko, lalu mengikuti event berikutnya. **ID toko** adalah kunci akses data itu.

<details>
<summary>Mengapa nomor transaksi tidak bentrok antar perangkat</summary>

ID baris memakai slot perangkat 12-bit ditambah bagian acak 39-bit. Nomor yang dibuat otomatis juga memuat kode perangkat: invoice `INV-251205-0001-001`, kode produk `RM-001-0001`, dan surat pesanan `PO-20251205-001-0001`.

Kode perangkat dibuat dan disimpan oleh aplikasi untuk setiap instalasi, bukan diambil dari IMEI, serial number, atau Android ID. Nama perangkat Android memakai pabrikan dan model; desktop memakai nama host.

Event diterapkan dengan `INSERT ... ON CONFLICT(id) DO UPDATE`, sehingga operasi yang terkirim dua kali tidak menggandakan baris.
</details>

**Yang terbuka.** Detail proyek, keamanan RLS, dan batasan ada di [Supabase sync](../../supabase/README.md). Cara menyalakannya ada di [Quick start: Supabase](../quick-start/supabase.md).

## Struk dan printer

**Masalah.** Struk dicetak ke printer thermal, dan printer yang tersedia berbeda di tiap toko: terpasang di Windows, tersambung jaringan, atau Bluetooth.

**Konsep.** Aplikasi mendukung tiga **mode printer**: `windows` memakai spooler Windows, `network` mengirim ke alamat IP porta 9100, dan `bluetooth` memakai RFCOMM di Android. Lebar kertas 58 atau 80 mm mengubah tata letak struk.

Struk memuat identitas toko, logo bila diaktifkan, rincian barang, total, dan footer. Mencetak otomatis setelah transaksi dapat dinyalakan. Kunci pengaturan ini ada di [pengaturan printer](../reference/configuration.md#pengaturan-printer).

Selain dicetak, struk dan struk utang bisa **disimpan sebagai gambar PNG** lewat tombol **Simpan PNG**. Isi struk dan gambar disusun dari sumber yang sama (`src/receiptBlocks.ts`), lalu digambar ke kanvas pada `src/receiptPng.ts` dengan lebar kertas 58 mm dan skala 2x. Gambar disimpan lewat dialog bawaan sistem; izin `dialog:allow-save` dan `fs:allow-write-file` dibatasi ke folder Downloads, Documents, Pictures, dan Desktop.

**Bekerja.** Pilih mode printer di Pengaturan, isi nama printer, alamat IP, atau alamat Bluetooth sesuai mode, lalu cetak satu struk uji lewat transaksi pertama.

Halaman **Cetak Label** (grup Katalog) mencetak label teks bebas seperti nama barang atau model motor ("Supra X") langsung ke printer thermal yang sama. Teks dicetak rata tengah, tebal, dengan ukuran 2x, 3x, atau 4x lebar dan tinggi huruf ESC/POS; teks dibungkus otomatis mengikuti lebar kertas (32 kolom untuk 58 mm, 48 kolom untuk 80 mm). Jumlah salinan bawaan 1 dan dapat diubah sampai 99. Halaman ini tidak terhubung ke daftar produk.

Label barcode memakai Code128. Cetak harga pada label dapat menampilkan harga rupiah, kode harga, atau keduanya; kode harga memetakan digit 0–9 ke huruf A–J dan menyingkat deretan nol.

## Bacaan berikutnya

- [Reference konfigurasi](../reference/configuration.md) — variabel lingkungan, `database.json`, pengaturan printer, dan skema Supabase.
- [Quick start: Supabase](../quick-start/supabase.md) — menyalakan sinkronisasi pada dua perangkat.
- [Rilis](../guides/rilis.md) — membuat versi dan memasang APK.