import { describe, expect, it } from "vitest";
import {
  addManual,
  addProduct,
  changeManualPrice,
  changeQty,
  checkoutItems,
  draftItems,
  draftTitle,
  restoreDraft,
  totals,
  unpricedManualCount,
  type AddOutcome,
  type CartEntry,
  type CartProduct,
  type StoredItem,
} from "./cart";

function entry(overrides: Partial<CartEntry> = {}): CartEntry {
  return {
    key: "p-1",
    productId: 1,
    code: "P-1",
    name: "Kampas rem",
    price: 35_000,
    qty: 1,
    stock: 5,
    reseller: false,
    ...overrides,
  };
}

function product(overrides: Partial<CartProduct> = {}): CartProduct {
  return {
    id: 1,
    code: "P-1",
    name: "Kampas rem",
    sellPrice: 35_000,
    resellerPrice: null,
    stock: 5,
    ...overrides,
  };
}

function changed(outcome: AddOutcome): CartEntry[] {
  expect(outcome.kind).toBe("changed");
  return outcome.kind === "changed" ? outcome.cart : [];
}

function rejected(outcome: AddOutcome): string {
  expect(outcome.kind).toBe("rejected");
  return outcome.kind === "rejected" ? outcome.message : "";
}

describe("totals", () => {
  it("sums lines and subtracts the discount", () => {
    expect(totals([entry({ qty: 2 })], "10000")).toEqual({
      subtotal: 70_000,
      discount: 10_000,
      total: 60_000,
    });
  });

  it("never discounts more than the subtotal", () => {
    expect(totals([entry()], "999999")).toEqual({
      subtotal: 35_000,
      discount: 35_000,
      total: 0,
    });
  });

  it("treats a negative or unreadable discount as zero", () => {
    expect(totals([entry()], "-500").discount).toBe(0);
    expect(totals([entry()], "abc").discount).toBe(0);
    expect(totals([entry()], "").discount).toBe(0);
  });

  it("returns zeros for an empty cart", () => {
    expect(totals([], "0")).toEqual({ subtotal: 0, discount: 0, total: 0 });
  });
});

describe("addProduct", () => {
  it("appends a new line at the sell price", () => {
    const cart = changed(addProduct([], product(), false));
    expect(cart).toHaveLength(1);
    expect(cart[0]).toMatchObject({
      key: "p-1",
      productId: 1,
      price: 35_000,
      qty: 1,
      stock: 5,
      reseller: false,
    });
  });

  it("uses the reseller price when asked", () => {
    const cart = changed(
      addProduct([], product({ resellerPrice: 30_000 }), true),
    );
    expect(cart[0]).toMatchObject({ price: 30_000, reseller: true });
  });

  it("ignores a reseller request for a product without a reseller price", () => {
    expect(addProduct([], product(), true).kind).toBe("ignored");
  });

  it("refuses a product that has no stock", () => {
    expect(rejected(addProduct([], product({ stock: 0 }), false))).toBe(
      "Stok Kampas rem habis.",
    );
  });

  it("refuses a product whose selling price is not filled yet", () => {
    expect(rejected(addProduct([], product({ sellPrice: 0 }), false))).toBe(
      "Harga Kampas rem belum diisi.",
    );
    expect(
      rejected(addProduct([], product({ sellPrice: 30_000, resellerPrice: 0 }), true)),
    ).toBe("Harga Kampas rem belum diisi.");
  });

  it("increments an existing line", () => {
    const cart = changed(addProduct([entry({ qty: 2 })], product(), false));
    expect(cart[0].qty).toBe(3);
  });

  it("fills the line up to the available stock", () => {
    const cart = changed(addProduct([entry({ qty: 4 })], product(), false));
    expect(cart[0].qty).toBe(5);
  });

  it("refuses to push a line past the available stock", () => {
    expect(rejected(addProduct([entry({ qty: 5 })], product(), false))).toBe(
      "Stok Kampas rem hanya 5.",
    );
  });

  it("refuses to hold the same product at two different prices", () => {
    const message = rejected(
      addProduct([entry({ price: 30_000 })], product(), false),
    );
    expect(message).toContain("harga lain");
  });
});

describe("changeQty", () => {
  it("decreases a line and drops it at zero", () => {
    const { cart, message } = changeQty([entry({ qty: 2 })], "p-1", -1);
    expect(cart[0].qty).toBe(1);
    expect(message).toBeNull();

    expect(changeQty([entry({ qty: 1 })], "p-1", -1).cart).toEqual([]);
  });

  it("stops at the available stock and says why", () => {
    const { cart, message } = changeQty([entry({ qty: 5, stock: 5 })], "p-1", 1);
    expect(cart[0].qty).toBe(5);
    expect(message).toBe("Stok Kampas rem hanya 5.");
  });

  it("leaves manual lines uncapped", () => {
    const manual = entry({
      key: "m-1",
      productId: null,
      stock: Number.MAX_SAFE_INTEGER,
      qty: 9,
    });
    const { cart, message } = changeQty([manual], "m-1", 1);
    expect(cart[0].qty).toBe(10);
    expect(message).toBeNull();
  });

  it("ignores an unknown key", () => {
    expect(changeQty([entry()], "p-9", 1).cart[0].qty).toBe(1);
  });
});

