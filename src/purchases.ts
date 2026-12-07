import { invoke } from "@tauri-apps/api/core";
import { formatRupiah, type Product } from "./products";

export type PurchaseStatus = "DRAFT" | "ORDERED" | "RECEIVED";

export type PurchaseLine = {
  id: number;
  productId: number | null;
  code: string;
  name: string;
  qty: number;
  costPrice: number;
  lineTotal: number;
};

export type PurchaseOrder = {
  id: number;
  number: string;
  supplierName: string;
  supplierPhone: string;
  supplierAddress: string;
  orderDate: string;
  note: string;
  status: PurchaseStatus;
  total: number;
  createdAt: string;
  updatedAt: string;
  receivedAt: string | null;
  items: PurchaseLine[];
};

export type PurchaseOrderSummary = {
  id: number;
  number: string;
  supplierName: string;
  orderDate: string;
  status: PurchaseStatus;
  total: number;
  createdAt: string;
  itemCount: number;
};

export type PurchaseLineInput = {
  productId?: number | null;
  name?: string;
  code?: string;
  qty: number;
  costPrice?: number | null;
};

export type PurchaseOrderInput = {
  supplierName: string;
  supplierPhone: string;
  supplierAddress: string;
  orderDate: string;
  note: string;
  items: PurchaseLineInput[];
};

export type StoreInfo = {
  name: string;
  address: string;
  phone: string;
};

export const PURCHASE_STATUS_LABEL: Record<PurchaseStatus, string> = {
  DRAFT: "Draft",
  ORDERED: "Dipesan",
  RECEIVED: "Diterima",
};

export const purchaseApi = {
  list: (search = "") => invoke<PurchaseOrderSummary[]>("list_purchase_orders", { search }),
  get: (id: number) => invoke<PurchaseOrder>("get_purchase_order", { id }),
  save: (id: number | null, input: PurchaseOrderInput) =>
    invoke<PurchaseOrder>("save_purchase_order", { id, input }),
  markOrdered: (id: number) => invoke<PurchaseOrder>("mark_purchase_ordered", { id }),
  receive: (id: number) => invoke<PurchaseOrder>("receive_purchase_order", { id }),
  remove: (id: number) => invoke<void>("delete_purchase_order", { id }),
  /// Menjadikan barang manual (yang diketik di daftar belanja) sebagai produk baru.
  toProducts: (id: number, lineIds: number[] = []) =>
    invoke<Product[]>("create_products_from_purchase", { input: { purchaseId: id, lineIds } }),
};

const escapeHtml = (value: string) =>
  value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");

const formatDateOnly = (value: string) => {
  const date = new Date(`${value}T00:00:00`);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleDateString("id-ID", {
    day: "2-digit",
    month: "long",
    year: "numeric",
  });
};

