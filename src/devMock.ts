// Mock hanya aktif pada `npm run dev` di browser biasa (bukan Tauri),
// supaya tampilan bisa diperiksa tanpa database asli.
const products: any[] = [
  { id: 1, code: "SPR-001", name: "Kampas Rem Depan Beat", secondName: "Kampas depan Beat/Scoopy", categoryId: 2, categoryName: "Rem", parentCategoryName: "Sparepart", description: "Kampas rem original, cocok untuk Beat/Scoopy.", image: "", costPrice: 18000, sellPrice: 25000, resellerPrice: 22000, stock: 24, minStock: 5, active: true },
  { id: 2, code: "SPR-002", name: "Filter Udara Vario 125", secondName: "Saringan udara Vario", categoryId: 3, categoryName: "Filter", parentCategoryName: "Sparepart", description: "", image: "", costPrice: 27000, sellPrice: 38000, resellerPrice: 34000, stock: 3, minStock: 6, active: true },
  { id: 3, code: "OIL-001", name: "Oli Mesin Shell 0.8L", secondName: "", categoryId: 4, categoryName: "Oli & Cairan", parentCategoryName: "Perawatan", description: "Oli mesin matic 10W-30.", image: "", costPrice: 42000, sellPrice: 55000, resellerPrice: null, stock: 12, minStock: 4, active: true },
  { id: 4, code: "SPR-003", name: "Busi NGK CPR9EA-9", secondName: "Busi CPR9EA-9", categoryId: 5, categoryName: "Kelistrikan", parentCategoryName: "Sparepart", description: "", image: "", costPrice: 18000, sellPrice: 27000, resellerPrice: 24000, stock: 0, minStock: 4, active: true },
  { id: 5, code: "SPR-004", name: "Rantai + Gir Set Supra", secondName: "", categoryId: 6, categoryName: "Transmisi", parentCategoryName: "Sparepart", description: "Set rantai dan gir depan belakang.", image: "", costPrice: 135000, sellPrice: 178000, resellerPrice: 165000, stock: 5, minStock: 2, active: true },
  { id: 6, code: "ACC-001", name: "Sarung Tangan Motor", secondName: "", categoryId: 7, categoryName: "Aksesoris", parentCategoryName: "Aksesoris", description: "", image: "", costPrice: 22000, sellPrice: 35000, resellerPrice: 30000, stock: 9, minStock: 3, active: true },
  { id: 7, code: "OIL-002", name: "Minyak Rem DOT 3", secondName: "", categoryId: 4, categoryName: "Oli & Cairan", parentCategoryName: "Perawatan", description: "", image: "", costPrice: 14000, sellPrice: 22000, resellerPrice: null, stock: 7, minStock: 3, active: true },
  { id: 8, code: "SPR-005", name: "Lampu LED H4", secondName: "", categoryId: 5, categoryName: "Kelistrikan", parentCategoryName: "Sparepart", description: "", image: "", costPrice: 48000, sellPrice: 68000, resellerPrice: 62000, stock: 2, minStock: 4, active: true },
];

const customers: any[] = [
  { id: 1, name: "Budi Santoso", phone: "081234567890", address: "Jl. Merdeka 12", note: "Pelanggan langganan", active: true, totalDebt: 150000, unpaidDebtCount: 1, transactionCount: 6 },
  { id: 2, name: "Siti Aminah", phone: "085712345678", address: "Jl. Kenanga 4", note: "", active: true, totalDebt: 0, unpaidDebtCount: 0, transactionCount: 3 },
  { id: 3, name: "Agus Pratama", phone: "082198765432", address: "Jl. Raya Motor 88", note: "Bengkel rekanan", active: true, totalDebt: 45000, unpaidDebtCount: 1, transactionCount: 11 },
];

const categories: any[] = [
  { id: 1, name: "Sparepart", parentId: null },
  { id: 2, name: "Rem", parentId: 1 },
  { id: 3, name: "Filter", parentId: 1 },
  { id: 5, name: "Kelistrikan", parentId: 1 },
  { id: 6, name: "Transmisi", parentId: 1 },
  { id: 4, name: "Perawatan", parentId: null },
  { id: 7, name: "Aksesoris", parentId: null },
];

