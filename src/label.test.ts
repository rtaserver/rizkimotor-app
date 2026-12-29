import { describe, expect, it } from "vitest";
import { MODULES } from "./auth";
import {
  LABEL_COPIES_MAX,
  LABEL_SIZES,
  labelColumns,
  labelInputError,
  labelLineChars,
  labelLines,
} from "./label";

describe("tata letak label thermal", () => {
  it("memakai lebar kolom kertas 58 dan 80 mm", () => {
    expect(labelColumns(58)).toBe(32);
    expect(labelColumns(80)).toBe(48);
  });

  it("membagi kolom sesuai kelipatan ukuran huruf", () => {
    expect(labelLineChars(58, 2)).toBe(16);
    expect(labelLineChars(58, 3)).toBe(10);
    expect(labelLineChars(58, 4)).toBe(8);
    expect(labelLineChars(80, 4)).toBe(12);
  });

  it("menyediakan ukuran 2x, 3x, dan 4x", () => {
    expect(LABEL_SIZES.map((size) => size.multiplier)).toEqual([2, 3, 4]);
  });

  it("teks pendek tetap satu baris", () => {
    expect(labelLines("Supra X", 8)).toEqual(["Supra X"]);
  });

  it("memecah teks per kata agar muat satu baris", () => {
    expect(labelLines("Kampas Rem Depan", 10)).toEqual(["Kampas Rem", "Depan"]);
  });

  it("memecah kata yang lebih panjang dari satu baris", () => {
    expect(labelLines("SUPRAX123456", 4)).toEqual(["SUPR", "AX12", "3456"]);
  });

  it("mempertahankan baris eksplisit dan melewati baris kosong", () => {
    expect(labelLines("Supra X\n\n  Beat  ", 8)).toEqual(["Supra X", "Beat"]);
  });

  it("memvalidasi teks dan jumlah salinan sebelum mencetak", () => {
    expect(labelInputError("   ", 1)).toBe("Teks label wajib diisi.");
    expect(labelInputError("Supra X", 0)).toBe(
      `Jumlah salinan harus 1 sampai ${LABEL_COPIES_MAX}.`,
    );
    expect(labelInputError("Supra X", 100)).toBe(
      `Jumlah salinan harus 1 sampai ${LABEL_COPIES_MAX}.`,
    );
    expect(labelInputError("Supra X", 1)).toBeNull();
  });
});

describe("menu cetak label", () => {
  it("terdaftar sebagai modul Cetak Label di grup Katalog", () => {
    const menu = MODULES.find((item) => item.key === "label");
    expect(menu).toEqual({ key: "label", label: "Cetak Label", icon: "label" });
  });
});
