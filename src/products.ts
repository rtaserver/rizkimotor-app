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
  costPrice: number;
  sellPrice: number;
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
  adjustStock: (id: number, delta: number, note: string) =>
    invoke<Product>("adjust_stock", { id, delta, note }),
  listStockMovements: (productId: number) =>
    invoke<StockMovement[]>("list_stock_movements", { productId }),
};

// Format angka dipusatkan di ./format.ts (re-export untuk kenyamanan).
export { formatNumber, formatRupiah } from "./format";

/// Cocok untuk filter pencarian client-side: bandingkan query sudah lower-case
/// dengan beberapa field sekaligus, aman terhadap nilai null.
export const matchesQuery = (query: string, ...fields: Array<string | null | undefined>) =>
  fields.some((field) => (field ?? "").toLowerCase().includes(query));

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