const sales: any[] = [
  { id: 1, invoice: "INV-20261202-0004", cashierName: "Rizki", customerName: "Budi Santoso", total: 175000, method: "tunai", priceType: "normal", createdAt: "2026-12-02 14:12:00", itemCount: 4 },
  { id: 2, invoice: "INV-20261202-0003", cashierName: "Rizki", customerName: null, total: 95000, method: "qris", priceType: "normal", createdAt: "2026-12-02 13:05:00", itemCount: 2 },
  { id: 3, invoice: "INV-20261202-0002", cashierName: "Dewi", customerName: "Agus Pratama", total: 45000, method: "utang", priceType: "reseller", createdAt: "2026-12-02 11:40:00", itemCount: 1 },
  { id: 4, invoice: "INV-20261202-0001", cashierName: "Rizki", customerName: "Siti Aminah", total: 310000, method: "transfer", priceType: "normal", createdAt: "2026-12-02 09:15:00", itemCount: 6 },
];

const saleDetail = {
  id: 1,
  invoice: "INV-20261202-0004",
  cashierName: "Rizki",
  customerId: 1,
  customerName: "Budi Santoso",
  customerPhone: "081234567890",
  subtotal: 180000,
  discount: 5000,
  total: 175000,
  paid: 200000,
  change: 25000,
  method: "tunai",
  priceType: "normal",
  note: "",
  createdAt: "2026-12-02 14:12:00",
  items: [
    { productId: 1, code: "SPR-001", name: "Kampas Rem Depan Beat", price: 25000, qty: 2, lineTotal: 50000 },
    { productId: 3, code: "OIL-001", name: "Oli Mesin Shell 0.8L", price: 55000, qty: 2, lineTotal: 110000 },
    { productId: 6, code: "ACC-001", name: "Sarung Tangan Motor", price: 10000, qty: 2, lineTotal: 20000 },
  ],
};

const debts: any[] = [
  { id: 1, transactionId: 3, invoice: "INV-20261202-0002", customerId: 3, customerName: "Agus Pratama", customerPhone: "082198765432", amount: 45000, paid: 0, status: "UNPAID", dueDate: null, createdAt: "2026-12-02 11:40:00", transactionTotal: 45000, transactionPaid: 0, items: [{ name: "Kampas Rem Depan Beat", code: "SPR-001", qty: 1, price: 45000, lineTotal: 45000 }] },
  { id: 2, transactionId: 6, invoice: "INV-20261128-0012", customerId: 1, customerName: "Budi Santoso", customerPhone: "081234567890", amount: 150000, paid: 50000, status: "PARTIAL", dueDate: null, createdAt: "2026-11-28 16:20:00", transactionTotal: 200000, transactionPaid: 50000, items: [{ name: "Rantai + Gir Set Supra", code: "SPR-004", qty: 1, price: 150000, lineTotal: 150000 }] },
];

// Cermin dari `MODULES` di src-tauri/src/auth.rs. Hanya ada di sini karena
// dev mock menggantikan seluruh backend; build asli memakai kiriman server.
const MENU_KEYS = ["dashboard", "kasir", "produk", "kategori", "barcode", "label", "shopping", "transaksi", "laporan", "pelanggan", "utang", "pengguna", "pengaturan"];
const menuFor = (role: string) =>
  role === "owner" ? MENU_KEYS : role === "admin" ? MENU_KEYS.filter((key) => key !== "pengguna") : ["kasir", "transaksi"];

const users: any[] = [
  { id: 1, username: "rizki", name: "Rizki", role: "owner", active: true, avatar: null, modules: menuFor("owner") },
  { id: 2, username: "dewi", name: "Dewi Lestari", role: "admin", active: true, avatar: null, modules: menuFor("admin") },
  { id: 3, username: "andi", name: "Andi Saputra", role: "pegawai", active: true, avatar: null, modules: menuFor("pegawai") },
  { id: 4, username: "joko", name: "Joko Widodo", role: "pegawai", active: false, avatar: null, modules: menuFor("pegawai") },
];

const settings: any = {
  storeName: "RIZKI MOTOR",
  storeAddress: "Jl. Raya Motor No. 88, Bandung",
  storePhone: "0812-3456-7890",
  receiptFooter: "Terima kasih, semoga motornya tetap awet!",
  printerMode: "windows",
  printerName: "EPSON TM-T82",
  printerIp: "192.168.1.100",
  printerPort: 9100,
  printerBluetoothAddress: "",
  printerBluetoothName: "",
  paperWidth: 58,
  autoPrint: false,
 receiptLogo: true,
};

