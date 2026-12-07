import { invoke } from "@tauri-apps/api/core";

export type Category = { id: number; name: string; parentId: number | null };

export type CategoryRow = {
  id: number;
  name: string;
  parentId: number | null;
  productCount: number;
};

export type Product = {
  id: number;
  code: string;
  name: string;
  secondName: string;
  categoryId: number | null;
  categoryName: string | null;
  parentCategoryName: string | null;
  description: string;
  image: string;
  costPrice: number;
  sellPrice: number;
  resellerPrice: number | null;
  stock: number;
  minStock: number;
  active: boolean;
};

export type ProductInput = {
  code: string;
  name: string;
  secondName: string;
  description: string;
  image: string;
  categoryId: number | null;
  /// Kosong berarti "isi nanti" saat membuat produk, atau "pertahankan yang
  /// lama" saat mengubah produk.
  costPrice: number | null;
  sellPrice: number | null;
  resellerPrice: number | null;
  stock: number;
  minStock: number;
  active: boolean;
};

export type StockMovement = {
  id: number;
  change: number;
  stockAfter: number;
  note: string;
  userName: string;
  createdAt: string;
};

export const productsApi = {
  listCategories: () => invoke<Category[]>("list_categories"),
  listCategoryRows: () => invoke<CategoryRow[]>("list_categories_with_counts"),
  createCategory: (name: string, parentId: number | null = null) =>
    invoke<Category>("create_category", { name, parentId }),
  updateCategory: (id: number, name: string, parentId: number | null = null) =>
    invoke<Category>("update_category", { id, name, parentId }),
  deleteCategory: (id: number) => invoke<void>("delete_category", { id }),
  listProducts: (search = "") => invoke<Product[]>("list_products", { search }),
  createProduct: (input: ProductInput) => invoke<Product>("create_product", { input }),
  updateProduct: (id: number, input: ProductInput) =>
    invoke<Product>("update_product", { id, input }),
  deleteProduct: (id: number) => invoke<void>("delete_product", { id }),
  /// Menjadikan barang manual di daftar belanja sebagai produk baru.
  createFromPurchase: (purchaseId: number, lineIds: number[] = []) =>
    invoke<Product[]>("create_products_from_purchase", { input: { purchaseId, lineIds } }),
  adjustStock: (id: number, delta: number, note: string) =>
    invoke<Product>("adjust_stock", { id, delta, note }),
  listStockMovements: (productId: number) =>
    invoke<StockMovement[]>("list_stock_movements", { productId }),
};

const rupiah = new Intl.NumberFormat("id-ID", {
  style: "currency",
  currency: "IDR",
  maximumFractionDigits: 0,
});

export const formatRupiah = (value: number) => rupiah.format(value);

export const formatNumber = (value: number) => new Intl.NumberFormat("id-ID").format(value);

/// Harga yang belum diisi: produk baru boleh dicatat dari daftar belanja dan
/// dilengkapi lewat Edit Produk.
export const priceFilled = (value: number | null | undefined) => (value ?? 0) > 0;

/// Label kategori lengkap, mis. "Sparepart › Rem".
export const categoryLabel = (name: string, parentName: string | null) =>
  parentName ? `${parentName} › ${name}` : name;

export type StockLevel = "habis" | "menipis" | "aman";

export const stockLevel = (p: { stock: number; minStock: number }): StockLevel => {
  if (p.stock <= 0) return "habis";
  if (p.stock <= p.minStock) return "menipis";
  return "aman";
};

export const productCategoryPath = (p: Product) =>
  p.categoryName ? categoryLabel(p.categoryName, p.parentCategoryName) : "Tanpa kategori";