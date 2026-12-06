import { DEBT_STATUS_LABEL, type Debt } from "./debts";
import { formatRupiah } from "./format";
import { escapeHtml, printHiddenFrame } from "./html";
import type { Settings } from "./settings";
import { formatDate, formatDateTime } from "./ui";

export function printDebtReceipt(debt: Debt, settings: Settings | null) {
  const storeName = settings?.storeName?.trim() || "RIZKI MOTOR";
  const paperWidth = settings?.paperWidth === 58 ? 58 : 80;
  const fontSize = paperWidth === 58 ? "8.4pt" : "9.5pt";
  const remaining = debt.amount - debt.paid;
  const row = (label: string, value: string, className = "") =>
    `<div class="row ${className}"><span>${escapeHtml(label)}</span><span>${escapeHtml(value)}</span></div>`;
  const items = debt.items
    .map(
      (item) => `<div class="item">
        <div class="item-name">${escapeHtml(item.name.toUpperCase())}</div>
        <div class="row small"><span>${item.qty} x ${escapeHtml(formatRupiah(item.price))}</span><span>${escapeHtml(formatRupiah(item.lineTotal))}</span></div>
      </div>`,
    )
    .join("");
  const dueDate = debt.dueDate ? row("Jatuh tempo", formatDate(debt.dueDate), "small") : "";
  const html = `<!doctype html>
  <html lang="id"><head><meta charset="utf-8"><title>Struk Utang ${escapeHtml(debt.invoice)}</title>
  <style>
    @page { size: ${paperWidth}mm auto; margin: 3mm; }
    * { box-sizing: border-box; }
    body { margin: 0; color: #000; font-family: "Courier New", monospace; font-size: ${fontSize}; line-height: 1.35; }
    .receipt { width: ${paperWidth - 6}mm; margin: 0 auto; }
    .center { text-align: center; }
    .store { font-size: 13pt; font-weight: 800; }
    .small { font-size: 8.4pt; }
    .title { text-align: center; font-size: 10pt; font-weight: 800; letter-spacing: 1pt; margin: 1.5mm 0; }
    .line { border-top: 1px dashed #000; margin: 2.5mm 0; }
    .row { display: flex; justify-content: space-between; gap: 2mm; }
    .row span:last-child { text-align: right; white-space: nowrap; }
    .item { margin-bottom: 1.8mm; break-inside: avoid; }
    .item-name { font-weight: 700; text-transform: uppercase; }
    .total { font-size: 10.5pt; font-weight: 800; }
    .footer { text-align: center; font-size: 8.4pt; }
  </style></head><body>
  <div class="receipt">
    <div class="center">
      <div class="store">${escapeHtml(storeName)}</div>
      ${settings?.storeAddress ? `<div class="small">${escapeHtml(settings.storeAddress)}</div>` : ""}
      ${settings?.storePhone ? `<div class="small">Telp ${escapeHtml(settings.storePhone)}</div>` : ""}
    </div>
    <div class="line"></div>
    <div class="title">STRUK UTANG</div>
    ${row("No", debt.invoice, "small")}
    ${row("Tanggal", formatDateTime(debt.createdAt), "small")}
    ${row("Pelanggan", debt.customerName, "small")}
    ${row("Status", DEBT_STATUS_LABEL[debt.status], "small")}
    <div class="line"></div>
    ${items}
    <div class="line"></div>
    ${row("Total transaksi", formatRupiah(debt.transactionTotal))}
    ${row("Dibayar saat transaksi", formatRupiah(debt.transactionPaid))}
    ${row("Total utang", formatRupiah(debt.amount))}
    ${row("Sudah dibayar", formatRupiah(debt.paid))}
    ${row("SISA UTANG", formatRupiah(remaining), "total")}
    ${dueDate}
    <div class="line"></div>
    <div class="footer">${escapeHtml(settings?.receiptFooter?.trim() || "Terima kasih atas kunjungan Anda.")}</div>
  </div>
  </body></html>`;

  printHiddenFrame(html);
}