/// Utilitas HTML bersama untuk modul pencetakan (barcode, nota, laporan, PO).

/// Escaping minimum untuk menyisipkan teks ke dalam HTML cetak.
export const escapeHtml = (value: string) =>
  value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");

/// Buka jendela cetak tersembunyi berisi `html`, lalu bersihkan setelahnya.
/// Dipakai printBarcodeLabels, cetak nota utang, laporan, dan surat pesanan.
export function printHiddenFrame(html: string, errorMessage = "Dialog cetak tidak dapat dibuka.") {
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
    throw new Error(errorMessage);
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
