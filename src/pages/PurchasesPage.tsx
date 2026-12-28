import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import { humanError } from "../errors";
import {
  IconAlert,
  IconCheck,
  IconEdit,
  IconPackage,
  IconPackagePlus,
  IconPlus,
  IconPrint,
  IconRefresh,
  IconSearch,
  IconTrash,
  IconX,
} from "../icons";
import { formatRupiah, productsApi, stockLevel, type Product } from "../products";
import {
  PURCHASE_STATUS_LABEL,
  printPurchaseOrder,
  purchaseApi,
  type PurchaseOrder,
  type PurchaseOrderSummary,
  type PurchaseStatus,
  type StoreInfo,
} from "../purchases";
import { settingsApi, type Settings } from "../settings";
import {
  addManual,
  addProduct,
  lineKey,
  lineTotal,
  normalizeName,
  resolveLines,
  type DraftLine,
} from "../purchaseDraft";
import { matchesSearch, normalizeSearch } from "../search";
import { ConfirmDialog, EmptyState, ErrorState, Modal, digitsOnly, formatDate, formatDateTime, todayInput, useToast } from "../ui";

const statusClass = (status: PurchaseStatus) =>
  status === "RECEIVED" ? "badge-success" : status === "ORDERED" ? "badge-warning" : "badge-neutral";

const stockBadge = (product: Product) => {
  const level = stockLevel(product);
  return {
    label: level === "habis" ? "Habis" : level === "menipis" ? "Menipis" : "Aman",
    className: level === "habis" ? "badge-danger" : level === "menipis" ? "badge-warning" : "badge-success",
    level,
  };
};

const defaultStore: StoreInfo = { name: "RIZKI MOTOR", address: "", phone: "" };
const storeFromSettings = (settings: Settings | null): StoreInfo =>
  settings
    ? { name: settings.storeName, address: settings.storeAddress, phone: settings.storePhone }
    : defaultStore;

// Daftar lama bisa memuat barang kembar; digabung supaya tidak dipesan dua kali.
const draftFromOrder = (order: PurchaseOrder, products: Product[]): DraftLine[] =>
  resolveLines(order.items.map((item) => {
    const product = item.productId ? products.find((row) => row.id === item.productId) : undefined;
    return {
      key: lineKey(),
      productId: item.productId,
      code: item.code,
      name: item.name,
      qty: String(item.qty),
      costPrice: item.costPrice,
      stock: product ? product.stock : null,
      minStock: product ? product.minStock : null,
    };
  }), products);

