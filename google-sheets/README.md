# Google Sheets sebagai backend sinkronisasi

Folder ini berisi skrip Apps Script untuk memakai Google Spreadsheet sebagai
backend sinkronisasi Rizki Motor. SQLite tetap menjadi database lokal di
perangkat; Spreadsheet menerima event perubahan dan mengirimkannya ke perangkat
lain.

Cocok untuk uji coba dan toko kecil. Untuk data besar, Supabase lebih cepat.

## Langkah pemasangan

1. Buat Spreadsheet baru di <https://sheets.new>. Beri nama, misalnya
   **Rizki Motor Sync**.
2. Buka **Extensions > Apps Script**.
3. Hapus isi `Code.gs`, lalu tempel seluruh isi `Code.gs` dari folder ini.
4. Buka **Project Settings > Script properties**, tambah properti:
   - Nama: `TOKEN`
   - Nilai: string acak yang panjang, misalnya 40 karakter. Buat dengan
     `openssl rand -hex 24`.
5. Jalankan fungsi `siapkan` sekali dari editor (tombol **Run**). Izinkan akses
   saat diminta. Fungsi ini membuat sheet `events` dan sheet per entitas.
6. Klik **Deploy > New deployment > Web app**:
   - **Execute as**: Me
   - **Who has access**: Anyone
7. Salin URL yang berakhiran `/exec`.
8. Di aplikasi, buka **Pengaturan > Database > Ubah koneksi > Google Sheets**.
   Isi URL `/exec` dan token tadi, tekan **Tes koneksi**, lalu **Simpan koneksi**.

Ulangi langkah 6 (**Manage deployments > Edit > Version: New version**) setiap
kali `Code.gs` diubah.

## Cara kerja

- Setiap perubahan lokal masuk ke outbox SQLite, lalu dikirim ke Apps Script
  dengan aksi `push`. Skrip menulis baris ke sheet `events` dan menyalin isinya
  ke sheet per entitas (`sales`, `products`, `stock_movements`, dan seterusnya)
  agar mudah dibaca.
- Aplikasi menarik event baru dengan aksi `pull`. Tidak ada websocket; data
  perangkat lain masuk lewat polling setiap beberapa detik.
- Token diperiksa di setiap permintaan. Tanpa token yang benar, skrip menolak.

## Batasan

- Satu sel Spreadsheet maksimal 50.000 karakter, jadi gambar produk dan avatar
  tidak ikut disinkronkan. Gambar tetap ada di perangkat yang membuatnya.
- Apps Script punya kuota harian dan batas waktu 6 menit per permintaan.
- Spreadsheet tidak punya transaksi. Jangan mengubah isi sheet secara manual
  saat aplikasi sedang memakai sheet itu; perubahan manual tidak dikirim ke
  perangkat.
- Hapus baris di sheet `events` hanya jika seluruh perangkat sudah sinkron.
