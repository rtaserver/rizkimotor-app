import { DEBT_STATUS_LABEL, type Debt } from "./debts";
import { formatRupiah } from "./products";
import { PAYMENT_LABEL, type Sale } from "./sales";
import type { Settings } from "./settings";
import { formatDate, formatDateTime } from "./ui";

export type ReceiptRow = {
  label: string;
  value: string;
  /** Baris kecil untuk keterangan transaksi. */
  small?: boolean;
  /** Baris total yang ditebalkan. */
  total?: boolean;
};

export type ReceiptItemLine = {
  name: string;
  qtyPrice: string;
  amount: string;
};

export type ReceiptBlock =
  | { kind: "store"; name: string; details: string[] }
  | { kind: "heading"; text: string }
  | { kind: "rows"; rows: ReceiptRow[] }
  | { kind: "items"; items: ReceiptItemLine[] }
  | { kind: "note"; text: string }
  | { kind: "divider" }
  | { kind: "footer"; text: string };

const DIVIDER: ReceiptBlock = { kind: "divider" };

function storeBlock(settings: Settings | null): ReceiptBlock {
  return {
    kind: "store",
    name: settings?.storeName?.trim() || "RIZKI MOTOR",
    details: [
      settings?.storeAddress?.trim() || "",
      settings?.storePhone ? `Telp ${settings.storePhone}` : "",
    ].filter(Boolean),
  };
}

function footerBlock(settings: Settings | null): ReceiptBlock {
  return {
    kind: "footer",
    text: settings?.receiptFooter?.trim() || "Terima kasih atas kunjungan Anda.",
  };
}

function itemsBlock(items: { name: string; qty: number; price: number; lineTotal: number }[]): ReceiptBlock {
  return {
    kind: "items",
    items: items.map((item) => ({
      name: item.name.toUpperCase(),
      qtyPrice: `${item.qty} x ${formatRupiah(item.price)}`,
      amount: formatRupiah(item.lineTotal),
    })),
  };
}

/** Menyusun isi struk penjualan, dipakai tampilan struk dan ekspor PNG. */
export function saleReceiptBlocks(sale: Sale, settings: Settings | null): ReceiptBlock[] {
  const itemsTotal = sale.items.reduce((sum, item) => sum + item.lineTotal, 0);
  const info: ReceiptRow[] = [
    { label: "No", value: sale.invoice, small: true },
    { label: "Tanggal", value: formatDateTime(sale.createdAt), small: true },
    { label: "Kasir", value: sale.cashierName, small: true },
  ];
  if (sale.customerName) info.push({ label: "Pelanggan", value: sale.customerName, small: true });

  const totals: ReceiptRow[] = [{ label: "Subtotal", value: formatRupiah(itemsTotal) }];
  if (sale.discount > 0) totals.push({ label: "Diskon", value: `-${formatRupiah(sale.discount)}` });
  totals.push(
    { label: "TOTAL", value: formatRupiah(sale.total), total: true },
    { label: `Bayar (${PAYMENT_LABEL[sale.method] ?? sale.method})`, value: formatRupiah(sale.paid) },
    { label: "Kembali", value: formatRupiah(sale.change) },
  );
  if (sale.paid < sale.total) {
    totals.push({ label: "Sisa utang", value: formatRupiah(sale.total - sale.paid) });
  }

  const blocks: ReceiptBlock[] = [
    storeBlock(settings),
    DIVIDER,
    { kind: "rows", rows: info },
    DIVIDER,
    itemsBlock(sale.items),
    DIVIDER,
    { kind: "rows", rows: totals },
  ];
  if (sale.note) blocks.push({ kind: "note", text: `Catatan: ${sale.note}` });
  blocks.push(DIVIDER, footerBlock(settings));
  return blocks;
}

/** Menyusun isi struk utang, dipakai tampilan struk dan ekspor PNG. */
export function debtReceiptBlocks(debt: Debt, settings: Settings | null): ReceiptBlock[] {
  const info: ReceiptRow[] = [
    { label: "No", value: debt.invoice, small: true },
    { label: "Tanggal", value: formatDateTime(debt.createdAt), small: true },
    { label: "Pelanggan", value: debt.customerName, small: true },
    { label: "Status", value: DEBT_STATUS_LABEL[debt.status], small: true },
  ];

  const totals: ReceiptRow[] = [
    { label: "Total transaksi", value: formatRupiah(debt.transactionTotal) },
    { label: "Dibayar saat transaksi", value: formatRupiah(debt.transactionPaid) },
    { label: "Total utang", value: formatRupiah(debt.amount) },
    { label: "Sudah dibayar", value: formatRupiah(debt.paid) },
    { label: "SISA UTANG", value: formatRupiah(debt.amount - debt.paid), total: true },
  ];
  if (debt.dueDate) totals.push({ label: "Jatuh tempo", value: formatDate(debt.dueDate), small: true });

  return [
    storeBlock(settings),
    DIVIDER,
    { kind: "heading", text: "STRUK UTANG" },
    { kind: "rows", rows: info },
    DIVIDER,
    itemsBlock(debt.items),
    DIVIDER,
    { kind: "rows", rows: totals },
    DIVIDER,
    footerBlock(settings),
  ];
}
