import { describe, expect, it, vi } from "vitest";
import { buildSalesCsv, type ReportRow, type SalesReport } from "./reports";
import type { PaymentMethod } from "./sales";

// reports.ts memuat modul Tauri untuk invoke; ekspor CSV murni dan tidak
// memanggilnya, jadi modul tersebut diganti tiruan.
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const row = (overrides: Partial<ReportRow> = {}): ReportRow => ({
  id: 1,
  invoice: "INV-20261201-1",
  createdAt: "2026-12-01 10:00:00",
  cashierName: "Rizki",
  customerName: null,
  method: "tunai",
  total: 100000,
  discount: 0,
  itemCount: 2,
  ...overrides,
});

const report = (overrides: Partial<SalesReport> = {}): SalesReport => ({
  from: "2026-12-01",
  to: "2026-12-02",
  totals: {
    revenue: 150000,
    transactions: 2,
    items: 3,
    discount: 0,
    average: 75000,
  },
  methods: [{ method: "tunai", count: 2, total: 150000 }],
  daily: [
    { date: "2026-12-01", revenue: 100000, count: 1 },
    { date: "2026-12-02", revenue: 50000, count: 1 },
  ],
  topProducts: [{ name: "Kampas Rem", qty: 2, revenue: 100000 }],
  rows: [row()],
  truncated: false,
  ...overrides,
});

const store = { name: "RIZKI MOTOR", address: "Jl. Merdeka 1", phone: "0812" };

const parse = (csv: string) => csv.split("\r\n").map((line) => line.split(";"));

const lineStartingWith = (csv: string, first: string) =>
  parse(csv).find((cells) => cells[0] === first) ?? [];

describe("ekspor CSV laporan", () => {
  it("menetralkan sel teks yang diawali karakter formula", () => {
    const csv = buildSalesCsv(
      report({
        rows: [
          row({
            invoice: "=SUM(A1)",
            cashierName: "-1+1",
            customerName: "+628123456789",
            method: "@SUM(A1)" as PaymentMethod,
          }),
        ],
        topProducts: [{ name: "=cmd|calc", qty: 1, revenue: 1000 }],
      }),
      { name: "=1+1", address: "@A1", phone: "+62812" },
    );

    const cells = parse(csv).flat();
    for (const cell of cells) {
      const unquoted = cell.replace(/^"|"$/g, "");
      expect(unquoted).not.toMatch(/^[=+\-@]/);
    }

    expect(parse(csv)[0]).toEqual(["Laporan Penjualan", "'=1+1"]);
    expect(lineStartingWith(csv, "Alamat")[1]).toBe("'@A1");
    expect(lineStartingWith(csv, "Telepon")[1]).toBe("'+62812");
    expect(lineStartingWith(csv, "Invoice")[0]).toBe("Invoice");
    const sale = parse(csv).find((row) => row[0] === "'=SUM(A1)");
    expect(sale).toEqual([
      "'=SUM(A1)",
      "2026-12-01 10:00:00",
      "'-1+1",
      "'+628123456789",
      "'@SUM(A1)",
      "2",
      "100000",
      "0",
    ]);
    expect(parse(csv).find((row) => row[0] === "'=cmd|calc")?.[1]).toBe("1");
  });

  it("tetap mengapit sel yang memuat pemisah atau tanda kutip", () => {
    const csv = buildSalesCsv(
      report({
        rows: [row({ customerName: '=A1;"Budi"' })],
      }),
      store,
    );

    expect(csv).toContain(`"'=A1;""Budi"""`);
  });

  it("membiarkan sel angka sebagai angka", () => {
    const csv = buildSalesCsv(
      report({
        totals: {
          revenue: 150000,
          transactions: 2,
          items: 3,
          discount: -1000,
          average: 75000,
        },
      }),
      store,
    );

    expect(lineStartingWith(csv, "Diskon")[1]).toBe("-1000");
    expect(lineStartingWith(csv, "Omzet")[1]).toBe("150000");
  });

  it("menulis teks biasa tanpa perubahan", () => {
    const csv = buildSalesCsv(report(), store);

    expect(parse(csv)[0]).toEqual(["Laporan Penjualan", "RIZKI MOTOR"]);
    expect(parse(csv).find((row) => row[0] === "INV-20261201-1")).toEqual([
      "INV-20261201-1",
      "2026-12-01 10:00:00",
      "Rizki",
      "",
      "tunai",
      "2",
      "100000",
      "0",
    ]);
  });
});
