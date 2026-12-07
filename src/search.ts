// Pencarian produk: setiap kata pada kata kunci harus cocok dengan salah satu
// kata pada nama, nama kedua, kode, kategori, atau deskripsi. Cocok berarti sama
// ("spool" = "spool"), berawalan ("spoo" → "spool"), atau mirip karena salah
// ketik ("roler" → "roller", "starter" → "stator"). Dengan begitu
// "spool verza" dan "starter spool megapro" tetap menemukan
// "Spool Assy - Verza 150 / Megapro New FI 2014" walau katanya tidak berurutan,
// dan "roler vario 150" menemukan "Roller Set - Vario 125 / 150 / Genio".
// Aturan yang sama dipakai `src-tauri/src/search.rs` untuk pencarian di backend.

export type SearchableProduct = {
  name: string;
  secondName?: string | null;
  code?: string | null;
  categoryName?: string | null;
  parentCategoryName?: string | null;
  description?: string | null;
};

/// Huruf kecil tanpa tanda baca, jadi "Spool Assy - Verza 150" menjadi
/// "spool assy verza 150".
const fold = (value: string) =>
  value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();

export const normalizeSearch = (value: string) =>
  fold(value).replace(/[^a-z0-9]+/g, " ").trim();

export const searchTokens = (value: string) => normalizeSearch(value).split(" ").filter(Boolean);

/// Jarak salah ketik yang masih diterima. Angka tidak pernah dikira-kira supaya
/// "150" tidak ikut menemukan "125" atau "1500".
const fuzzyLimit = (token: string) => {
  if (/^[0-9]+$/.test(token)) return 0;
  if (token.length >= 7) return 2;
  if (token.length >= 4) return 1;
  return 0;
};

/// Levenshtein dengan batas: berhenti begitu jaraknya jelas melebihi `limit`.
const editDistance = (a: string, b: string, limit: number) => {
  if (Math.abs(a.length - b.length) > limit) return limit + 1;
  let previous = Array.from({ length: b.length + 1 }, (_, index) => index);
  for (let i = 1; i <= a.length; i += 1) {
    const current = [i];
    let best = i;
    for (let j = 1; j <= b.length; j += 1) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      const value = Math.min(previous[j] + 1, current[j - 1] + 1, previous[j - 1] + cost);
      current.push(value);
      if (value < best) best = value;
    }
    if (best > limit) return limit + 1;
    previous = current;
  }
  return previous[b.length];
};

/// Skor satu kata kunci terhadap satu kata; makin kecil makin dekat.
const wordScore = (token: string, word: string, fuzzy: boolean): number | null => {
  if (word === token) return 0;
  if (word.startsWith(token)) return 1;
  // Kata kunci yang lebih panjang dari katanya (mis. "starters" → "starter").
  if (!/^[0-9]+$/.test(token) && word.length >= 4 && token.startsWith(word)) return 1.4;
  if (token.length >= 4 && word.includes(token)) return 2;
  if (!fuzzy) return null;
  const limit = fuzzyLimit(token);
  if (limit === 0) return null;
  const distance = editDistance(token, word, limit);
  return distance <= limit ? 3 + distance : null;
};

/// Kolom yang dicari beserta bobotnya (makin kecil makin diutamakan) dan
/// apakah kolom itu boleh dicocokkan secara mirip. Deskripsi terlalu panjang
/// untuk pencocokan mirip, jadi hanya sama/berawalan.
const FIELDS: [keyof SearchableProduct, number, boolean][] = [
  ["name", 0, true],
  ["secondName", 1.5, true],
  ["code", 2.5, true],
  ["categoryName", 3, true],
  ["parentCategoryName", 3.5, true],
  ["description", 4, false],
];

const wordCache = new WeakMap<object, Map<keyof SearchableProduct, string[]>>();

const fieldWords = (product: SearchableProduct, field: keyof SearchableProduct) => {
  let fields = wordCache.get(product);
  if (!fields) {
    fields = new Map();
    wordCache.set(product, fields);
  }
  let words = fields.get(field);
  if (!words) {
    const value = product[field];
    words = normalizeSearch(typeof value === "string" ? value : "").split(" ").filter(Boolean);
    fields.set(field, words);
  }
  return words;
};

/// Skor kecocokan produk (makin kecil makin cocok) atau `null` bila ada kata
/// kunci yang tidak ditemukan. Kata kunci kosong selalu cocok.
export function productSearchScore(product: SearchableProduct, query: string): number | null {
  const tokens = searchTokens(query);
  if (tokens.length === 0) return 0;
  let total = 0;
  for (const token of tokens) {
    let best: number | null = null;
    for (const [field, weight, fuzzy] of FIELDS) {
      for (const word of fieldWords(product, field)) {
        const score = wordScore(token, word, fuzzy);
        if (score === null) continue;
        const weighted = score + weight;
        if (best === null || weighted < best) best = weighted;
      }
    }
    if (best === null) return null;
    total += best;
  }
  return total;
}

export const matchesSearch = (product: SearchableProduct, query: string) =>
  productSearchScore(product, query) !== null;