let purchaseOrders: any[] = [
  {
    id: 1,
    number: "PO-20261203-0001",
    supplierName: "CV Sumber Jaya",
    supplierPhone: "0812-3456-7890",
    supplierAddress: "Jl. Raya Parts No. 12, Bandung",
    orderDate: "2026-12-03",
    note: "Mohon dikirim sebelum akhir minggu.",
    status: "ORDERED",
    total: 207000,
    createdAt: "2026-12-03 09:10:00",
    updatedAt: "2026-12-03 09:15:00",
    receivedAt: null,
    items: [
      { productId: 2, code: "SPR-002", name: "Filter Udara Vario 125", qty: 5, costPrice: 27000, lineTotal: 135000 },
      { productId: 4, code: "SPR-003", name: "Busi NGK CPR9EA-9", qty: 4, costPrice: 18000, lineTotal: 72000 },
    ],
  },
];
let nextPurchaseId = 2;
let nextLineId = 500;

const purchaseSummary = (order: any) => ({
  id: order.id,
  number: order.number,
  supplierName: order.supplierName,
  orderDate: order.orderDate,
  status: order.status,
  total: order.total,
  createdAt: order.createdAt,
  itemCount: order.items.length,
});

const stats = {
  todayRevenue: 625000,
  todayCount: 4,
  monthRevenue: 12_480_000,
  monthCount: 96,
  totalRevenue: 84_250_000,
  totalTransactions: 742,
  productCount: products.length,
  categoryCount: categories.length,
  customerCount: customers.length,
  lowStock: products.filter((p) => p.stock <= p.minStock).map((p) => ({ id: p.id, code: p.code, name: p.name, stock: p.stock, minStock: p.minStock, categoryName: p.categoryName })),
  topProducts: [
    { name: "Kampas Rem Depan Beat", qty: 42, revenue: 1_050_000 },
    { name: "Oli Mesin Shell 0.8L", qty: 31, revenue: 1_705_000 },
    { name: "Busi NGK CPR9EA-9", qty: 22, revenue: 594_000 },
    { name: "Sarung Tangan Motor", qty: 18, revenue: 630_000 },
  ],
  recent: sales,
  daily: [
    { date: "2026-11-26", revenue: 820000, count: 9 },
    { date: "2026-11-27", revenue: 1450000, count: 14 },
    { date: "2026-11-28", revenue: 960000, count: 8 },
    { date: "2026-11-29", revenue: 1780000, count: 17 },
    { date: "2026-11-30", revenue: 1120000, count: 11 },
    { date: "2026-12-01", revenue: 2010000, count: 19 },
    { date: "2026-12-02", revenue: 625000, count: 4 },
  ],
};

const cashierProducts = products.map((p) => ({
  id: p.id, code: p.code, name: p.name, secondName: p.secondName ?? "", categoryId: p.categoryId, categoryName: p.categoryName,
  parentCategoryName: p.parentCategoryName, description: p.description, image: p.image,
  sellPrice: p.sellPrice, resellerPrice: p.resellerPrice, stock: p.stock, minStock: p.minStock,
}));

const saleDetails: Record<number, any> = { 1: saleDetail };
let saleDrafts: any[] = [];
let backups: any[] = [];
let nextDraftId = 1;
let nextId = 100;
let nextMovementId = 10;
let stockMovements: any[] = [
  { id: 2, productId: 1, change: -2, stockAfter: 24, note: "Penjualan INV-20261202-0004", userName: "Rizki", createdAt: "2026-12-02 14:12:00" },
  { id: 1, productId: 1, change: 10, stockAfter: 26, note: "Stok awal", userName: "Rizki", createdAt: "2026-11-20 09:00:00" },
];

const recordMovement = (productId: number, change: number, stockAfter: number, note: string) => {
  stockMovements.unshift({
    id: nextMovementId++,
    productId,
    change,
    stockAfter,
    note,
    userName: "Rizki",
    createdAt: "2026-12-02 15:00:00",
  });
};

