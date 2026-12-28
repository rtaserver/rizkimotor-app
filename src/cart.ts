// Aturan keranjang kasir: satu tempat untuk harga, batas stok, dan total.
//
// Sebelumnya aturan ini tersebar di dalam KasirPage dan harus cocok dengan
// validasi Rust di sales.rs. Sekarang halaman hanya menyimpan state React dan
// menampilkan pesan yang dikembalikan modul ini.
//
// Modul ini murni: tanpa React, tanpa invoke, tanpa jam sistem. Pemanggil
// menyerahkan `now` bila sebuah entri butuh kunci unik.

export type CartEntry = {
  key: string;
  productId: number | null;
  code: string;
  name: string;
  price: number;
  qty: number;
  stock: number;
  reseller: boolean;
};

/** Bentuk minimal produk yang dibutuhkan keranjang. */
export type CartProduct = {
  id: number;
  code: string;
  name: string;
  sellPrice: number;
  resellerPrice: number | null;
  stock: number;
};

/** Satu baris draft seperti yang disimpan di server. */
export type StoredItem = {
  productId: number | null;
  code: string;
  name: string;
  price: number;
  qty: number;
  stock: number;
  reseller: boolean;
};

export type Totals = {
  subtotal: number;
  discount: number;
  total: number;
};

export type AddOutcome =
  | { kind: "changed"; cart: CartEntry[] }
  | { kind: "rejected"; message: string }
  | { kind: "ignored" };

/** Tambah satu produk. Produk yang sudah ada hanya bertambah jumlahnya. */
export function addProduct(
  cart: CartEntry[],
  product: CartProduct,
  reseller: boolean,
): AddOutcome {
  if (product.stock <= 0) {
    return { kind: "rejected", message: `Stok ${product.name} habis.` };
  }
  if (reseller && product.resellerPrice == null) {
    return { kind: "ignored" };
  }
  const price = reseller ? (product.resellerPrice as number) : product.sellPrice;
  // Produk yang baru dicatat dari daftar belanja bisa belum punya harga jual.
  if (price <= 0) {
    return { kind: "rejected", message: `Harga ${product.name} belum diisi.` };
  }
  const key = `p-${product.id}`;
  const existing = cart.find((entry) => entry.key === key);

  if (!existing) {
    return {
      kind: "changed",
      cart: [
        ...cart,
        {
          key,
          productId: product.id,
          code: product.code,
          name: product.name,
          price,
          qty: 1,
          stock: product.stock,
          reseller,
        },
      ],
    };
  }
  if (existing.price !== price) {
    return {
      kind: "rejected",
      message:
        "Produk ini sudah ada di keranjang dengan harga lain. Hapus dulu untuk mengganti harga.",
    };
  }
  if (existing.qty >= product.stock) {
    return {
      kind: "rejected",
      message: `Stok ${product.name} hanya ${product.stock}.`,
    };
  }
  return {
    kind: "changed",
    cart: cart.map((entry) =>
      entry.key === key ? { ...entry, qty: entry.qty + 1 } : entry,
    ),
  };
}

/** Ubah jumlah satu baris. Baris yang turun ke nol ikut terbuang. */
export function changeQty(
  cart: CartEntry[],
  key: string,
  delta: number,
): { cart: CartEntry[]; message: string | null } {
  let message: string | null = null;
  const next = cart
    .map((entry) => {
      if (entry.key !== key) return entry;
      const qty = entry.qty + delta;
      if (qty <= 0) return { ...entry, qty: 0 };
      if (entry.productId !== null && qty > entry.stock) {
        message = `Stok ${entry.name} hanya ${entry.stock}.`;
        return entry;
      }
      return { ...entry, qty };
    })
    .filter((entry) => entry.qty > 0);
  return { cart: next, message };
}

/** Harga item manual boleh kosong; kasir mengisinya langsung di keranjang. */
export function changeManualPrice(
  cart: CartEntry[],
  key: string,
  price: number,
): CartEntry[] {
  return cart.map((entry) =>
    entry.key === key && entry.productId === null ? { ...entry, price } : entry,
  );
}