describe("addManual", () => {
  it("requires a name", () => {
    const outcome = addManual([], { name: "  ", price: 0, qty: 1 }, 1);
    expect(rejected(outcome)).toBe("Nama item wajib diisi.");
  });

  it("requires a positive quantity", () => {
    const outcome = addManual([], { name: "Ongkos pasang", price: 0, qty: 0 }, 1);
    expect(rejected(outcome)).toBe("Jumlah item harus lebih dari nol.");
  });

  it("adds a line with unlimited stock and a stable key", () => {
    const cart = changed(
      addManual([], { name: " Ongkos pasang ", price: 0, qty: 2 }, 1_700_000_000_000),
    );
    expect(cart[0]).toMatchObject({
      key: "m-1700000000000",
      productId: null,
      name: "Ongkos pasang",
      price: 0,
      qty: 2,
      code: "-",
    });
  });
});

describe("changeManualPrice", () => {
  it("prices a manual line and leaves product lines alone", () => {
    const cart = changeManualPrice(
      [entry({ key: "m-1", productId: null, price: 0 }), entry()],
      "m-1",
      15_000,
    );
    expect(cart[0].price).toBe(15_000);
    expect(cart[1].price).toBe(35_000);
  });
});

describe("unpricedManualCount", () => {
  it("counts only manual lines without a price", () => {
    expect(
      unpricedManualCount([
        entry({ key: "m-1", productId: null, price: 0 }),
        entry({ key: "m-2", productId: null, price: 5_000 }),
        entry(),
      ]),
    ).toBe(1);
  });
});

describe("restoreDraft", () => {
  const stored: StoredItem = {
    productId: 1,
    code: "P-1",
    name: "Kampas rem",
    price: 35_000,
    qty: 1,
    stock: 5,
    reseller: false,
  };

  it("reprices from the latest catalogue", () => {
    const result = restoreDraft([stored], [product({ sellPrice: 40_000 })], 7);
    expect(result.cart[0].price).toBe(40_000);
    expect(result.repriced).toBe(true);
    expect(result.missing).toEqual([]);
  });

  it("keeps a vanished product at zero stock and names it", () => {
    const result = restoreDraft([stored], [], 7);
    expect(result.cart[0]).toMatchObject({ key: "p-1", stock: 0 });
    expect(result.missing).toEqual(["Kampas rem"]);
  });

  it("names products whose stock no longer covers the quantity", () => {
    const result = restoreDraft(
      [{ ...stored, qty: 3 }],
      [product({ stock: 2 })],
      7,
    );
    expect(result.lowStock).toEqual(["Kampas rem"]);
  });

  it("drops the reseller flag when the price is gone", () => {
    const result = restoreDraft(
      [{ ...stored, price: 35_000, reseller: true }],
      [product({ resellerPrice: null })],
      7,
    );
    expect(result.cart[0].reseller).toBe(false);
    expect(result.repriced).toBe(true);
  });

  it("rekeys manual lines without touching their price", () => {
    const result = restoreDraft(
      [{ productId: null, code: "-", name: "Ongkos", price: 9_000, qty: 1, stock: 0, reseller: false }],
      [],
      7,
    );
    expect(result.cart[0]).toMatchObject({
      key: "m-7-0",
      price: 9_000,
      stock: Number.MAX_SAFE_INTEGER,
    });
    expect(result.repriced).toBe(false);
  });
});

describe("draft snapshots", () => {
  it("titles a draft from its first line and extra count", () => {
    expect(draftTitle([])).toBe("Draft transaksi");
    expect(draftTitle([entry(), entry({ key: "p-2" })])).toBe(
      "Kampas rem +1 item",
    );
  });

  it("truncates a long title", () => {
    const long = "x".repeat(80);
    const title = draftTitle([entry({ name: long })]);
    expect(title).toHaveLength(61);
    expect(title.endsWith("…")).toBe(true);
  });

  it("stores the fields the draft endpoint expects", () => {
    expect(draftItems([entry()])).toEqual([{
      productId: 1,
      code: "P-1",
      name: "Kampas rem",
      price: 35_000,
      qty: 1,
      stock: 5,
      reseller: false,
    }]);
  });
});

describe("checkoutItems", () => {
  it("sends product lines by id and manual lines by name", () => {
    const items = checkoutItems([
      entry({ qty: 2 }),
      entry({ key: "m-1", productId: null, code: "-", name: "Ongkos", price: 9_000 }),
    ]);
    expect(items[0]).toEqual({ productId: 1, qty: 2, price: 35_000 });
    expect(items[1]).toEqual({
      name: "Ongkos",
      code: "-",
      qty: 1,
      price: 9_000,
    });
  });
});