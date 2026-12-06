/// Format angka & mata uang — satu sumber kebenaran untuk seluruh aplikasi.
/// (Dipusatkan dari products.ts, reports.ts, print.ts, purchases.ts, debtReceiptPrint.ts.)

const rupiahFormatter = new Intl.NumberFormat("id-ID", {
  style: "currency",
  currency: "IDR",
  maximumFractionDigits: 0,
});

const numberFormatter = new Intl.NumberFormat("id-ID");

/// "Rp 12.500" — format mata uang penuh untuk UI.
export const formatRupiah = (value: number) => rupiahFormatter.format(value);

/// "Rp 12.500" — varian ringkas untuk HTML cetak (nota/laporan).
export const formatRupiahPlain = (value: number) => `Rp ${numberFormatter.format(value)}`;

export const formatNumber = (value: number) => numberFormatter.format(value);