export function addManual(
  cart: CartEntry[],
  input: { name: string; price: number; qty: number },
  now: number,
): AddOutcome {
  const name = input.name.trim();
  if (!name) return { kind: "rejected", message: "Nama item wajib diisi." };
  if (input.qty <= 0) {
    return { kind: "rejected", message: "Jumlah item harus lebih dari nol." };
  }
  return {
    kind: "changed",
    cart: [
      ...cart,
      {
        key: `m-${now}`,
        productId: null,
        code: "-",
        name,
        price: input.price,
        qty: input.qty,
        stock: Number.MAX_SAFE_INTEGER,
        reseller: false,
      },
    ],
  };
}

/** Diskon selalu dijepit ke rentang 0..subtotal. */
export function totals(cart: CartEntry[], discount: string | number): Totals {
  const subtotal = cart.reduce((sum, entry) => sum + entry.price * entry.qty, 0);
  const wanted = Number(discount) || 0;
  const applied = Math.min(Math.max(wanted, 0), subtotal);
  return { subtotal, discount: applied, total: subtotal - applied };
}

export function unpricedManualCount(cart: CartEntry[]): number {
  return cart.filter((entry) => entry.productId === null && entry.price <= 0)
    .length;
}

export type RestoredCart = {
  cart: CartEntry[];
  missing: string[];
  lowStock: string[];
  repriced: boolean;
};

/**
 * Susun ulang keranjang dari draft, memakai harga dan stok terbaru.
 *
 * Baris yang produknya sudah tidak ada tetap dibawa (stok 0) supaya kasir
 * melihat apa yang hilang, bukan mendapati keranjang yang diam-diam menyusut.
 */
export function restoreDraft(
  items: StoredItem[],
  latest: CartProduct[],
  now: number,
): RestoredCart {
  const missing: string[] = [];
  const lowStock: string[] = [];
  let repriced = false;

  const cart = items.map((item, index) => {
    if (item.productId === null) {
      return {
        ...item,
        key: `m-${now}-${index}`,
        stock: Number.MAX_SAFE_INTEGER,
      };
    }
    const product = latest.find((entry) => entry.id === item.productId);
    if (!product) {
      missing.push(item.name);
      return { ...item, key: `p-${item.productId}`, stock: 0 };
    }
    const useReseller = item.reseller && product.resellerPrice !== null;
    const price = useReseller ? (product.resellerPrice as number) : product.sellPrice;
    if (price !== item.price || useReseller !== item.reseller) repriced = true;
    if (product.stock < item.qty) lowStock.push(product.name);
    return {
      ...item,
      key: `p-${product.id}`,
      code: product.code,
      name: product.name,
      price,
      stock: product.stock,
      reseller: useReseller,
    };
  });

  return { cart, missing, lowStock, repriced };
}

export function draftTitle(entries: CartEntry[]): string {
  const first = entries[0]?.name ?? "Draft transaksi";
  const base = first.length > 60 ? `${first.slice(0, 60)}…` : first;
  const extra = entries.length - 1;
  return extra > 0 ? `${base} +${extra} item` : base;
}

export function draftItems(entries: CartEntry[]): StoredItem[] {
  return entries.map((entry) => ({
    productId: entry.productId,
    code: entry.code,
    name: entry.name,
    price: entry.price,
    qty: entry.qty,
    stock: entry.stock,
    reseller: entry.reseller,
  }));
}

export type CheckoutItem =
  | { productId: number; qty: number; price: number }
  | { name: string; code: string; qty: number; price: number };

export function checkoutItems(cart: CartEntry[]): CheckoutItem[] {
  return cart.map((entry) =>
    entry.productId !== null
      ? { productId: entry.productId, qty: entry.qty, price: entry.price }
      : {
          name: entry.name,
          code: entry.code,
          qty: entry.qty,
          price: entry.price,
        },
  );
}