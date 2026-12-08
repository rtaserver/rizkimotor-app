# Supabase sync

Folder ini berisi skema event log untuk mode **Supabase online**. Aplikasi tetap memakai SQLite lokal sebagai database kerja; Supabase menyimpan log perubahan dan dipakai untuk sinkronisasi antar perangkat.

## 1. Siapkan proyek

1. Buat proyek di [Supabase](https://supabase.com/dashboard).
2. Buka **SQL Editor**, tempel seluruh isi [`schema.sql`](./schema.sql), lalu jalankan sekali. Skema ini juga memasang trigger notifikasi Realtime; jalankan ulang setelah memperbarui aplikasi agar trigger ikut diperbarui.
3. Buka **Project Settings > API** dan salin **Project URL** serta **publishable/anon key**.

Jangan memakai `service_role`, `sb_secret_*`, atau JWT secret di aplikasi desktop. Kunci tersebut hanya untuk server dan tidak boleh disimpan di repo, installer, atau berkas konfigurasi.

## 2. Aktifkan di aplikasi

**Perangkat pertama**

1. Jalankan aplikasi, pilih **Supabase online**, isi URL dan publishable/anon key, lalu tekan **Tes koneksi**.
2. Setelah tes menunjukkan tabel siap, pilih **Buat toko baru** dan simpan.
3. Buat akun Owner. Aplikasi akan mengirim data awal ke Supabase.
4. Buka **Pengaturan > Database**, salin **ID toko**.

**Perangkat berikutnya**

1. Jalankan aplikasi, pilih **Supabase online**, isi URL dan key yang sama.
2. Pilih **Gabung toko**, tempel **ID toko** dari perangkat pertama, lalu tes koneksi dan simpan. Tes hanya menerima ID toko yang sudah punya akun pengguna tersinkron; selesaikan pembuatan Owner dan sinkronisasi awal di perangkat pertama lebih dulu.
3. Aplikasi mengambil akun/toko dari Supabase. Setelah data muncul, login memakai akun yang sudah ada.

Jika perangkat kedua dibuka saat offline, aplikasi menampilkan layar **Mengambil data toko** dan mencoba lagi otomatis. Jangan membuat Owner baru di perangkat kedua sebelum data toko berhasil diambil. Pada perangkat yang bergabung, tombol **Pakai SQLite lokal** sengaja tidak ditampilkan agar akun Owner lokal tidak ikut terkirim sebagai Owner kedua. Pastikan ID toko disalin persis dari perangkat pertama; tes koneksi menolak ID yang belum punya akun pengguna tersinkron.

## 3. Cara kerja singkat

- Setiap perubahan baris di SQLite dicatat ke `sync_outbox` oleh trigger. Perubahan tertunda untuk baris yang sama digabung menjadi satu event terbaru, sehingga update lalu hapus tidak saling menimpa secara acak.
- Begitu outbox lokal terisi, aplikasi langsung membangunkan pengirim tanpa menunggu interval polling.
- Setelah event masuk ke `rizkimotor_events`, trigger database mengirim satu notifikasi Broadcast publik ke channel `store:<id-toko>`. Perangkat lain yang terhubung langsung menarik event tersebut.
- Jika websocket terputus atau notifikasi hilang, polling 4 detik tetap mengambil event secara berkala. Realtime hanya jalur percepatan; data tetap diambil lewat REST/RLS.
- Event diterapkan dengan `INSERT ... ON CONFLICT(id) DO UPDATE`, jadi operasi bisa diulang tanpa menggandakan baris.
- ID baris memakai slot perangkat 12-bit + bagian acak 39-bit agar ID antar perangkat tidak bertabrakan.
- Nomor yang dibuat otomatis memakai kode perangkat agar tidak bentrok: invoice `INV-251205-0001-001`, kode produk `RM-001-0001`, dan surat pesanan `PO-20251205-001-0001`.
- Stok dihitung ulang dari `stock_base + jumlah stock_movements`, sehingga penjualan dari beberapa perangkat saling menyesuaikan. Stok tidak pernah ditampilkan negatif.

Status **Realtime** terlihat di **Pengaturan > Database**. Nilai **Aktif (websocket)** berarti notifikasi tersambung; **Polling 4 detik** berarti sinkronisasi tetap berjalan tanpa websocket. Jika status terus kembali ke polling, pastikan skema terbaru sudah dijalankan, Realtime proyek aktif, dan pengaturan **Allow public access** di Realtime tidak dimatikan.

## 4. Keamanan

RLS memakai header `x-store-id` sebagai kapabilitas toko. Siapa pun yang memiliki URL, publishable/anon key, dan ID toko dapat membaca/menulis event toko tersebut. Perlakukan ID toko seperti kode undangan, bukan rahasia publik. Aplikasi hanya menampilkannya pada sesi Owner atau sebelum akun pertama dibuat.

- Hanya grant `select, insert` untuk `anon` dan `authenticated`; tidak ada update/delete event. RLS dipaksa aktif (`force row level security`).
- Tabel tidak dipakai lewat Postgres Changes dan tidak perlu ditambahkan ke publication `supabase_realtime`. Notifikasi memakai Broadcast dari trigger database.
- Channel Broadcast bersifat publik dan hanya membawa ID toko, bukan isi data. Siapa pun yang memiliki URL, anon key, dan ID toko dapat berlangganan channel tersebut; perlakukan ID toko sebagai kapabilitas seperti pada RLS. Pesan broadcast juga dapat dipalsukan; efeknya hanya memicu tarik ulang, sedangkan data tetap dilindungi RLS.
- Publishable key (`sb_publishable_*`) dikirim pada header `apikey`; anon JWT lama juga memakai `Authorization: Bearer`.
- Aplikasi menolak key yang terlihat seperti `service_role` atau `sb_secret_*`.
- Ganti/rotasi kunci apa pun yang pernah terekspos di chat, log, atau commit.

## 5. Batasan saat ini

> **Penting:** sinkronisasi ini bukan pengganti kontrol akses per pengguna di server. Publishable/anon key dan ID toko adalah kapabilitas; siapa pun yang memilikinya dapat membaca atau menambah event toko tersebut, termasuk hash password pengguna. Gunakan perangkat dan jaringan toko yang tepercaya, jangan membagikan ID toko ke publik, dan rotasi key bila bocor.

- Realtime memakai websocket Supabase Broadcast untuk notifikasi, dengan polling 4 detik sebagai fallback. Notifikasi bersifat best-effort; kehilangan notifikasi tidak menghilangkan data karena event tetap diambil lewat polling.
- Realtime tidak memakai Postgres Changes, sehingga tabel tidak perlu masuk publication. Jika Realtime dinonaktifkan di proyek, sinkronisasi tetap berjalan lewat polling.
- Konflik edit memakai event terakhir yang tiba (last-write-wins).
- Kode produk, nomor telepon pelanggan, dan username yang sama persis di dua perangkat dapat gagal diterapkan; kegagalan dicatat di tabel lokal `sync_errors`. Perbaiki bentroknya, lalu tekan **Terapkan ulang event gagal** di **Pengaturan > Database**.
- Pembayaran utang bersamaan dari dua perangkat dapat saling menimpa; hindari input bersamaan untuk transaksi yang sama.
- Terima surat pesanan hanya di satu perangkat. Menerima pesanan yang sama di dua perangkat akan menambah stok dua kali.
- Penjualan bersamaan dapat melebihi stok yang tersedia. Stok akhir dibatasi minimal nol, jadi periksa stok fisik bila beberapa kasir menjual barang yang sama pada waktu yang hampir bersamaan.
- Menghapus produk/kategori/pelanggan di satu perangkat saat perangkat lain memakai data tersebut dapat meninggalkan referensi lama. Lakukan penghapusan saat perangkat lain tidak sedang bertransaksi.
- Proyek Supabase paket gratis dijeda setelah sekitar seminggu tanpa aktivitas. Selama dijeda, sinkronisasi berhenti dan data baru tetap tersimpan di SQLite perangkat; pulihkan proyek dari dashboard Supabase. Paket gratis hanya dapat dipulihkan dalam batas waktu yang ditentukan Supabase, jadi jadwalkan cadangan data.
- Log event tidak dibersihkan otomatis. Untuk toko yang sangat ramai, arsipkan event lama secara berkala dengan contoh SQL di bagian 6 agar tabel tidak terus membesar.
- Kiriman dibatasi sekitar 1,5 MB per batch. Jika Supabase menolak body dengan HTTP 413, aplikasi mengirim ulang tanpa kolom `image`/`avatar` agar data lain tetap tersinkron; foto yang sangat besar tidak ikut ke perangkat lain.
- Nama, alamat, telepon, dan footer struk disinkronkan sebagai profil toko bersama pada perangkat yang memakai ID toko yang sama. Pengaturan printer dan preferensi perangkat lainnya tetap lokal.
- Informasi toko non-default yang sudah tersimpan di versi lama dimigrasikan ke profil bersama saat aplikasi dibuka; perangkat perlu memakai versi aplikasi yang mendukung sinkronisasi profil toko.
- Skema ini hanya event log. Jangan mengubah tabel `rizkimotor_events` secara manual saat aplikasi berjalan.

## 6. Membersihkan event lama

Event lama boleh dihapus agar tabel tidak membengkak. Lakukan hanya saat semua perangkat sudah membaca event tersebut, karena perangkat yang belum pernah membacanya tidak akan menerimanya lagi.

```sql
-- Buat tabel arsip sekali (opsional).
create table if not exists public.rizkimotor_events_archive
    (like public.rizkimotor_events including all);

insert into public.rizkimotor_events_archive
select * from public.rizkimotor_events
where server_at < now() - interval '90 days'
on conflict (id) do nothing;

delete from public.rizkimotor_events
where server_at < now() - interval '90 days';
```

Jalankan lewat SQL Editor (bukan anon key), lalu periksa ukuran database di **Project Settings > Database**. Menghapus event lama tidak menghapus data di SQLite tiap perangkat.
