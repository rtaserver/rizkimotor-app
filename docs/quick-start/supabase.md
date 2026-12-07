# Quick start: Supabase

Tujuan: dua perangkat memakai satu toko, dan perubahan di satu perangkat muncul di perangkat lain.

Quick start ini hanya menyalakan sinkronisasi. Cara kerja outbox, event, dan ID toko dijelaskan di [sinkronisasi](../learn/README.md#sinkronisasi).

## 1. Siapkan proyek Supabase

1. Buat proyek di [Supabase](https://supabase.com/dashboard).
2. Buka **SQL Editor**, tempel seluruh isi [`supabase/schema.sql`](../../supabase/schema.sql), lalu jalankan sekali. Jalankan ulang setiap kali aplikasi diperbarui agar trigger Realtime ikut diperbarui.
3. Buka **Project Settings > API**, salin **Project URL** dan **publishable/anon key**.

Jangan memakai `service_role`, `sb_secret_*`, atau JWT secret di aplikasi desktop. Kunci itu hanya untuk server dan tidak boleh masuk repo, installer, atau berkas konfigurasi.

## 2. Perangkat pertama

1. Jalankan aplikasi ([Quick start: lokal](lokal.md)), pilih **Supabase online**, isi URL dan key, lalu tekan **Tes koneksi**.
2. Setelah tes menunjukkan tabel siap, pilih **Buat toko baru** dan simpan.
3. Buat akun Owner. Data awal terkirim ke Supabase.
4. Buka **Pengaturan > Database**, salin **ID toko**.

## 3. Perangkat berikutnya

1. Jalankan aplikasi, pilih **Supabase online**, isi URL dan key yang sama.
2. Pilih **Gabung toko**, tempel **ID toko**, lalu tes koneksi dan simpan.
3. Setelah data toko muncul, login memakai akun yang sudah ada.

Tes koneksi hanya menerima ID toko yang sudah punya akun pengguna tersinkron. Selesaikan pembuatan Owner di perangkat pertama lebih dulu.

## 4. Periksa hasilnya

Buka **Pengaturan > Database**. Status **Realtime** yang berbunyi **Aktif (websocket)** berarti notifikasi tersambung. Nilai **Polling 4 detik** berarti sinkronisasi tetap berjalan tanpa websocket — jalur lambat, bukan kegagalan.

Ubah satu produk di perangkat pertama. Produk yang sama berubah di perangkat kedua tanpa menekan apa pun.

## Yang perlu diingat

- Perangkat yang sudah berisi data lokal **tidak dapat bergabung** ke toko online yang sudah ada. Instalasi baru diperlukan untuk bergabung.
- Proyek Supabase paket gratis dijeda setelah sekitar seminggu tanpa aktivitas. Pulihkan dari dashboard; data lokal tetap utuh selama proyek dijeda.
- Perlakukan ID toko seperti kode undangan. Siapa pun yang memegang URL, key, dan ID toko dapat membaca serta menulis event toko itu; lihat [keamanan](../../supabase/README.md#4-keamanan).

## Bacaan terkait

- [Sinkronisasi](../learn/README.md#sinkronisasi) — outbox, event, snapshot, dan batasannya.
- [Skema Supabase](../reference/configuration.md#skema-supabase) — objek yang dibuat `schema.sql`.