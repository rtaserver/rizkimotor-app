import { describe, expect, it } from "vitest";
import {
  addManual,
  addProduct,
  dedupeLines,
  lineQty,
  resolveLines,
  suggestedQty,
  type DraftLine,
} from "./purchaseDraft";
import type { Product } from "./products";

const product = (over: Partial<Product> = {}): Product => ({
  id: 1,
  code: "RM-0001",
  name: "Kampas Rem",
  secondName: "",
  categoryId: null,
  categoryName: null,
  parentCategoryName: null,
  description: "",
  image: "",
  costPrice: 25000,
  sellPrice: 35000,
  resellerPrice: null,
  stock: 2,
  minStock: 5,
  active: true,
  ...over,
});

const manualLine = (name: string, qty: string): DraftLine => ({
  key: `m-${name}`,
  productId: null,
  code: "",
  name,
  qty,
  costPrice: 10000,
  stock: null,
  minStock: null,
});

describe("addProduct", () => {
  it("menambah baris baru sebanyak kekurangan stok", () => {
    const outcome = addProduct([], product());
    expect(outcome.result).toBe("added");
    expect(outcome.qty).toBe(3);
    expect(outcome.lines).toHaveLength(1);
    expect(outcome.lines[0]).toMatchObject({ productId: 1, name: "Kampas Rem", qty: "3", costPrice: 25000 });
  });

  it("menggabungkan produk yang sudah ada, bukan menambah baris kedua", () => {
    const first = addProduct([], product()).lines;
    const second = addProduct(first, product());
    expect(second.result).toBe("merged");
    expect(second.lines).toHaveLength(1);
    expect(second.qty).toBe(6);
    expect(second.converted).toBe(false);
  });

  it("mengubah baris manual bernama sama menjadi baris produk", () => {
    const outcome = addProduct([manualLine("kampas  rem", "4")], product());
    expect(outcome.result).toBe("merged");
    expect(outcome.converted).toBe(true);
    expect(outcome.qty).toBe(7);
    expect(outcome.lines[0].productId).toBe(1);
    expect(outcome.lines[0].code).toBe("RM-0001");
  });

  it("memakai jumlah minimal satu saat stok di atas batas", () => {
    expect(suggestedQty(product({ stock: 9, minStock: 5 }))).toBe(1);
  });
});

describe("addManual", () => {
  it("menambah barang manual tanpa produk", () => {
    const outcome = addManual([], { name: "  Oli Mesin  ", qty: 2, costPrice: 45000 }, []);
    expect(outcome.result).toBe("added");
    expect(outcome.matched).toBeNull();
    expect(outcome.lines[0]).toMatchObject({ productId: null, name: "Oli Mesin", qty: "2", costPrice: 45000 });
  });

  it("menggabungkan nama yang sama tanpa peduli huruf dan spasi", () => {
    const lines = [manualLine("Oli Mesin", "2")];
    const outcome = addManual(lines, { name: "oli   mesin", qty: 3, costPrice: 0 }, []);
    expect(outcome.result).toBe("merged");
    expect(outcome.lines).toHaveLength(1);
    expect(lineQty(outcome.lines[0])).toBe(5);
  });

  it("memakai produk katalog bila namanya sama", () => {
    const outcome = addManual([], { name: "kampas rem", qty: 2, costPrice: 0 }, [product()]);
    expect(outcome.matched?.id).toBe(1);
    expect(outcome.lines[0].productId).toBe(1);
    expect(outcome.lines[0].costPrice).toBe(25000);
    expect(outcome.qty).toBe(2);
  });

  it("menggabung ke baris produk yang sudah ada dan memakai harga isian", () => {
    const lines = addProduct([], product()).lines;
    const outcome = addManual(lines, { name: "Kampas Rem", qty: 1, costPrice: 26000 }, [product()]);
    expect(outcome.result).toBe("merged");
    expect(outcome.converted).toBe(false);
    expect(outcome.lines).toHaveLength(1);
    expect(outcome.qty).toBe(4);
    expect(outcome.lines[0].costPrice).toBe(26000);
  });

  it("mencocokkan kode produk yang diketik sebagai nama", () => {
    const outcome = addManual([], { name: "RM-0001", qty: 1, costPrice: 0 }, [product()]);
    expect(outcome.matched?.id).toBe(1);
  });
});

describe("resolveLines", () => {
  it("mengubah baris manual menjadi produk katalog yang namanya sama", () => {
    const [line] = resolveLines([manualLine("kampas rem", "2")], [product()]);
    expect(line.productId).toBe(1);
    expect(line.key).toBe("m-kampas rem");
    expect(line.costPrice).toBe(10000);
    expect(line.stock).toBe(2);
  });

  it("menggabungkan baris manual dan baris produk yang menunjuk barang sama", () => {
    const productLine = addProduct([], product()).lines[0];
    const resolved = resolveLines([manualLine("Kampas Rem", "2"), productLine], [product()]);
    expect(resolved).toHaveLength(1);
    expect(lineQty(resolved[0])).toBe(5);
  });

  it("membiarkan nama yang tidak ada di katalog sebagai barang manual", () => {
    const [line] = resolveLines([manualLine("Oli Mesin", "1")], [product()]);
    expect(line.productId).toBeNull();
    expect(line.name).toBe("Oli Mesin");
  });
});

describe("dedupeLines", () => {
  it("menggabungkan baris kembar dari data lama", () => {
    const lines: DraftLine[] = [
      { ...manualLine("Kampas Rem", "2"), key: "a" },
      { ...manualLine("kampas rem", "3"), key: "b" },
      { ...manualLine("Oli Mesin", "1"), key: "c" },
    ];
    const cleaned = dedupeLines(lines);
    expect(cleaned).toHaveLength(2);
    expect(cleaned[0].qty).toBe("5");
    expect(cleaned[0].key).toBe("a");
  });

  it("membiarkan daftar tanpa kembar apa adanya", () => {
    const lines = [manualLine("Oli Mesin", "1"), manualLine("Busi", "2")];
    expect(dedupeLines(lines).map((line) => line.name)).toEqual(["Oli Mesin", "Busi"]);
  });
});