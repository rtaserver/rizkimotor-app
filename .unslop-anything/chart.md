# Chart

Stack: Tauri 2 + React 19 + Vite + TypeScript, SQLite (rusqlite), WebView2 di Windows
Platforms: desktop Windows (WebView2), web build di 375–1440 px
Visits: on

## Top tasks
1. Menyelesaikan transaksi kasir: cari barang, tekan harga Normal/Reseller, bayar (POS / Kasir).
2. Menyusun daftar belanja dari barang yang menipis, lalu mencetak surat pesanan supplier (Daftar Belanja).
3. Melihat penjualan dan stok hari ini, lalu menindaklanjutinya (Dashboard, Laporan, Transaksi).

## Users and context
Pemilik dan kasir bengkel motor di meja kasir, sering satu tangan di ponsel saat melayani pelanggan; dipakai puluhan kali sehari, butuh angka jelas dan tombol besar.

## Brand
- Color: aksen terakota #b0430f (mode gelap #f97a1f), permukaan krem hangat #f1ece4, tinta cokelat gelap; dari tema "panel instrumen bengkel" di src/theme.css.
- Type: Bahnschrift / Segoe UI Variable Display untuk judul, Segoe UI Variable Text untuk teks, Cascadia Mono untuk SKU, invoice, dan angka.
- Keep: palet krem–terakota, judul ringkas berhuruf kapital sebagai eyebrow, label harga bertingkat di kartu produk, dan kepadatan tabel khas alat kerja.
- Style: workshop instrument panel, 2026-12-07.

## Accepted
- tracked-caps-label: eyebrow bagian, header tabel, dan label harga memakai kapital ber-tracking sebagai bahasa visual aplikasi; labelnya nyata, bukan hiasan (2026-12-07).
- status-dot: titik stok selalu didampingi teks status ("Habis", "3 / min 6"), jadi warna bukan satu-satunya sinyal (2026-12-07).

## Off limits
- Struktur navigasi sidebar dan nama modul: dipakai sehari-hari oleh kasir.
- Alur transaksi, perhitungan total/stok/pajak, dan format nomor invoice: logika bisnis.
