import { isTauri } from "@tauri-apps/api/core";
import { downloadDir } from "@tauri-apps/api/path";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import type { ReceiptBlock } from "./receiptBlocks";
import { renderReceiptPng } from "./receiptPng";

/** Membersihkan nomor invoice agar aman dipakai sebagai nama berkas. */
export function receiptFileName(invoice: string, prefix = "Struk"): string {
  const safe = invoice.replace(/[^A-Za-z0-9._-]+/g, "-").replace(/^-+|-+$/g, "");
  return `${prefix}-${safe || "struk"}.png`;
}

function dataUrlBytes(dataUrl: string): Uint8Array {
  const base64 = dataUrl.slice(dataUrl.indexOf(",") + 1);
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function downloadInBrowser(dataUrl: string, fileName: string) {
  const link = document.createElement("a");
  link.href = dataUrl;
  link.download = fileName;
  document.body.append(link);
  link.click();
  link.remove();
}

/**
 * Menyimpan struk sebagai gambar PNG lewat dialog simpan bawaan sistem.
 * Mengembalikan null jika pengguna membatalkan dialog.
 */
export async function saveReceiptPng(blocks: ReceiptBlock[], fileName: string): Promise<string | null> {
  const dataUrl = renderReceiptPng(blocks);

  // Pratinjau web tidak punya dialog Tauri; unduh langsung lewat peramban.
  if (!isTauri()) {
    downloadInBrowser(dataUrl, fileName);
    return fileName;
  }

  let defaultPath = fileName;
  try {
    const folder = await downloadDir();
    if (folder) defaultPath = `${folder.replace(/[\\/]+$/, "")}/${fileName}`;
  } catch {
    // Folder unduhan tidak tersedia; dialog tetap memakai nama berkas di atas.
  }

  let path: string | null;
  try {
    path = await save({
      title: "Simpan struk sebagai gambar",
      defaultPath,
      filters: [{ name: "Gambar PNG", extensions: ["png"] }],
    });
  } catch (err) {
    // Tombol kembali di Android menutup dialog dengan galat; itu bukan kegagalan.
    if (/cancel/i.test(String(err))) return null;
    throw err;
  }

  if (!path) return null;
  await writeFile(path, dataUrlBytes(dataUrl));
  return path;
}