/// Cetak daftar belanja sebagai surat pesanan yang bisa dikirim ke supplier.
export function printPurchaseOrder(order: PurchaseOrder, store: StoreInfo) {
  const rows = order.items
    .map(
      (item, index) => `<tr>
        <td class="num">${index + 1}</td>
        <td class="mono">${escapeHtml(item.code || "-")}</td>
        <td>${escapeHtml(item.name)}</td>
        <td class="num">${item.qty.toLocaleString("id-ID")}</td>
        <td class="num">${formatRupiah(item.costPrice)}</td>
        <td class="num">${formatRupiah(item.lineTotal)}</td>
      </tr>`,
    )
    .join("");
  const note = order.note.trim()
    ? `<div class="note"><strong>Catatan:</strong><br/>${escapeHtml(order.note).replace(/\n/g, "<br/>")}</div>`
    : "";
  const supplierAddress = order.supplierAddress.trim()
    ? `<p>${escapeHtml(order.supplierAddress).replace(/\n/g, "<br/>")}</p>`
    : "";
  const supplierPhone = order.supplierPhone.trim()
    ? `<p>Telp: ${escapeHtml(order.supplierPhone)}</p>`
    : "";
  const printedAt = new Date().toLocaleString("id-ID", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });

  const html = `<!doctype html>
  <html lang="id"><head><meta charset="utf-8"><title>Surat Pesanan ${escapeHtml(order.number)}</title>
  <style>
    @page { size: A4; margin: 16mm 15mm; }
    * { box-sizing: border-box; }
    body { margin: 0; font-family: "Segoe UI", Arial, sans-serif; color: #111; font-size: 10.5pt; line-height: 1.45; }
    .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16mm; padding-bottom: 4mm; border-bottom: 2px solid #111; }
    .store strong { display: block; font-size: 16pt; letter-spacing: 0.02em; }
    .store p { margin: 1mm 0 0; color: #333; font-size: 9pt; }
    .doc { text-align: right; flex-shrink: 0; }
    .doc h1 { margin: 0; font-size: 15pt; letter-spacing: 0.06em; text-transform: uppercase; }
    .doc p { margin: 1mm 0 0; font-size: 9pt; color: #333; }
    .meta { display: flex; justify-content: space-between; gap: 15mm; margin-top: 6mm; }
    .meta h2 { margin: 0 0 1mm; font-size: 10pt; text-transform: uppercase; letter-spacing: 0.04em; color: #555; }
    .meta p { margin: 0; font-size: 10pt; }
    .supplier { flex: 1; }
    .order-meta { width: 58mm; }
    .order-meta div { display: flex; justify-content: space-between; gap: 3mm; margin-bottom: 1mm; }
    .order-meta span { color: #555; }
    .order-meta b { font-weight: 600; text-align: right; }
    .intro { margin: 6mm 0 3mm; }
    table { width: 100%; border-collapse: collapse; font-size: 9.5pt; }
    th, td { border: 1px solid #999; padding: 2mm 2.5mm; vertical-align: top; }
    th { background: #efefef; text-align: left; font-size: 8.5pt; text-transform: uppercase; letter-spacing: 0.04em; }
    .num { text-align: right; white-space: nowrap; }
    .mono { font-family: Consolas, "Courier New", monospace; white-space: nowrap; }
    tfoot td { font-weight: 700; background: #f7f7f7; }
    .note { margin-top: 4mm; padding: 3mm; border: 1px dashed #999; font-size: 9.5pt; }
    .sign { display: flex; justify-content: space-between; gap: 20mm; margin-top: 14mm; page-break-inside: avoid; }
    .sign > div { width: 65mm; text-align: center; }
    .sign span { display: block; font-size: 9.5pt; color: #333; }
    .sign strong { display: block; margin-top: 1mm; font-size: 10pt; min-height: 5mm; }
    .sign .line { margin-top: 18mm; border-top: 1px solid #111; padding-top: 1.5mm; font-size: 8.5pt; color: #555; }
    .foot { margin-top: 9mm; padding-top: 3mm; border-top: 1px solid #ddd; color: #777; font-size: 8pt; display: flex; justify-content: space-between; gap: 5mm; }
    @media print { body { -webkit-print-color-adjust: exact; print-color-adjust: exact; } }
  </style></head>
  <body>
    <header class="head">
      <div class="store">
        <strong>${escapeHtml(store.name || "Rizki Motor")}</strong>
        ${store.address.trim() ? `<p>${escapeHtml(store.address)}</p>` : ""}
        ${store.phone.trim() ? `<p>Telp: ${escapeHtml(store.phone)}</p>` : ""}
      </div>
      <div class="doc">
        <h1>Surat Pesanan</h1>
        <p>No. ${escapeHtml(order.number)}</p>
      </div>
    </header>

    <section class="meta">
      <div class="supplier">
        <h2>Kepada Yth.</h2>
        <p><strong>${escapeHtml(order.supplierName || "Supplier")}</strong></p>
        ${supplierAddress}
        ${supplierPhone}
      </div>
      <div class="order-meta">
        <h2>Detail Pesanan</h2>
        <div><span>Tanggal</span><b>${escapeHtml(formatDateOnly(order.orderDate))}</b></div>
        <div><span>Jumlah item</span><b>${order.items.length} jenis</b></div>
        <div><span>Status</span><b>${order.status === "RECEIVED" ? "Diterima" : order.status === "ORDERED" ? "Dipesan" : "Draft"}</b></div>
      </div>
    </section>

    <p class="intro">Dengan hormat, mohon kesediaan Bapak/Ibu untuk menyediakan dan mengirimkan barang berikut:</p>

    <table>
      <thead>
        <tr>
          <th style="width:9mm">No</th>
          <th style="width:27mm">Kode</th>
          <th>Nama Barang</th>
          <th class="num" style="width:16mm">Qty</th>
          <th class="num" style="width:30mm">Harga Estimasi</th>
          <th class="num" style="width:32mm">Subtotal</th>
        </tr>
      </thead>
      <tbody>${rows}</tbody>
      <tfoot>
        <tr>
          <td colspan="5" class="num">Total estimasi</td>
          <td class="num">${formatRupiah(order.total)}</td>
        </tr>
      </tfoot>
    </table>

    ${note}

    <div class="sign">
      <div>
        <span>Hormat kami,</span>
        <strong>${escapeHtml(store.name || "Rizki Motor")}</strong>
        <div class="line">Nama &amp; tanda tangan</div>
      </div>
      <div>
        <span>Diterima oleh,</span>
        <strong>${escapeHtml(order.supplierName || "Supplier")}</strong>
        <div class="line">Nama &amp; tanda tangan</div>
      </div>
    </div>

    <div class="foot">
      <span>Dicetak ${escapeHtml(printedAt)}</span>
      <span>Rizki Motor POS</span>
    </div>
  </body></html>`;

  const frame = document.createElement("iframe");
  frame.style.position = "fixed";
  frame.style.right = "0";
  frame.style.bottom = "0";
  frame.style.width = "0";
  frame.style.height = "0";
  frame.style.border = "0";
  document.body.appendChild(frame);
  const doc = frame.contentDocument;
  if (!doc) {
    frame.remove();
    return;
  }
  doc.open();
  doc.write(html);
  doc.close();
  window.setTimeout(() => {
    frame.contentWindow?.focus();
    frame.contentWindow?.print();
    window.setTimeout(() => frame.remove(), 800);
  }, 250);
}
