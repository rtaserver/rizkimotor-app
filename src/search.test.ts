import { describe, expect, it } from "vitest";
import { matchesSearch, productSearchScore, searchTokens } from "./search";

const spool = {
  name: "Spool Assy - Verza 150 / Megapro New FI 2014",
  secondName: "Stator Assy - Verza 150 / Megapro New FI",
  code: "SPR-101",
  categoryName: "Kelistrikan",
  parentCategoryName: "Sparepart",
};

const roller = {
  name: "Roller Set - Vario 125 / 150 / Genio",
  secondName: "",
  code: "SPR-102",
  categoryName: "Transmisi",
  parentCategoryName: "Sparepart",
};

describe("pencarian produk", () => {
  it("memecah kata kunci dan mengabaikan tanda baca", () => {
    expect(searchTokens("Spool Assy - Verza 150 / Megapro")).toEqual([
      "spool",
      "assy",
      "verza",
      "150",
      "megapro",
    ]);
    expect(searchTokens("  ")).toEqual([]);
  });

  it("menemukan kata yang tidak berurutan pada nama dan nama kedua", () => {
    expect(matchesSearch(spool, "spool verza")).toBe(true);
    expect(matchesSearch(spool, "verza spool")).toBe(true);
    expect(matchesSearch(spool, "assy megapro 2014")).toBe(true);
    expect(matchesSearch(spool, "stator new fi")).toBe(true);
  });

  it("memaafkan salah ketik yang wajar", () => {
    expect(matchesSearch(spool, "starter spool megapro")).toBe(true);
    expect(matchesSearch(roller, "roler vario 150")).toBe(true);
    expect(matchesSearch(roller, "roller vario 150")).toBe(true);
  });

  it("tidak mencocokkan kata yang tidak berhubungan", () => {
    expect(matchesSearch(spool, "kampas rem")).toBe(false);
    expect(matchesSearch(spool, "spool genio")).toBe(false);
    expect(matchesSearch(roller, "roler vario 125")).toBe(true);
    expect(matchesSearch(roller, "roler genio")).toBe(true);
  });

  it("angka tidak dikira-kira", () => {
    expect(matchesSearch(roller, "vario 1500")).toBe(false);
    expect(matchesSearch(roller, "vario 15")).toBe(true);
  });

  it("mengutamakan nama utama di atas nama kedua dan deskripsi", () => {
    const utama = productSearchScore({ name: "Kampas Rem", secondName: "" }, "kampas")!;
    const kedua = productSearchScore({ name: "Kampas Rem", secondName: "Kampas belakang" }, "belakang")!;
    const deskripsi = productSearchScore({ name: "Kampas Rem", description: "Cocok untuk belakang" }, "belakang")!;
    expect(utama).toBeLessThan(kedua);
    expect(kedua).toBeLessThan(deskripsi);
  });

  it("mencocokkan awalan dan kode produk", () => {
    expect(matchesSearch(spool, "spoo")).toBe(true);
    expect(matchesSearch(spool, "spr-101")).toBe(true);
    expect(matchesSearch(spool, "kelistrikan")).toBe(true);
    expect(productSearchScore(spool, "")).toBe(0);
  });

  it("tidak mengira-ngira kata pendek", () => {
    expect(matchesSearch({ name: "Olo" }, "oli")).toBe(false);
  });
});
