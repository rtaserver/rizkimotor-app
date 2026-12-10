# Firebase Firestore sebagai backend sinkronisasi

Folder ini berisi bahan untuk memakai Firebase Firestore sebagai backend
sinkronisasi Rizki Motor. SQLite tetap menjadi database lokal di perangkat;
Firestore menerima event perubahan dan mengirimkannya ke perangkat lain.

Aplikasi memakai Firestore REST v1 tanpa SDK, jadi tidak ada berkas
`google-services.json` dan tidak ada plugin Android tambahan.

## Langkah pemasangan

1. Buka <https://console.firebase.google.com>, lalu **Add project**. Catat
   **Project ID**, misalnya `rizkimotor-1a2b3`.
2. Buka **Build > Authentication > Get started > Sign-in method**, aktifkan
   **Email/Password**.
3. Buka tab **Users > Add user**. Isi email dan password untuk toko, misalnya
   `toko@rizkimotor.id`. Akun ini dipakai semua perangkat toko.
4. Buka **Build > Firestore Database > Create database**. Pilih lokasi
   terdekat, misalnya `asia-southeast2`. Mode produksi boleh dipilih karena
   aturan di langkah 5 menggantikannya.
5. Buka tab **Rules**, tempel seluruh isi `firestore.rules` dari folder ini,
   lalu tekan **Publish**.
6. Buka **Project settings > General > Your apps**, lalu catat **Web API key**.
7. Di aplikasi, buka **Pengaturan > Database > Ubah koneksi > Firestore**. Isi
   Project ID, Web API key, email, dan password tadi. Tekan **Tes koneksi**,
   lalu **Simpan koneksi**.

Ulangi langkah 7 pada setiap perangkat baru. Untuk bergabung ke toko yang sudah
ada, isi juga **ID toko** dari perangkat pertama.

## Cara kerja

- Setiap perubahan lokal masuk ke outbox SQLite, lalu dikirim ke
  `stores/{id-toko}/events/{id-event}` dengan satu permintaan `commit` per
  batch.
- Aplikasi menarik event baru dengan `runQuery` pada koleksi `events`, diurutkan
  menurut `serverAt`, maksimal 200 dokumen per halaman.
- `serverAt` diisi server lewat `updateTransforms` (`REQUEST_TIME`), sehingga
  urutan sama di semua perangkat.
- Login memakai Firebase Authentication email/password. ID token disimpan di
  memori sampai hampir kedaluwarsa, jadi tidak ada login ulang setiap putaran.
- Tidak ada websocket. Perangkat mengambil data baru lewat polling, dan status
  **Realtime** selalu `off`.

## Batasan

- Satu dokumen maksimal 1 MiB dan satu `commit` maksimal 500 tulisan. Batch
  aplikasi dibatasi 100 event, dan gambar yang terlalu besar dikirim ulang tanpa
  gambar.
- Firestore adalah satu database bersama untuk satu project. Aturan di atas
  membolehkan setiap akun yang login membaca semua toko di project itu. Pakai
  satu project per toko bila toko lain tidak boleh saling melihat data.
- Query `serverAt >= cursor` mengambil ulang event di detik yang sama. Aplikasi
  menyaringnya lewat tabel `sync_seen`, jadi tidak ada data ganda.
- Biaya Firestore dihitung per operasi baca dan tulis. Sinkronisasi 4 detik
  membaca dokumen kosong bila tidak ada data baru.
- Hapus dokumen di koleksi `events` hanya jika seluruh perangkat sudah sinkron.