const invoke = async (cmd: string, args?: Record<string, any>): Promise<any> => {
  const a = args ?? {};
  switch (cmd) {
    case "auth_status": {
      const saved = Number(localStorage.getItem("rizkimotor.dev-session") ?? 0);
      return { needsSetup: false, requiresSync: false, user: users.find((user) => user.id === saved) ?? users[0] };
    }
    case "login":
      if (a.remember) localStorage.setItem("rizkimotor.dev-session", String(users[0].id));
      else localStorage.removeItem("rizkimotor.dev-session");
      return users[0];
    case "logout":
      localStorage.removeItem("rizkimotor.dev-session");
      return null;
    case "update_my_avatar": {
      const me = users[0];
      me.avatar = a.avatar ?? null;
      return me;
    }
    // Dialog dan berkas hanya ada di aplikasi Tauri, jadi pratinjau web menampilkan versi tersimpan.
    case "plugin:dialog|save": return `C:\\Users\\Public\\Downloads\\${a.options?.defaultPath ?? "unduhan.png"}`;
    case "plugin:fs|write_file": return null;
    case "database_status":
      return {
        configured: true, mode: "local", storeId: "", storeName: "", deviceId: "dev-device",
        deviceName: "Dev Device", deviceCode: "123", supabaseUrl: "", hasKey: false,
        sheetsUrl: "", hasSheetsToken: false, firebaseProject: "", firebaseEmail: "", hasFirebaseApiKey: false, joined: false,
        sync: { state: "local", lastSync: null, pending: 0, failed: 0, lastError: null, schemaReady: false, realtime: "off", realtimeError: null },
      };
    case "database_config":
      return { mode: "local", supabaseUrl: "", supabaseKey: "", sheetsUrl: "", sheetsToken: "", firebaseProject: "", firebaseApiKey: "", firebaseEmail: "", firebasePassword: "", storeId: "", storeName: "", deviceId: "dev-device", deviceName: "Dev Device" };
    case "database_test":
      return { ok: true, schemaReady: true, message: "Mock: koneksi siap.", projectRef: "mock", storeId: a.input?.storeId ?? "" };
    case "database_sync_now":
    case "database_retry_failed":
    case "database_save":
      return invoke("database_status", args);
    case "database_schema_sql":
      return "-- mock schema";
    case "backup_list":
      return backups;
    case "backup_create": {
      const entry = { name: `rizkimotor-${Date.now()}.db`, createdAt: new Date().toISOString(), sizeBytes: 184320 };
      backups = [entry, ...backups].slice(0, 5);
      return entry;
    }
    case "backup_restore":
      return null;
    case "list_users": return users;
    case "create_user":
      users.push({ id: nextId++, name: a.input.name, username: a.input.username, role: a.input.role, active: true, modules: menuFor(a.input.role) });
      return users[users.length - 1];
    case "update_user": {
      const user = users.find((item) => item.id === a.id);
      if (user) Object.assign(user, { name: a.input.name, username: a.input.username, role: a.input.role });
      return user;
    }
    case "set_user_active": {
      const user = users.find((item) => item.id === a.id);
      if (user) user.active = a.active;
      return null;
    }
    case "change_my_password": return null;

    case "list_products": {
      const q = String(a.search ?? "").toLowerCase();
      return products.filter((item) => !q || item.name.toLowerCase().includes(q) ||
        (item.secondName ?? "").toLowerCase().includes(q) || item.code.toLowerCase().includes(q));
    }
    case "list_cashier_products": {
      const q = String(a.search ?? "").toLowerCase();
      return cashierProducts.filter((item) => !q || item.name.toLowerCase().includes(q) ||
        (item.secondName ?? "").toLowerCase().includes(q) || item.code.toLowerCase().includes(q));
    }
    case "create_product": {
      const category = categories.find((item) => item.id === a.input.categoryId);
      const parent = categories.find((item) => item.id === category?.parentId);
      const created = {
        id: nextId++,
        code: a.input.code || `RM-${String(products.length + 1).padStart(4, "0")}`,
        name: a.input.name, secondName: a.input.secondName ?? "",
        categoryId: a.input.categoryId,
        categoryName: category?.name ?? null, parentCategoryName: parent?.name ?? null,
        description: a.input.description ?? "", image: a.input.image ?? "",
        costPrice: a.input.costPrice ?? 0, sellPrice: a.input.sellPrice ?? 0, resellerPrice: a.input.resellerPrice ?? null,
        stock: a.input.stock, minStock: a.input.minStock ?? 0, active: true,
      };
      products.unshift(created);
      if (created.stock > 0) recordMovement(created.id, created.stock, created.stock, "Stok awal");
      return created;
    }
    case "update_product": {
      const product = products.find((item) => item.id === a.id);
      if (!product) throw new Error("Produk tidak ditemukan.");
      const category = categories.find((item) => item.id === a.input.categoryId);
      const input = { ...a.input };
      if (input.costPrice == null) delete input.costPrice;
      if (input.sellPrice == null) delete input.sellPrice;
      Object.assign(product, input, {
        categoryName: category?.name ?? null,
        parentCategoryName: categories.find((item) => item.id === category?.parentId)?.name ?? null,
      });
      return product;
    }
    case "delete_product": {
      const index = products.findIndex((item) => item.id === a.id);
      if (index >= 0) products.splice(index, 1);
      return null;
    }
    case "adjust_stock": {
      const product = products.find((item) => item.id === a.id);
      if (product) {
        product.stock += Number(a.delta);
        recordMovement(product.id, Number(a.delta), product.stock, String(a.note ?? ""));
      }
      return product;
    }
    case "list_stock_movements":
      return stockMovements.filter((movement) => movement.productId === a.productId);

    case "list_purchase_orders": {
      const q = String(a.search ?? "").toLowerCase();
      return purchaseOrders
        .filter((order) => !q || order.number.toLowerCase().includes(q) || order.supplierName.toLowerCase().includes(q) || order.note.toLowerCase().includes(q))
        .map(purchaseSummary);
    }
    case "get_purchase_order": {
      const order = purchaseOrders.find((item) => item.id === a.id);
      if (!order) throw new Error("Daftar belanja tidak ditemukan.");
      return order;
    }
    case "save_purchase_order": {
      const input = a.input;
      const items = (input.items ?? []).map((line: any) => {
        const product = products.find((item) => item.id === line.productId);
        const costPrice = Number(line.costPrice ?? product?.costPrice ?? 0);
        return {
          id: nextLineId++,
          productId: product?.id ?? null,
          code: product?.code ?? line.code ?? "",
          name: product?.name ?? line.name ?? "",
          qty: Number(line.qty),
          costPrice,
          lineTotal: costPrice * Number(line.qty),
        };
      });
      const total = items.reduce((sum: number, line: any) => sum + line.lineTotal, 0);
      const now = "2026-12-03 10:00:00";
      if (a.id) {
        const order = purchaseOrders.find((item) => item.id === a.id);
        if (!order) throw new Error("Daftar belanja tidak ditemukan.");
        if (order.status === "RECEIVED") throw new Error("Daftar belanja yang sudah diterima tidak dapat diubah.");
        Object.assign(order, {
          supplierName: input.supplierName,
          supplierPhone: input.supplierPhone,
          supplierAddress: input.supplierAddress,
          orderDate: input.orderDate || "2026-12-03",
          note: input.note,
          total,
          items,
          updatedAt: now,
        });
        return order;
      }
      const id = nextPurchaseId++;
      const order = {
        id,
        number: `PO-20261203-${String(id).padStart(4, "0")}`,
        supplierName: input.supplierName,
        supplierPhone: input.supplierPhone,
        supplierAddress: input.supplierAddress,
        orderDate: input.orderDate || "2026-12-03",
        note: input.note,
        status: "DRAFT",
        total,
        createdAt: now,
        updatedAt: now,
        receivedAt: null,
        items,
      };
      purchaseOrders.unshift(order);
      return order;
    }
    case "create_products_from_purchase": {
      const order = purchaseOrders.find((item) => item.id === a.input?.purchaseId);
      if (!order) throw new Error("Daftar belanja tidak ditemukan.");
      const lineIds: number[] = a.input?.lineIds ?? [];
      const lines = order.items.filter(
        (line: any) => line.productId === null && (lineIds.length === 0 || lineIds.includes(line.id)),
      );
      if (lines.length === 0) throw new Error("Daftar belanja ini tidak punya barang manual.");
      const created = lines.map((line: any) => {
        const existing = products.find((item) => item.name.toLowerCase() === line.name.toLowerCase());
        if (existing) {
          line.productId = existing.id;
          line.code = existing.code;
          return null;
        }
        const product = {
          id: nextId++,
          code: `RM-${String(products.length + 1).padStart(4, "0")}`,
          name: line.name, secondName: "", categoryId: null, categoryName: null, parentCategoryName: null,
          description: "", image: "", costPrice: line.costPrice, sellPrice: 0, resellerPrice: null,
          stock: 0, minStock: 0, active: true,
        };
        products.unshift(product);
        line.productId = product.id;
        line.code = product.code;
        return product;
      }).filter(Boolean);
      return created;
    }
    case "mark_purchase_ordered": {
      const order = purchaseOrders.find((item) => item.id === a.id);
      if (!order) throw new Error("Daftar belanja tidak ditemukan.");
      if (order.status === "RECEIVED") throw new Error("Daftar belanja ini sudah diterima.");
      order.status = "ORDERED";
      order.updatedAt = "2026-12-03 10:05:00";
      return order;
    }
    case "receive_purchase_order": {
      const order = purchaseOrders.find((item) => item.id === a.id);
      if (!order) throw new Error("Daftar belanja tidak ditemukan.");
      if (order.status === "RECEIVED") throw new Error("Daftar belanja ini sudah diterima.");
      for (const line of order.items) {
        const product = products.find((item) => item.id === line.productId);
        if (product) {
          product.stock += line.qty;
          recordMovement(product.id, line.qty, product.stock, `Barang datang dari pesanan ${order.number}`);
        }
      }
      order.status = "RECEIVED";
      order.receivedAt = "2026-12-03 13:30:00";
      order.updatedAt = "2026-12-03 13:30:00";
      return order;
    }
    case "delete_purchase_order": {
      const order = purchaseOrders.find((item) => item.id === a.id);
      if (!order) throw new Error("Daftar belanja tidak ditemukan.");
      if (order.status === "RECEIVED") throw new Error("Daftar belanja yang sudah diterima tidak dapat dihapus.");
      purchaseOrders = purchaseOrders.filter((item) => item.id !== a.id);
      return null;
    }

    case "list_categories": return categories;
    case "list_categories_with_counts":
      // Sama seperti backend: kategori induk ikut menghitung produk sub-kategorinya.
      return categories.map((item) => ({
        ...item,
        productCount: products.filter(
          (product) =>
            product.categoryId === item.id ||
            categories.some((child) => child.parentId === item.id && child.id === product.categoryId),
        ).length,
      }));
    case "create_category": {
      const created = { id: nextId++, name: a.name, parentId: a.parentId ?? null };
      categories.push(created);
      return created;
    }
    case "update_category": {
      const category = categories.find((item) => item.id === a.id);
      if (category) { category.name = a.name; category.parentId = a.parentId ?? null; }
      return category;
    }
    case "delete_category": {
      const index = categories.findIndex((item) => item.id === a.id);
      if (index >= 0) categories.splice(index, 1);
      return null;
    }

    case "dashboard_stats": return stats;
    case "today_summary": return { count: stats.todayCount, total: stats.todayRevenue };
    case "list_sales": {
      const q = String(a.search ?? "").toLowerCase();
      return sales.filter((sale) =>
        (!q || sale.invoice.toLowerCase().includes(q) || (sale.customerName ?? "").toLowerCase().includes(q) || sale.cashierName.toLowerCase().includes(q)) &&
        (!a.from || sale.createdAt.slice(0, 10) >= a.from) &&
        (!a.to || sale.createdAt.slice(0, 10) <= a.to),
      );
    }
    case "get_sale_detail": {
      const detail = saleDetails[a.id];
      if (!detail) throw new Error("Transaksi tidak ditemukan.");
      return detail;
    }
    case "print_receipt": return null;
    case "print_debt_receipt": return null;
    case "list_sale_drafts": return saleDrafts;
    case "save_sale_draft": {
      const input = a.input;
      const items = (input.items ?? []).map((item: any) => ({
        productId: item.productId ?? null,
        code: item.code ?? "-",
        name: item.name,
        price: item.price,
        qty: item.qty,
        stock: item.stock,
        reseller: Boolean(item.reseller),
      }));
      const subtotal = items.reduce((sum: number, item: any) => sum + item.price * item.qty, 0);
      const discount = Math.min(Math.max(Number(input.discount ?? 0), 0), subtotal);
      const draft = {
        id: nextDraftId++,
        title: String(input.title ?? "").trim() || items[0]?.name || "Draft transaksi",
        cashierName: "Rizki",
        discount,
        subtotal,
        total: subtotal - discount,
        itemCount: items.reduce((sum: number, item: any) => sum + item.qty, 0),
        items,
        createdAt: "2026-12-02 15:10:00",
        updatedAt: "2026-12-02 15:10:00",
      };
      saleDrafts = [draft, ...saleDrafts];
      return draft;
    }
    case "delete_sale_draft": {
      const before = saleDrafts.length;
      saleDrafts = saleDrafts.filter((draft) => draft.id !== a.id);
      if (saleDrafts.length === before) throw new Error("Draft tidak ditemukan.");
      return null;
    }
    case "checkout": {
      const input = a.input;
      const items = input.items.map((line: any) => {
        const product = line.productId ? products.find((item) => item.id === line.productId) : null;
        return {
          productId: line.productId ?? 0,
          code: product?.code ?? line.code ?? "MANUAL",
          name: product?.name ?? line.name ?? "",
          price: line.price ?? 0,
          qty: line.qty,
          lineTotal: (line.price ?? 0) * line.qty,
        };
      });
      const subtotal = items.reduce((sum: number, item: any) => sum + item.lineTotal, 0);
      const discount = Number(input.discount ?? 0);
      const total = subtotal - discount;
      const paid = Math.min(Number(input.paid ?? 0), total);
      const customer = customers.find((item) => item.id === input.customerId);
      const createdAt = "2026-12-02 15:00:00";
      const invoice = `INV-20261202-${String(nextId++).slice(-4).padStart(4, "0")}`;
      const sale = {
        id: nextId++, invoice, cashierName: "Rizki",
        customerId: input.customerId ?? null, customerName: customer?.name ?? null, customerPhone: customer?.phone ?? null,
        subtotal, discount, total, paid, change: input.method === "utang" ? 0 : Math.max(0, paid - total),
        method: input.method, priceType: "normal", note: input.note ?? "", createdAt, items,
      };
      saleDetails[sale.id] = sale;
      sales.unshift({
        id: sale.id, invoice, cashierName: sale.cashierName, customerName: sale.customerName,
        total, method: sale.method, priceType: "normal", createdAt,
        itemCount: items.reduce((sum: number, item: any) => sum + item.qty, 0),
      });
      stats.todayRevenue += total;
      stats.todayCount += 1;
      stats.recent = sales.slice(0, 4);
      for (const line of input.items) {
        if (line.productId) {
          const product = products.find((item) => item.id === line.productId);
          if (product) {
            product.stock = Math.max(0, product.stock - line.qty);
            recordMovement(product.id, -line.qty, product.stock, `Penjualan ${invoice}`);
          }
        }
      }
      if (input.method === "utang" && total - paid > 0) {
        debts.unshift({
          id: nextId++, transactionId: sale.id, invoice, customerId: customer?.id ?? null,
          customerName: customer?.name ?? "Tanpa nama", customerPhone: customer?.phone ?? "",
          amount: total - paid, paid: 0, status: "UNPAID", dueDate: null, createdAt,
          transactionTotal: total, transactionPaid: paid, items,
        });
      }
      return sale;
    }

    case "list_customers": {
      const q = String(a.search ?? "").toLowerCase();
      return customers.filter((item) => !q || item.name.toLowerCase().includes(q) || item.phone.includes(q));
    }
    case "create_customer": {
      const created = { id: nextId++, ...a.input, active: true, totalDebt: 0, unpaidDebtCount: 0, transactionCount: 0 };
      customers.push(created);
      return created;
    }
    case "update_customer": {
      const customer = customers.find((item) => item.id === a.id);
      if (customer) Object.assign(customer, a.input);
      return customer;
    }
    case "deactivate_customer": {
      const customer = customers.find((item) => item.id === a.id);
      if (customer) customer.active = false;
      return null;
    }

    case "list_debts": {
      const q = String(a.search ?? "").toLowerCase();
      return debts.filter((debt) =>
        (!a.status || debt.status === a.status) &&
        (!q || debt.invoice.toLowerCase().includes(q) || debt.customerName.toLowerCase().includes(q)),
      );
    }
    case "debt_summary": {
      const open = debts.filter((debt) => debt.status !== "PAID");
      return {
        outstanding: open.reduce((sum, debt) => sum + (debt.amount - debt.paid), 0),
        unpaidCount: debts.filter((debt) => debt.status === "UNPAID").length,
        partialCount: debts.filter((debt) => debt.status === "PARTIAL").length,
        paidCount: debts.filter((debt) => debt.status === "PAID").length,
      };
    }
    case "pay_debt": {
      const debt = debts.find((item) => item.id === a.id);
      if (!debt) throw new Error("Utang tidak ditemukan.");
      debt.paid = Math.min(debt.amount, debt.paid + Number(a.amount));
      debt.status = debt.paid >= debt.amount ? "PAID" : debt.paid > 0 ? "PARTIAL" : "UNPAID";
      return debt;
    }

    case "sales_report": {
      const from = String(a.from ?? "");
      const to = String(a.to ?? "");
      const rows = sales
        .filter((sale) => sale.createdAt.slice(0, 10) >= from && sale.createdAt.slice(0, 10) <= to)
        .sort((left, right) => right.id - left.id);
      const details = rows.map((sale) => saleDetails[sale.id]).filter(Boolean);
      const revenue = rows.reduce((sum, sale) => sum + sale.total, 0);
      const items = details.reduce(
        (sum, detail) => sum + detail.items.reduce((qtySum: number, item: any) => qtySum + item.qty, 0),
        0,
      );
      const discount = details.reduce((sum, detail) => sum + (detail.discount ?? 0), 0);
      const byMethod = new Map<string, { count: number; total: number }>();
      for (const sale of rows) {
        const current = byMethod.get(sale.method) ?? { count: 0, total: 0 };
        current.count += 1;
        current.total += sale.total;
        byMethod.set(sale.method, current);
      }
      const byDay = new Map<string, { revenue: number; count: number }>();
      for (const sale of rows) {
        const key = sale.createdAt.slice(0, 10);
        const current = byDay.get(key) ?? { revenue: 0, count: 0 };
        current.revenue += sale.total;
        current.count += 1;
        byDay.set(key, current);
      }
      const productTotals = new Map<string, { qty: number; revenue: number }>();
      for (const detail of details) {
        for (const item of detail.items) {
          const current = productTotals.get(item.name) ?? { qty: 0, revenue: 0 };
          current.qty += item.qty;
          current.revenue += item.lineTotal;
          productTotals.set(item.name, current);
        }
      }
      return {
        from, to,
        totals: { revenue, transactions: rows.length, items, discount, average: rows.length ? Math.round(revenue / rows.length) : 0 },
        methods: Array.from(byMethod.entries())
          .map(([method, value]) => ({ method, count: value.count, total: value.total }))
          .sort((left, right) => right.total - left.total),
        daily: Array.from(byDay.entries())
          .map(([date, value]) => ({ date, revenue: value.revenue, count: value.count }))
          .sort((left, right) => left.date.localeCompare(right.date)),
        topProducts: Array.from(productTotals.entries())
          .map(([name, value]) => ({ name, qty: value.qty, revenue: value.revenue }))
          .sort((left, right) => right.qty - left.qty).slice(0, 8),
        rows,
        truncated: false,
      };
    }
    case "sales_report_rows": {
      const from = String(a.from ?? "");
      const to = String(a.to ?? "");
      return sales
        .filter((sale) => sale.createdAt.slice(0, 10) >= from && sale.createdAt.slice(0, 10) <= to)
        .sort((left, right) => right.id - left.id);
    }
    case "reset_sales_history": {
      if (debts.some((debt) => debt.status !== "PAID")) {
        throw new Error("Masih ada utang belum lunas. Selesaikan utang piutang sebelum reset riwayat.");
      }
      const outcome = { sales: sales.length, items: sales.reduce((sum, sale) => sum + sale.itemCount, 0), debts: debts.length };
      sales.splice(0, sales.length);
      debts.splice(0, debts.length);
      for (const key of Object.keys(saleDetails)) delete saleDetails[Number(key)];
      stats.todayRevenue = 0;
      stats.todayCount = 0;
      stats.recent = [];
      return outcome;
    }
    case "save_report_csv": {
      const name = String(a.fileName ?? "Laporan.csv");
      return `C:\\Users\\Public\\Documents\\RIZKI MOTOR\\Laporan\\${name}`;
    }
    case "open_report_folder": return null;
 case "get_settings": return settings;
    case "save_settings": Object.assign(settings, a.settings); return settings;
    case "list_printers": return [{ name: "EPSON TM-T82", isDefault: true }, { name: "Microsoft Print to PDF", isDefault: false }];
    case "list_bluetooth_printers": return [{ name: "MTP-II (Bluetooth)", address: "00:11:22:33:44:55" }];
    case "test_print": return "Halaman tes berhasil dikirim ke printer.";
    case "print_label": {
      const text = String(a.text ?? "").trim();
      if (!text) throw new Error("Teks label wajib diisi.");
      const copies = Number(a.copies ?? 1);
      if (!Number.isInteger(copies) || copies < 1 || copies > 99) {
        throw new Error("Jumlah salinan harus 1 sampai 99.");
      }
      return `Label dikirim ke printer (${copies} salinan).`;
    }

    default: throw new Error(`Mock belum menangani perintah: ${cmd}`);
  }
};

(window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = { invoke };

export {};