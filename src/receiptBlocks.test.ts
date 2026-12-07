import { describe, expect, it } from "vitest";
import { debtReceiptBlocks, saleReceiptBlocks, type ReceiptBlock, type ReceiptRow } from "./receiptBlocks";
import type { Debt } from "./debts";
import { formatRupiah } from "./products";
import type { Sale } from "./sales";
import type { Settings } from "./settings";

const settings: Settings = {
  storeName: "  Rizki Motor  ",
  storeAddress: "Jl. Merdeka 1",
  storePhone: "0812-3456",
  receiptFooter: "",
  printerMode: "windows",
  printerName: "",
  printerIp: "",
  printerPort: 9100,
  printerBluetoothAddress: "",
  printerBluetoothName: "",
  paperWidth: 58,
  autoPrint: false,
  receiptLogo: false,
};

const sale: Sale = {
  id: 1,
  invoice: "INV-20260512-001",
  cashierName: "Siti",
  customerId: 3,
  customerName: "Budi",
  customerPhone: "0813",
  subtotal: 40000,
  discount: 5000,
  total: 35000,
  paid: 30000,
  change: 0,
  method: "tunai",
  priceType: "normal",
  note: "Ambil besok",
  createdAt: "2026-05-12 10:30:00",
  items: [{ productId: 1, code: "A1", name: "Spool Assy", price: 20000, qty: 2, lineTotal: 40000 }],
};

const debt: Debt = {
  id: 9,
  transactionId: 2,
  invoice: "INV-20260512-002",
  customerId: 3,
  customerName: "Budi",
  customerPhone: null,
  amount: 200000,
  paid: 50000,
  status: "PARTIAL",
  dueDate: "2026-06-01",
  createdAt: "2026-05-12 11:00:00",
  transactionTotal: 250000,
  transactionPaid: 50000,
  items: [{ name: "Roller Set", code: "B2", qty: 1, price: 200000, lineTotal: 200000 }],
};

function anyRows(blocks: ReceiptBlock[]): ReceiptRow[] {
  return blocks.flatMap((block) => (block.kind === "rows" ? block.rows : []));
}

function row(rows: ReceiptRow[], label: string): ReceiptRow {
  const found = rows.find((item) => item.label === label);
  if (!found) throw new Error(`Baris ${label} tidak ditemukan`);
  return found;
}

describe("saleReceiptBlocks", () => {
  it("menyusun struk penjualan lengkap", () => {
    const blocks = saleReceiptBlocks(sale, settings);
    const store = blocks[0];
    expect(store.kind).toBe("store");
    if (store.kind !== "store") return;
    expect(store.name).toBe("Rizki Motor");
    expect(store.details).toEqual(["Jl. Merdeka 1", "Telp 0812-3456"]);

    const rows = anyRows(blocks);
    expect(row(rows, "No").value).toBe("INV-20260512-001");
    expect(row(rows, "Kasir").value).toBe("Siti");
    expect(row(rows, "Pelanggan").value).toBe("Budi");
    expect(row(rows, "Subtotal").value).toBe(formatRupiah(40000));
    expect(row(rows, "Diskon").value).toBe(`-${formatRupiah(5000)}`);
    expect(row(rows, "TOTAL")).toMatchObject({ value: formatRupiah(35000), total: true });
    expect(row(rows, "Bayar (tunai)").value).toBe(formatRupiah(30000));
    expect(row(rows, "Sisa utang").value).toBe(formatRupiah(5000));

    const items = blocks.find((block) => block.kind === "items");
    expect(items).toEqual({
      kind: "items",
      items: [{ name: "SPOOL ASSY", qtyPrice: `2 x ${formatRupiah(20000)}`, amount: formatRupiah(40000) }],
    });

    expect(blocks).toContainEqual({ kind: "note", text: "Catatan: Ambil besok" });
    expect(blocks[blocks.length - 1]).toEqual({ kind: "footer", text: "Terima kasih atas kunjungan Anda." });
    expect(blocks.filter((block) => block.kind === "divider")).toHaveLength(4);
  });

  it("melewati baris opsional yang kosong", () => {
    const blocks = saleReceiptBlocks(
      { ...sale, customerName: null, discount: 0, note: "", paid: 35000, change: 0, total: 35000 },
      null,
    );
    const labels = anyRows(blocks).map((item) => item.label);
    expect(labels).not.toContain("Pelanggan");
    expect(labels).not.toContain("Diskon");
    expect(labels).not.toContain("Sisa utang");
    expect(blocks.some((block) => block.kind === "note")).toBe(false);
    expect(blocks[0]).toMatchObject({ kind: "store", name: "RIZKI MOTOR", details: [] });
  });
});

describe("debtReceiptBlocks", () => {
  it("menyusun struk utang dengan sisa dan jatuh tempo", () => {
    const blocks = debtReceiptBlocks(debt, settings);
    expect(blocks[2]).toEqual({ kind: "heading", text: "STRUK UTANG" });
    const rows = anyRows(blocks);
    expect(row(rows, "Pelanggan").value).toBe("Budi");
    expect(row(rows, "Status").value).toBe("Dibayar Sebagian");
    expect(row(rows, "Total transaksi").value).toBe(formatRupiah(250000));
    expect(row(rows, "Total utang").value).toBe(formatRupiah(200000));
    expect(row(rows, "SISA UTANG")).toMatchObject({ value: formatRupiah(150000), total: true });
    expect(row(rows, "Jatuh tempo")).toMatchObject({ small: true });
    expect(blocks[blocks.length - 1]).toEqual({ kind: "footer", text: "Terima kasih atas kunjungan Anda." });
  });
});