export default function PurchasesPage() {
  const toast = useToast();
  const [products, setProducts] = useState<Product[]>([]);
  const [orders, setOrders] = useState<PurchaseOrderSummary[]>([]);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [draftSearch, setDraftSearch] = useState("");
  const [mode, setMode] = useState<"low" | "all" | "list">("low");

  const [editing, setEditing] = useState<PurchaseOrder | null>(null);
  const [supplierName, setSupplierName] = useState("");
  const [supplierPhone, setSupplierPhone] = useState("");
  const [supplierAddress, setSupplierAddress] = useState("");
  const [orderDate, setOrderDate] = useState(todayInput());
  const [note, setNote] = useState("");
  const [lines, setLines] = useState<DraftLine[]>([]);
  // Salinan terbaru untuk klik beruntun: dua klik dalam satu render tidak boleh
  // saling menimpa sehingga salah satu barang hilang dari daftar.
  const linesRef = useRef<DraftLine[]>(lines);
  linesRef.current = lines;
  const [saving, setSaving] = useState(false);
  const [busyId, setBusyId] = useState<number | null>(null);
  const [resetOpen, setResetOpen] = useState(false);
  const [switchOrder, setSwitchOrder] = useState<PurchaseOrderSummary | null>(null);

  const [manualOpen, setManualOpen] = useState(false);
  const [manualName, setManualName] = useState("");
  const [manualQty, setManualQty] = useState("1");
  const [manualCost, setManualCost] = useState("");
  const [manualError, setManualError] = useState<string | null>(null);

  const [receiving, setReceiving] = useState<PurchaseOrderSummary | null>(null);
  const [deleting, setDeleting] = useState<PurchaseOrderSummary | null>(null);
  const [confirmBusy, setConfirmBusy] = useState(false);

  const load = useCallback(() => {
    setLoading(true);
    setLoadError(null);
    Promise.all([productsApi.listProducts(""), purchaseApi.list("")])
      .then(([productRows, orderRows]) => {
        setProducts(productRows.filter((product) => product.active));
        setOrders(orderRows);
      })
      .catch((err) => setLoadError(humanError(err)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    load();
    settingsApi
      .get()
      .then(setSettings)
      .catch(() => {
        // Header surat pesanan tetap memakai nama toko bawaan bila pengaturan gagal dimuat.
      });
  }, [load]);

  const refreshOrders = useCallback(async () => {
    try {
      setOrders(await purchaseApi.list(""));
    } catch (err) {
      toast("error", humanError(err));
    }
  }, [toast]);

  const lowStock = useMemo(
    () => products.filter((product) => product.stock <= product.minStock),
    [products],
  );

  const chosenIds = useMemo(
    () => new Set(lines.map((line) => line.productId).filter((id): id is number => id !== null)),
    [lines],
  );

  const visibleProducts = useMemo(() => {
    const query = normalizeSearch(search);
    const rank = (product: Product) => {
      const name = normalizeSearch(product.name);
      const code = normalizeSearch(product.code);
      return name.startsWith(query) ? 0 : code.startsWith(query) ? 1 : 2;
    };
    return products
      .filter((product) =>
        mode === "all" ? true : mode === "low" ? product.stock <= product.minStock : chosenIds.has(product.id),
      )
      .filter((product) => matchesSearch(product, search))
      .sort((a, b) => {
        if (query) {
          const difference = rank(a) - rank(b);
          if (difference !== 0) return difference;
        }
        if (a.stock !== b.stock) return a.stock - b.stock;
        return a.name.localeCompare(b.name, "id");
      });
  }, [chosenIds, mode, products, search]);

  const manualMatch = useMemo(() => {
    const query = normalizeName(manualName);
    if (!query) return null;
    return products.find((product) => normalizeName(product.name) === query) ?? null;
  }, [manualName, products]);

  const manualSuggestions = useMemo(() => {
    const query = normalizeName(manualName);
    if (query.length < 3) return [];
    return products
      .filter((product) => normalizeName(product.name).includes(query) && normalizeName(product.name) !== query)
      .slice(0, 3);
  }, [manualName, products]);

  const manualDuplicate = useMemo(() => {
    const query = normalizeName(manualName);
    if (!query) return null;
    return lines.find((line) => line.productId === null && normalizeName(line.name) === query) ?? null;
  }, [lines, manualName]);

  const visibleLines = useMemo(
    () => lines.filter((line) => matchesSearch({ name: line.name, code: line.code }, draftSearch)),
    [draftSearch, lines],
  );

  const draftCatalogMatch = useMemo(() => {
    if (normalizeName(draftSearch).length < 2 || visibleLines.length > 0) return null;
    return products.find((product) => matchesSearch(product, draftSearch)) ?? null;
  }, [draftSearch, products, visibleLines]);

  const total = useMemo(
    () => lines.reduce((sum, line) => sum + lineTotal(line), 0),
    [lines],
  );
  const totalQty = useMemo(
    () => lines.reduce((sum, line) => sum + (Number(digitsOnly(line.qty)) || 0), 0),
    [lines],
  );
  const readOnly = editing?.status === "RECEIVED";
  const store = useMemo(() => storeFromSettings(settings), [settings]);

  const resetDraft = () => {
    setEditing(null);
    setSupplierName("");
    setSupplierPhone("");
    setSupplierAddress("");
    setOrderDate(todayInput());
    setNote("");
    setLines([]);
    setSearch("");
    setDraftSearch("");
  };

  const draftHasContent =
    lines.length > 0 ||
    supplierName.trim() !== "" ||
    supplierPhone.trim() !== "" ||
    supplierAddress.trim() !== "" ||
    note.trim() !== "";

  const isDirty = useMemo(() => {
    if (!editing) return draftHasContent;
    const currentItems = lines
      .map((line) => [line.productId, line.code, line.name, Number(digitsOnly(line.qty)) || 0, line.costPrice].join("|"))
      .sort();
    const savedItems = editing.items
      .map((item) => [item.productId, item.code, item.name, item.qty, item.costPrice].join("|"))
      .sort();
    return (
      JSON.stringify({
        supplierName: supplierName.trim(),
        supplierPhone: supplierPhone.trim(),
        supplierAddress: supplierAddress.trim(),
        orderDate,
        note: note.trim(),
        items: currentItems,
      }) !==
      JSON.stringify({
        supplierName: editing.supplierName,
        supplierPhone: editing.supplierPhone,
        supplierAddress: editing.supplierAddress,
        orderDate: editing.orderDate,
        note: editing.note,
        items: savedItems,
      })
    );
  }, [draftHasContent, editing, lines, note, orderDate, supplierAddress, supplierName, supplierPhone]);

  const requestReset = () => {
    if (isDirty) {
      setResetOpen(true);
      return;
    }
    resetDraft();
  };

  const requestOpenOrder = (order: PurchaseOrderSummary) => {
    if (isDirty && editing?.id !== order.id) {
      setSwitchOrder(order);
      return;
    }
    void openOrder(order.id);
  };

  const addToList = (product: Product) => {
    if (readOnly) return;
    const outcome = addProduct(linesRef.current, product);
    linesRef.current = outcome.lines;
    setLines(outcome.lines);
    if (outcome.converted) {
      toast("info", `${product.name} sebelumnya barang manual — sekarang memakai produk katalognya.`);
    } else if (outcome.result === "merged") {
      toast("info", `${product.name} sudah ada di daftar — jumlah jadi ${outcome.qty}.`);
    }
  };

  const applyCatalog = (product: Product) => {
    setManualOpen(false);
    addToList(product);
  };

  const addFirstMatch = () => {
    const first = visibleProducts[0];
    if (first) addToList(first);
  };

  const addAllLowStock = () => {
    if (readOnly) return;
    const ids = new Set(linesRef.current.map((line) => line.productId).filter((id): id is number => id !== null));
    const names = new Set(linesRef.current.map((line) => normalizeName(line.name)));
    const pending = lowStock.filter(
      (product) => !ids.has(product.id) && !names.has(normalizeName(product.name)),
    );
    if (pending.length === 0) {
      toast("info", "Semua barang yang perlu dibeli sudah ada di daftar.");
      return;
    }
    const next = pending.reduce((acc, product) => addProduct(acc, product).lines, linesRef.current);
    linesRef.current = next;
    setLines(next);
    toast("success", `${pending.length} barang ditambahkan ke daftar belanja.`);
  };

  const updateQty = (key: string, value: string) => {
    const qty = digitsOnly(value).slice(0, 6);
    setLines((current) => current.map((line) => (line.key === key ? { ...line, qty } : line)));
  };

  const removeLine = (key: string) => {
    if (readOnly) return;
    setLines((current) => current.filter((line) => line.key !== key));
  };

  const openManual = () => {
    setManualName("");
    setManualQty("1");
    setManualCost("");
    setManualError(null);
    setManualOpen(true);
  };

  const submitManual = (event: FormEvent) => {
    event.preventDefault();
    const name = manualName.trim();
    const qty = Number(digitsOnly(manualQty));
    const cost = Number(digitsOnly(manualCost)) || 0;
    if (!name) {
      setManualError("Nama barang wajib diisi.");
      return;
    }
    if (qty <= 0) {
      setManualError("Jumlah barang minimal 1.");
      return;
    }
    const outcome = addManual(linesRef.current, { name, qty, costPrice: cost }, products);
    linesRef.current = outcome.lines;
    setLines(outcome.lines);
    setManualOpen(false);
    if (outcome.matched) {
      toast(
        "info",
        `${outcome.matched.name} ada di katalog, jadi dicatat sebagai produk itu. Stok bertambah saat pesanan diterima.`,
      );
    } else if (outcome.result === "merged") {
      toast("info", `${name} sudah ada di daftar — jumlah jadi ${outcome.qty}.`);
    }
  };

  const openOrder = async (id: number) => {
    setBusyId(id);
    try {
      const order = await purchaseApi.get(id);
      setEditing(order);
      setSupplierName(order.supplierName);
      setSupplierPhone(order.supplierPhone);
      setSupplierAddress(order.supplierAddress);
      setOrderDate(order.orderDate);
      setNote(order.note);
      setLines(draftFromOrder(order, products));
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setBusyId(null);
    }
  };

  const buildInput = () => ({
    supplierName: supplierName.trim(),
    supplierPhone: supplierPhone.trim(),
    supplierAddress: supplierAddress.trim(),
    orderDate,
    note: note.trim(),
    items: lines.map((line) => ({
      productId: line.productId,
      name: line.productId ? undefined : line.name,
      code: line.productId ? undefined : line.code,
      qty: Number(digitsOnly(line.qty)) || 0,
      costPrice: line.costPrice,
    })),
  });

  /// Barang yang diketik manual di daftar belanja dibuatkan produknya, lalu
  /// daftar dimuat ulang supaya barisnya memakai produk tersebut.
  const promoteManualLines = async (saved: PurchaseOrder) => {
    const manualIds = saved.items.filter((item) => item.productId === null).map((item) => item.id);
    if (manualIds.length === 0) return null;
    try {
      const created = await purchaseApi.toProducts(saved.id, manualIds);
      if (created.length > 0) {
        toast(
          "info",
          `${created.length} barang manual ditambahkan ke Produk (${created.map((product) => product.code).join(", ")}). Lengkapi harga jualnya di halaman Produk.`,
        );
      }
    } catch (err) {
      toast("error", humanError(err));
    }
    const productRows = await productsApi.listProducts("").catch(() => null);
    if (productRows) setProducts(productRows.filter((product) => product.active));
    return productRows ?? [];
  };

  const saveDraft = async (printAfter: boolean) => {
    if (editing?.status === "RECEIVED") {
      if (printAfter) printPurchaseOrder(editing, store);
      return;
    }
    if (lines.length === 0) {
      toast("error", "Tambahkan minimal satu barang ke daftar belanja.");
      return;
    }
    if (lines.some((line) => (Number(digitsOnly(line.qty)) || 0) <= 0)) {
      toast("error", "Jumlah setiap barang minimal 1.");
      return;
    }
    setSaving(true);
    try {
      const saved = await purchaseApi.save(editing?.id ?? null, buildInput());
      // Barang manual langsung dicatat sebagai produk agar tinggal dilengkapi
      // (harga jual, kategori, stok minimum) di halaman Produk.
      const created = await promoteManualLines(saved);
      const current = created ? await purchaseApi.get(saved.id).catch(() => saved) : saved;
      setEditing(current);
      setLines(draftFromOrder(current, created ?? products));
      await refreshOrders();
      toast("success", editing ? "Daftar belanja diperbarui." : "Daftar belanja disimpan.");
      if (printAfter) printPurchaseOrder(current, store);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSaving(false);
    }
  };

  const printSaved = async (id: number) => {
    setBusyId(id);
    try {
      const order = await purchaseApi.get(id);
      printPurchaseOrder(order, store);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setBusyId(null);
    }
  };

  const markOrdered = async (order: PurchaseOrderSummary) => {
    setBusyId(order.id);
    try {
      const updated = await purchaseApi.markOrdered(order.id);
      if (editing?.id === order.id) {
        setEditing(updated);
      }
      await refreshOrders();
      toast("success", `${updated.number} ditandai sudah dipesan.`);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setBusyId(null);
    }
  };

  const confirmReceive = async () => {
    if (!receiving) return;
    setConfirmBusy(true);
    try {
      const updated = await purchaseApi.receive(receiving.id);
      if (editing?.id === receiving.id) {
        setEditing(updated);
      }
      // Stok produk sudah berubah di backend; muat ulang agar daftar barang
      // dan penanda stok menipis/habis di halaman ini langsung sesuai.
      const productRows = await productsApi.listProducts("").catch(() => null);
      if (productRows) setProducts(productRows.filter((product) => product.active));
      await refreshOrders();
      toast("success", `Barang dari ${updated.number} sudah masuk stok.`);
      setReceiving(null);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setConfirmBusy(false);
    }
  };

  const confirmDelete = async () => {
    if (!deleting) return;
    setConfirmBusy(true);
    try {
      await purchaseApi.remove(deleting.id);
      if (editing?.id === deleting.id) resetDraft();
      await refreshOrders();
      toast("success", "Daftar belanja dihapus.");
      setDeleting(null);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setConfirmBusy(false);
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Daftar Belanja</h1>
          <p>Susun kebutuhan barang yang habis atau menipis, lalu cetak sebagai surat pesanan supplier.</p>
        </div>
        <div className="page-actions">
          <button type="button" className="btn btn-primary" onClick={requestReset}>
            <IconPlus size={15} /> Daftar baru
          </button>
          <button type="button" className="btn btn-secondary" onClick={load} disabled={loading}>
            <IconRefresh size={15} /> Muat ulang
          </button>
        </div>
      </header>

      <div className="purchase-layout">
        <div className="purchase-main">
          <section className="card">
            <div className="card-head purchase-card-head">
              <div>
                <h2>Pilih Barang</h2>
                <p className="card-subtitle">Cari lebih dulu, lalu klik barang untuk menambah. Klik lagi untuk menambah jumlah.</p>
              </div>
              <button type="button" className="btn btn-secondary btn-sm" onClick={openManual} disabled={readOnly}>
                <IconPlus size={14} /> Barang manual
              </button>
            </div>
            <div className="card-pad purchase-toolbar">
              <div className="search-box">
                <IconSearch size={15} />
                <input
                  className="input"
                  aria-label="Cari barang"
                  placeholder="Cari nama atau kode barang..."
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" && search.trim() !== "") {
                      event.preventDefault();
                      addFirstMatch();
                    }
                  }}
                />
              </div>
              <div className="purchase-toolbar-end">
                <div className="filter-pills">
                  <button type="button" className={mode === "low" ? "active" : ""} onClick={() => setMode("low")}>
                    Perlu Dibeli ({lowStock.length})
                  </button>
                  {lines.length > 0 ? (
                    <button type="button" className={mode === "list" ? "active" : ""} onClick={() => setMode("list")}>
                      Sudah di Daftar ({lines.length})
                    </button>
                  ) : null}
                  <button type="button" className={mode === "all" ? "active" : ""} onClick={() => setMode("all")}>
                    Semua Produk
                  </button>
                </div>
                {mode === "low" && lowStock.length > 0 ? (
                  <button type="button" className="btn btn-soft btn-sm" onClick={addAllLowStock} disabled={readOnly}>
                    <IconPackagePlus size={14} /> Tambah semua
                  </button>
                ) : null}
              </div>
            </div>
            {search.trim() !== "" && !loading && !loadError ? (
              <p className="purchase-hint">
                <span>{visibleProducts.length} barang cocok dengan “{search.trim()}”</span>
                {visibleProducts.length > 0 && !readOnly ? (
                  <span className="purchase-hint-keys">Enter menambah yang teratas</span>
                ) : null}
              </p>
            ) : null}
            {loading ? (
              <div className="loading-row"><span className="spinner" /> Memuat produk...</div>
            ) : loadError ? (
              <ErrorState title="Data produk gagal dimuat" description={loadError} onRetry={load} />
            ) : visibleProducts.length === 0 ? (
              <EmptyState
                icon={<IconPackage size={28} />}
                title={
                  mode === "low"
                    ? "Tidak ada barang yang perlu dibeli"
                    : mode === "list"
                      ? "Belum ada barang di daftar"
                      : "Produk tidak ditemukan"
                }
                description={
                  mode === "low"
                    ? "Semua stok masih di atas batas minimum. Pilih Semua Produk untuk menambah barang lain."
                    : mode === "list"
                      ? "Tambahkan barang dari Perlu Dibeli atau Semua Produk."
                      : "Coba kata kunci lain, atau tambahkan barang manual bila belum ada di katalog."
                }
              />
            ) : (
              <div className="purchase-product-grid">
                {visibleProducts.map((product) => {
                  const badge = stockBadge(product);
                  const selectedLine = lines.find((line) => line.productId === product.id);
                  const selected = Boolean(selectedLine);
                  return (
                    <button
                      key={product.id}
                      type="button"
                      className={`purchase-product ${badge.level === "habis" ? "out" : ""} ${selected ? "selected" : ""}`}
                      onClick={() => addToList(product)}
                      disabled={readOnly}
                      aria-pressed={selected}
                      title={
                        selected
                          ? `Sudah ${selectedLine?.qty} pcs di daftar. Klik untuk menambah jumlah.`
                          : "Tambah ke daftar belanja"
                      }
                    >
                      <div className="purchase-product-top">
                        <span className={`badge ${badge.className}`}>{badge.label}</span>
                        {selected ? (
                          <span className="purchase-selected">
                            <IconCheck size={13} />
                            <span>{selectedLine?.qty}</span>
                          </span>
                        ) : (
                          <IconPlus size={15} />
                        )}
                      </div>
                      <p className="purchase-product-name">{product.name}</p>
                      {product.secondName ? (
                        <p className="purchase-product-alt" title={product.secondName}>{product.secondName}</p>
                      ) : null}
                      <p className="purchase-product-code">{product.code}</p>
                      <div className="purchase-product-foot">
                        <span>
                          {selected
                            ? `Di daftar: ${selectedLine?.qty} · stok ${product.stock}`
                            : `Stok ${product.stock} · Min ${product.minStock}`}
                        </span>
                        <strong>{formatRupiah(product.costPrice)}</strong>
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </section>
        </div>

        <aside className="purchase-panel">
          <section className="card purchase-editor" aria-labelledby="purchase-editor-title">
            <div className="purchase-editor-head">
              <div className="purchase-editor-title">
                <p className="purchase-editor-eyebrow">{editing ? "Daftar tersimpan" : "Daftar baru"}</p>
                <h2 id="purchase-editor-title">{editing ? editing.number : "Daftar Belanja"}</h2>
              </div>
              {editing ? (
                <span className={`badge ${isDirty ? "badge-warning" : statusClass(editing.status)}`}>
                  {isDirty ? "Belum disimpan" : PURCHASE_STATUS_LABEL[editing.status]}
                </span>
              ) : (
                <span className={`badge ${lines.length === 0 ? "badge-neutral" : "badge-brand"}`}>
                  {lines.length === 0 ? "Belum ada barang" : "Belum disimpan"}
                </span>
              )}
            </div>

            {readOnly ? (
              <div className="purchase-readonly">
                <IconAlert size={15} />
                <span>Daftar ini sudah diterima. Isinya tidak bisa diubah, tetapi masih bisa dicetak.</span>
              </div>
            ) : null}

            <div className="purchase-editor-body">
              <div className="purchase-lines-head">
                <span>Barang yang dibeli</span>
                <span className="muted">{lines.length} jenis · {totalQty} pcs</span>
              </div>

              {lines.length > 0 ? (
                <div className="purchase-draft-search">
                  <div className="search-box">
                    <IconSearch size={14} />
                    <input
                      className="input"
                      aria-label="Cek barang di daftar belanja"
                      placeholder="Cek barang di daftar ini..."
                      value={draftSearch}
                      onChange={(event) => setDraftSearch(event.target.value)}
                    />
                  </div>
                  {draftSearch.trim() !== "" ? (
                    <span className="purchase-draft-count">
                      {visibleLines.length === 0 ? "Tidak ada" : `${visibleLines.length} cocok`}
                    </span>
                  ) : null}
                </div>
              ) : null}

              <div className="purchase-lines">
                {lines.length === 0 ? (
                  <div className="pos-empty">
                    Belum ada barang. Pilih dari daftar barang atau tambahkan barang manual.
                  </div>
                ) : visibleLines.length === 0 ? (
                  <div className="purchase-draft-empty">
                    <p>Tidak ada barang dengan “{draftSearch.trim()}” di daftar ini, jadi aman ditambahkan.</p>
                    {draftCatalogMatch ? (
                      <button
                        type="button"
                        className="btn btn-soft btn-sm"
                        onClick={() => {
                          if (!draftCatalogMatch) return;
                          applyCatalog(draftCatalogMatch);
                          setDraftSearch("");
                        }}
                      >
                        <IconPlus size={14} /> Tambah {draftCatalogMatch.name}
                      </button>
                    ) : null}
                    <button type="button" className="btn btn-ghost btn-sm" onClick={() => setDraftSearch("")}>
                      Tampilkan semua barang
                    </button>
                  </div>
                ) : (
                  visibleLines.map((line) => (
                    <div className="purchase-line" key={line.key}>
                      <div className="purchase-line-top">
                        <div className="purchase-line-info">
                          <p>{line.name}</p>
                          <span>
                            {line.code || "Manual"}
                            {line.stock !== null ? ` · stok ${line.stock}` : ""}
                          </span>
                        </div>
                        {!readOnly ? (
                          <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => removeLine(line.key)} title="Hapus barang" aria-label={`Hapus ${line.name}`}>
                            <IconX size={14} />
                          </button>
                        ) : null}
                      </div>
                      <div className="purchase-line-bottom">
                        <label className="purchase-qty">
                          <span>Qty</span>
                          <input
                            className="input"
                            inputMode="numeric"
                            value={line.qty}
                            onChange={(event) => updateQty(line.key, event.target.value)}
                            disabled={readOnly}
                            aria-label={`Jumlah ${line.name}`}
                          />
                        </label>
                        <div className="purchase-line-price">
                          <span>{formatRupiah(line.costPrice)}</span>
                          <strong>{formatRupiah(lineTotal(line))}</strong>
                        </div>
                      </div>
                    </div>
                  ))
                )}
              </div>

              <div className="purchase-lines-head purchase-form-head">
                <span>Detail supplier</span>
                <span className="muted">Untuk surat pesanan</span>
              </div>

              <div className="purchase-form">
                <label className="field">
                  <span>Nama supplier</span>
                  <input className="input" name="supplierName" autoComplete="organization" value={supplierName} onChange={(event) => setSupplierName(event.target.value)} placeholder="Contoh: CV Sumber Jaya" disabled={readOnly} />
                </label>
                <div className="purchase-form-row">
                  <label className="field">
                    <span>Telepon supplier</span>
                    <input className="input" name="supplierPhone" type="tel" autoComplete="tel" value={supplierPhone} onChange={(event) => setSupplierPhone(event.target.value)} placeholder="Opsional" disabled={readOnly} />
                  </label>
                  <label className="field">
                    <span>Tanggal pesanan</span>
                    <input className="input" name="orderDate" type="date" value={orderDate} onChange={(event) => setOrderDate(event.target.value)} disabled={readOnly} />
                  </label>
                </div>
                <label className="field">
                  <span>Alamat supplier</span>
                  <textarea className="textarea" value={supplierAddress} onChange={(event) => setSupplierAddress(event.target.value)} placeholder="Opsional" rows={2} disabled={readOnly} />
                </label>
                <label className="field">
                  <span>Catatan</span>
                  <textarea className="textarea" value={note} onChange={(event) => setNote(event.target.value)} placeholder="Contoh: Mohon dikirim sebelum akhir minggu" rows={2} disabled={readOnly} />
                </label>
              </div>
            </div>

            <div className="purchase-total-box">
              <div className="cart-total-row">
                <span>Jumlah barang</span>
                <strong>{totalQty} pcs</strong>
              </div>
              <div className="cart-total-row">
                <span>Total estimasi</span>
                <strong>{formatRupiah(total)}</strong>
              </div>
              <p className="field-help">Harga memakai harga beli produk. Barang manual memakai harga yang diisi.</p>
            </div>

            <div className="purchase-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => void saveDraft(false)}
                disabled={saving || readOnly || lines.length === 0}
              >
                {saving ? "Menyimpan..." : "Simpan daftar"}
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => void saveDraft(true)}
                disabled={saving || lines.length === 0 || (readOnly && !editing)}
              >
                <IconPrint size={15} /> {saving ? "Memproses..." : "Cetak surat pesanan"}
              </button>
            </div>
          </section>
        </aside>
      </div>

      <section className="card purchase-history" aria-labelledby="purchase-history-title">
        <div className="card-head">
          <div>
            <h2 id="purchase-history-title">Riwayat Daftar Belanja</h2>
            <p className="card-subtitle">Daftar yang sudah disimpan bisa dibuka, dicetak ulang, atau diterima stoknya.</p>
          </div>
          <button type="button" className="btn btn-ghost btn-icon" onClick={() => void refreshOrders()} title="Muat ulang riwayat" aria-label="Muat ulang riwayat">
            <IconRefresh size={15} />
          </button>
        </div>
            {orders.length === 0 ? (
              <EmptyState
                icon={<IconPackagePlus size={28} />}
                title="Belum ada daftar belanja"
                description="Tambahkan barang di atas, lalu simpan atau cetak surat pesanan."
              />
            ) : (
              <div className="table-wrap">
                <table className="data-table purchases-table" aria-labelledby="purchase-history-title">
                  <caption className="sr-only">Riwayat daftar belanja yang sudah disimpan</caption>
                  <thead>
                    <tr>
                      <th>No. Pesanan</th>
                      <th>Tanggal</th>
                      <th>Supplier</th>
                      <th className="num">Item</th>
                      <th className="num">Estimasi</th>
                      <th>Status</th>
                      <th className="actions">Aksi</th>
                    </tr>
                  </thead>
                  <tbody>
                    {orders.map((order) => (
                      <tr key={order.id}>
                        <td className="purchase-history-number">
                          <button type="button" className="card-link mono" onClick={() => requestOpenOrder(order)} disabled={busyId === order.id}>
                            {order.number}
                          </button>
                          <p className="small muted">Dibuat {formatDateTime(order.createdAt)}</p>
                        </td>
                        <td className="nowrap purchase-history-date">{formatDate(order.orderDate)}</td>
                        <td className="purchase-history-supplier">{order.supplierName || <span className="muted">Belum diisi</span>}</td>
                        <td className="num purchase-history-items">{order.itemCount} jenis</td>
                        <td className="num purchase-history-total">{formatRupiah(order.total)}</td>
                        <td className="purchase-history-status">
                          <span className={`badge ${statusClass(order.status)}`}>{PURCHASE_STATUS_LABEL[order.status]}</span>
                        </td>
                        <td className="actions purchase-row-actions purchase-history-actions">
                          <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => requestOpenOrder(order)} disabled={busyId === order.id} title="Buka daftar" aria-label={`Buka daftar ${order.number}`}>
                            <IconEdit size={14} />
                          </button>
                          <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => void printSaved(order.id)} disabled={busyId === order.id} title="Cetak surat pesanan" aria-label={`Cetak ulang surat pesanan ${order.number}`}>
                            <IconPrint size={14} />
                          </button>
                          {order.status === "DRAFT" ? (
                            <button type="button" className="btn btn-secondary btn-sm purchase-row-status-action" onClick={() => void markOrdered(order)} disabled={busyId === order.id}>
                              <IconCheck size={14} /> Tandai dipesan
                            </button>
                          ) : null}
                          {order.status === "ORDERED" ? (
                            <button type="button" className="btn btn-primary btn-sm purchase-row-status-action" onClick={() => setReceiving(order)} disabled={busyId === order.id}>
                              <IconPackagePlus size={14} /> Barang datang
                            </button>
                          ) : null}
                          {order.status !== "RECEIVED" ? (
                            <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => setDeleting(order)} disabled={busyId === order.id} title="Hapus daftar" aria-label="Hapus daftar" style={{ color: "var(--red)" }}>
                              <IconTrash size={14} />
                            </button>
                          ) : null}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>

      <Modal
        open={manualOpen}
        title="Tambah barang manual"
        subtitle="Untuk barang yang belum ada di katalog atau belum memiliki kode."
        onClose={() => setManualOpen(false)}
      >
        <form onSubmit={submitManual} className="stack">
          <label className="field">
            <span>Nama barang</span>
            <input className="input" value={manualName} onChange={(event) => setManualName(event.target.value)} placeholder="Contoh: Oli mesin 1 liter" autoFocus data-modal-initial />
          </label>
          {manualMatch ? (
            <p className="purchase-match">
              Nama ini sama dengan produk katalog <strong>{manualMatch.name}</strong> ({manualMatch.code}), jadi dicatat sebagai
              produk itu. Stoknya bertambah saat pesanan diterima.
            </p>
          ) : manualDuplicate ? (
            <p className="purchase-match">
              Nama ini sudah ada di daftar. Jumlahnya digabung ke baris yang ada, bukan ditambah sebagai baris baru.
            </p>
          ) : manualSuggestions.length > 0 ? (
            <div className="purchase-suggest">
              <p className="purchase-suggest-label">Mungkin barang ini sudah ada di katalog:</p>
              {manualSuggestions.map((product) => (
                <button key={product.id} type="button" className="btn btn-soft btn-sm" onClick={() => applyCatalog(product)}>
                  {product.name}
                </button>
              ))}
            </div>
          ) : null}
          <div className="form-grid">
            <label className="field">
              <span>Jumlah</span>
              <input className="input" inputMode="numeric" value={manualQty} onChange={(event) => setManualQty(digitsOnly(event.target.value).slice(0, 6))} />
            </label>
            <label className="field">
              <span>Harga estimasi</span>
              <input className="input" inputMode="numeric" value={manualCost} onChange={(event) => setManualCost(digitsOnly(event.target.value).slice(0, 12))} placeholder="0" />
            </label>
          </div>
          <p className="field-help">Barang manual tidak menambah stok produk saat barang datang. Begitu barangnya masuk katalog, pakai produknya supaya stok ikut bertambah.</p>
          {manualError ? <p className="error">{manualError}</p> : null}
          <div className="form-actions">
            <button type="button" className="btn btn-secondary" onClick={() => setManualOpen(false)}>Batal</button>
            <button type="submit" className="btn btn-primary"><IconPlus size={14} /> Tambahkan</button>
          </div>
        </form>
      </Modal>

      <ConfirmDialog
        open={switchOrder !== null}
        title="Buka daftar lain?"
        description={
          switchOrder
            ? `Perubahan pada ${editing ? editing.number : "daftar yang sedang disusun"} belum disimpan dan akan hilang.`
            : ""
        }
        confirmLabel="Buka daftar"
        cancelLabel="Tetap di sini"
        busy={false}
        onConfirm={() => {
          const next = switchOrder;
          setSwitchOrder(null);
          if (next) void openOrder(next.id);
        }}
        onClose={() => setSwitchOrder(null)}
      />

      <ConfirmDialog
        open={resetOpen}
        title="Buang daftar dari layar?"
        description="Barang, supplier, dan catatan yang belum disimpan akan hilang. Daftar yang sudah tersimpan tetap ada di riwayat."
        confirmLabel="Buang dari layar"
        cancelLabel="Tetap di sini"
        busy={false}
        onConfirm={() => {
          resetDraft();
          setResetOpen(false);
        }}
        onClose={() => setResetOpen(false)}
      />

      <ConfirmDialog
        open={receiving !== null}
        title="Barang sudah datang?"
        description={
          receiving
            ? `Stok produk pada ${receiving.number} akan otomatis bertambah sesuai jumlah pesanan. Tindakan ini tidak bisa dibatalkan.`
            : ""
        }
        confirmLabel="Ya, tambah stok"
        cancelLabel="Belum"
        tone="primary"
        busy={confirmBusy}
        onConfirm={() => void confirmReceive()}
        onClose={() => setReceiving(null)}
      />

      <ConfirmDialog
        open={deleting !== null}
        title="Hapus daftar belanja?"
        description={deleting ? `${deleting.number} akan dihapus permanen. Stok tidak berubah.` : ""}
        confirmLabel="Hapus"
        busy={confirmBusy}
        onConfirm={() => void confirmDelete()}
        onClose={() => setDeleting(null)}
      />
    </div>
  );
}