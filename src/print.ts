import { code128Modules } from "./barcode";
import { escapeHtml, printHiddenFrame } from "./html";
import { formatRupiahPlain } from "./format";
import { priceCodeOrDash } from "./priceCode";

export type BarcodeLabel = {
  name: string;
  code: string;
  price?: number;
  normalPrice?: number;
  resellerPrice?: number | null;
  showPrice?: boolean;
  showPriceCode?: boolean;
};

const barcodeMarkup = (value: string, height = 46) => {
  const { bars, modules } = code128Modules(value);
  const totalHeight = height + 12;
  const rects = bars
    .map((bar) => `<rect x="${bar.x}" y="0" width="${bar.width}" height="${height}" fill="#000"/>`)
    .join("");
  return `<svg viewBox="0 0 ${modules} ${totalHeight}" preserveAspectRatio="none" role="img" aria-label="${escapeHtml(value)}">${rects}<text x="${modules / 2}" y="${height + 9}" text-anchor="middle" font-family="monospace" font-size="8" fill="#000">${escapeHtml(value)}</text></svg>`;
};

export function printBarcodeLabels(labels: BarcodeLabel[]) {
  const cards = labels
    .map((label) => {
      const showPrice = label.showPrice ?? true;
      const showCode = label.showPriceCode ?? true;
      const normalCode = priceCodeOrDash(label.normalPrice ?? label.price);
      const resellerCode = priceCodeOrDash(label.resellerPrice);
      const priceLine =
        showPrice && label.price != null
          ? `<div class="price">${formatRupiahPlain(label.price)}</div>`
          : "";
      const codeLine = showCode
        ? `<div class="codes">
          <span>Normal <b>${escapeHtml(normalCode)}</b></span>
          <span>Reseller <b>${escapeHtml(resellerCode)}</b></span>
        </div>`
        : "";
      return `
      <div class="label">
        <div class="name">${escapeHtml(label.name)}</div>
        ${barcodeMarkup(label.code)}
        <div class="meta">
          <span>${escapeHtml(label.code)}</span>
        </div>
        ${priceLine}
        ${codeLine}
      </div>`;
    })
    .join("");

  const html = `<!doctype html>
  <html lang="id"><head><meta charset="utf-8"><title>Cetak Barcode</title>
  <style>
    @page { margin: 8mm; }
    * { box-sizing: border-box; }
    body { margin: 0; font-family: "Segoe UI", Arial, sans-serif; color: #000; }
    .sheet { display: grid; grid-template-columns: repeat(auto-fill, minmax(48mm, 1fr)); gap: 4mm; }
    .label { border: 1px solid #999; border-radius: 2mm; padding: 2mm; text-align: center; break-inside: avoid; }
    .name { font-size: 8pt; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; margin-bottom: 1mm; }
    svg { width: 100%; height: 13mm; display: block; }
    .price { font-size: 10pt; font-weight: 700; margin-top: 0.8mm; }
    .meta { display: flex; justify-content: space-between; font-size: 7pt; font-family: monospace; margin-top: 1mm; }
    .codes { display: flex; justify-content: space-between; gap: 2mm; font-size: 6.4pt; font-family: monospace; margin-top: 0.8mm; border-top: 0.2mm dashed #999; padding-top: 0.7mm; }
    .codes b { font-size: 7.2pt; letter-spacing: 0.4pt; }
  </style></head><body><div class="sheet">${cards}</div></body></html>`;

  printHiddenFrame(html);
}