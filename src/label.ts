import { invoke } from "@tauri-apps/api/core";

export type LabelSizeKey = "sedang" | "besar" | "sangat-besar";

export type LabelSize = {
  key: LabelSizeKey;
  label: string;
  multiplier: number;
};

export const LABEL_SIZES: LabelSize[] = [
  { key: "sedang", label: "Sedang", multiplier: 2 },
  { key: "besar", label: "Besar", multiplier: 3 },
  { key: "sangat-besar", label: "Sangat Besar", multiplier: 4 },
];

export const LABEL_COPIES_MAX = 99;

/// Lebar kolom printer thermal: 32 untuk kertas 58 mm, 48 untuk 80 mm.
/// Harus sama dengan `char_width` di `src-tauri/src/printer.rs`.
export const labelColumns = (paperWidth: number) => (paperWidth >= 80 ? 48 : 32);

/// Jumlah karakter per baris setelah teks diperbesar.
export const labelLineChars = (paperWidth: number, multiplier: number) =>
  Math.max(1, Math.floor(labelColumns(paperWidth) / Math.max(1, multiplier)));

/// Memecah teks label menjadi baris yang muat, sama dengan `label_lines`
/// di `src-tauri/src/printer.rs`.
export function labelLines(text: string, columns: number): string[] {
  const limit = Math.max(1, columns);
  const lines: string[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const words = raw.trim().split(/\s+/).filter(Boolean);
    if (words.length === 0) continue;
    let current = "";
    const startWithWord = (word: string) => {
      let rest = word;
      while (Array.from(rest).length > limit) {
        const chars = Array.from(rest);
        lines.push(chars.slice(0, limit).join(""));
        rest = chars.slice(limit).join("");
      }
      current = rest;
    };
    for (const word of words) {
      if (!current) {
        startWithWord(word);
        continue;
      }
      if (Array.from(current).length + 1 + Array.from(word).length <= limit) {
        current = `${current} ${word}`;
        continue;
      }
      lines.push(current);
      startWithWord(word);
    }
    if (current) lines.push(current);
  }
  return lines;
}

/// Pesan galat masukan label, atau null bila valid. Sama dengan validasi di
/// `render_label`.
export function labelInputError(text: string, copies: number): string | null {
  if (!text.trim()) return "Teks label wajib diisi.";
  if (!Number.isInteger(copies) || copies < 1 || copies > LABEL_COPIES_MAX) {
    return `Jumlah salinan harus 1 sampai ${LABEL_COPIES_MAX}.`;
  }
  return null;
}

export const labelApi = {
  print: (text: string, copies: number, size: number) =>
    invoke<string>("print_label", { text, copies, size }),
};
