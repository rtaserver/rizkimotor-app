import type { Product } from "./products";

export type DraftLine = {
  key: string;
  productId: number | null;
  code: string;
  name: string;
  qty: string;
  costPrice: number;
  stock: number | null;
  minStock: number | null;
};

export const lineKey = () => `line-${Date.now()}-${Math.random().toString(36).slice(2)}`;

/// Nama dibandingkan tanpa beda huruf besar-kecil, spasi ganda, atau spasi tepi.
export function normalizeName(name: string): string {
  return name.trim().replace(/\s+/g, " ").toLowerCase();
}

export function lineQty(line: DraftLine): number {
  return Number(line.qty.replace(/\D/g, "")) || 0;
}

export function lineTotal(line: DraftLine): number {
  return lineQty(line) * line.costPrice;
}

export function suggestedQty(product: Product): number {
  return Math.max(1, product.minStock - product.stock);
}

const lineFromProduct = (product: Product, qty: number, costPrice?: number): DraftLine => ({
  key: lineKey(),
  productId: product.id,
  code: product.code,
  name: product.name,
  qty: String(qty),
  costPrice: costPrice ?? product.costPrice,
  stock: product.stock,
  minStock: product.minStock,
});

export type AddOutcome = {
  lines: DraftLine[];
  /// `merged` berarti barang sudah ada di daftar dan jumlahnya ditambah.
  result: "added" | "merged";
  /// Jumlah akhir baris yang disentuh.
  qty: number;
  /// Baris manual yang diubah menjadi baris produk katalog.
  converted: boolean;
};

/// Menambah produk katalog. Baris dengan produk yang sama digabung, termasuk
/// baris manual yang namanya sama dengan produk itu, supaya tidak ada dobel.
export function addProduct(lines: DraftLine[], product: Product): AddOutcome {
  const name = normalizeName(product.name);
  const index = lines.findIndex(
    (line) =>
      line.productId === product.id ||
      (line.productId === null && name !== "" && normalizeName(line.name) === name),
  );
  if (index === -1) {
    const qty = suggestedQty(product);
    return { lines: [...lines, lineFromProduct(product, qty)], result: "added", qty, converted: false };
  }
  const qty = lineQty(lines[index]) + suggestedQty(product);
  const next = lines.map((line, at) =>
    at === index
      ? { ...lineFromProduct(product, qty), key: line.key }
      : line,
  );
  return { lines: next, result: "merged", qty, converted: lines[index].productId === null };
}

export type ManualInput = { name: string; qty: number; costPrice: number };

export type ManualOutcome = AddOutcome & {
  /// Produk katalog yang dipakai karena namanya sama dengan isian.
  matched: Product | null;
};

/// Menambah barang manual. Nama yang sama dengan produk katalog memakai produk
/// itu, dan nama yang sudah ada di daftar menambah jumlah baris yang ada.
export function addManual(lines: DraftLine[], input: ManualInput, products: Product[]): ManualOutcome {
  const name = input.name.trim().replace(/\s+/g, " ");
  const key = normalizeName(name);
  const matched =
    products.find((product) => normalizeName(product.name) === key) ??
    products.find((product) => product.code.toLowerCase() === key) ??
    null;

  if (matched) {
    const index = lines.findIndex(
      (line) => line.productId === matched.id || (line.productId === null && normalizeName(line.name) === key),
    );
    const costPrice = input.costPrice > 0 ? input.costPrice : matched.costPrice;
    if (index === -1) {
      return {
        lines: [...lines, lineFromProduct(matched, input.qty, costPrice)],
        result: "added",
        qty: input.qty,
        converted: false,
        matched,
      };
    }
    const qty = lineQty(lines[index]) + input.qty;
    const next = lines.map((line, at) =>
      at === index ? { ...lineFromProduct(matched, qty, costPrice), key: line.key } : line,
    );
    return { lines: next, result: "merged", qty, converted: lines[index].productId === null, matched };
  }

  const index = lines.findIndex((line) => line.productId === null && normalizeName(line.name) === key);
  if (index === -1) {
    const line: DraftLine = {
      key: lineKey(),
      productId: null,
      code: "",
      name,
      qty: String(input.qty),
      costPrice: input.costPrice,
      stock: null,
      minStock: null,
    };
    return { lines: [...lines, line], result: "added", qty: input.qty, converted: false, matched: null };
  }
  const qty = lineQty(lines[index]) + input.qty;
  const next = lines.map((line, at) =>
    at === index ? { ...line, qty: String(qty), costPrice: input.costPrice || line.costPrice } : line,
  );
  return { lines: next, result: "merged", qty, converted: false, matched: null };
}

/// Baris manual yang namanya kini ada di katalog diubah menjadi baris produk,
/// lalu seluruh baris kembar digabung. Dipakai saat membuka daftar lama.
export function resolveLines(lines: DraftLine[], products: Product[]): DraftLine[] {
  const resolved = lines.map((line) => {
    if (line.productId !== null) return line;
    const key = normalizeName(line.name);
    const product = products.find((row) => normalizeName(row.name) === key);
    if (!product) return line;
    const costPrice = line.costPrice > 0 ? line.costPrice : product.costPrice;
    return { ...lineFromProduct(product, lineQty(line), costPrice), key: line.key };
  });
  return dedupeLines(resolved);
}

/// Membuang baris kembar yang berasal dari data lama: produk sama, atau nama
/// manual yang sama. Jumlahnya dijumlahkan, bukan dipilih salah satu.
export function dedupeLines(lines: DraftLine[]): DraftLine[] {
  const order: string[] = [];
  const byKey = new Map<string, DraftLine>();
  for (const line of lines) {
    const key = line.productId !== null ? `p:${line.productId}` : `m:${normalizeName(line.name)}`;
    const found = byKey.get(key);
    if (!found) {
      byKey.set(key, line);
      order.push(key);
      continue;
    }
    byKey.set(key, { ...found, qty: String(lineQty(found) + lineQty(line)) });
  }
  return order.map((key) => byKey.get(key)!);
}