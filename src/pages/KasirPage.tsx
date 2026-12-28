import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { customersApi, type Customer } from "../customers";
import {
  IconBanknote,
  IconCard,
  IconCart,
  IconCheck,
  IconCustomer,
  IconDownload,
  IconPackagePlus,
  IconPrint,
  IconQr,
  IconSearch,
  IconTransfer,
  IconTrash,
  IconX,
  IconMinus,
  IconPlus,
  IconClock,
} from "../icons";
import { formatRupiah, stockLevel } from "../products";
import { matchesSearch, productSearchScore } from "../search";
import {
  PAYMENT_LABEL,
  salesApi,
  type CashierProduct,
  type PaymentMethod,
  type Sale,
  type SaleDraft,
} from "../sales";
import {
  addManual as addManualLine,
  addProduct as addProductLine,
  changeManualPrice,
  changeQty as changeQtyLine,
  checkoutItems,
  draftItems,
  draftTitle,
  restoreDraft,
  totals,
  unpricedManualCount as countUnpricedManual,
  type CartEntry,
} from "../cart";
import { ConfirmDialog, ErrorState, Modal, digitsOnly, formatDateTime, useBackButton, useToast } from "../ui";
import { humanError } from "../errors";
import { ReceiptView } from "../Receipt";
import { saleReceiptBlocks } from "../receiptBlocks";
import { receiptFileName, saveReceiptPng } from "../receiptSave";
import { settingsApi, type Settings } from "../settings";

type ManualForm = { name: string; price: string; qty: string };

export default function KasirPage() {
  const toast = useToast();
  const [products, setProducts] = useState<CashierProduct[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState<number | "all">("all");
  const [cart, setCart] = useState<CartEntry[]>([]);
  const [discount, setDiscount] = useState("0");
  const [showPayment, setShowPayment] = useState(false);
  const [showManual, setShowManual] = useState(false);
  const [mobileCartOpen, setMobileCartOpen] = useState(false);
  const [manual, setManual] = useState<ManualForm>({ name: "", price: "", qty: "1" });
  const [submitting, setSubmitting] = useState(false);
  const [receipt, setReceipt] = useState<Sale | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [savingPng, setSavingPng] = useState(false);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<SaleDraft[]>([]);
  const [showDrafts, setShowDrafts] = useState(false);
  const [showSaveDraft, setShowSaveDraft] = useState(false);
  const [draftTitleInput, setDraftTitleInput] = useState("");
  const [savingDraft, setSavingDraft] = useState(false);
  const [resumingDraft, setResumingDraft] = useState(false);
  const [deleteDraftTarget, setDeleteDraftTarget] = useState<SaleDraft | null>(null);
  const [deletingDraft, setDeletingDraft] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  // Penjaga klik ganda: state `submitting` baru terbaca setelah render ulang,
  // jadi dua ketukan cepat pada tombol Bayar tidak boleh membuat dua transaksi.
  const checkoutBusyRef = useRef(false);
  useBackButton(mobileCartOpen, () => setMobileCartOpen(false));

  const loadDrafts = useCallback(() => {
    salesApi
      .listDrafts()
      .then(setDrafts)
      .catch(() => undefined);
  }, []);

  const loadProducts = useCallback(() => {
    setLoading(true);
    setLoadError(null);
    salesApi
      .listCashierProducts("")
      .then((rows) => setProducts(rows))
      .catch((err) => {
        const message = humanError(err);
        setLoadError(message);
      })
      .finally(() => setLoading(false));
  }, [toast]);

  useEffect(() => {
    loadProducts();
    loadDrafts();
    customersApi.list("").then(setCustomers).catch(() => undefined);
    settingsApi.get().then(setSettings).catch(() => undefined);
  }, [loadDrafts, loadProducts]);

  useEffect(() => {
    searchRef.current?.focus();
  }, []);

  const categories = useMemo(() => {
    const map = new Map<number, string>();
    for (const product of products) {
      if (product.categoryId) {
        map.set(product.categoryId, product.categoryName ?? "Kategori");
      }
    }
    return [...map.entries()].sort((a, b) => a[1].localeCompare(b[1]));
  }, [products]);

  const filtered = useMemo(() => {
    const query = search.trim();
    return products
      .filter(
        (product) =>
          (category === "all" || product.categoryId === category) && matchesSearch(product, query),
      )
      .sort((a, b) => {
        // Pencocokan terbaik (kode/barcode atau nama yang persis) selalu di
        // atas agar Enter menambahkan barang yang memang dicari.
        if (!query) return 0;
        const scoreA = productSearchScore(a, query) ?? 0;
        const scoreB = productSearchScore(b, query) ?? 0;
        return scoreA - scoreB || a.name.localeCompare(b.name, "id");
      });
  }, [products, search, category]);

  const { subtotal, discount: discountValue, total } = totals(cart, discount);
  const unpricedManualCount = countUnpricedManual(cart);

  useEffect(() => {
    if (!mobileCartOpen) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setMobileCartOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mobileCartOpen]);

  const addProduct = (product: CashierProduct, reseller: boolean) => {
    const preview = addProductLine(cart, product, reseller);
    if (preview.kind === "ignored") return;
    if (preview.kind === "rejected") toast("error", preview.message);
    // Keputusan dari render ini untuk pesan, penulisan dari state terbaru agar
    // pemindaian beruntun tidak saling menimpa.
    setCart((current) => {
      const outcome = addProductLine(current, product, reseller);
      return outcome.kind === "changed" ? outcome.cart : current;
    });
    setSearch("");
    searchRef.current?.focus();
  };

  const changeQty = (key: string, delta: number) => {
    const preview = changeQtyLine(cart, key, delta);
    if (preview.message) toast("error", preview.message);
    setCart((current) => changeQtyLine(current, key, delta).cart);
  };

  const addManual = () => {
    const price = Number(digitsOnly(manual.price)) || 0;
    const qty = Number(digitsOnly(manual.qty)) || 0;
    const now = Date.now();
    const input = { name: manual.name, price, qty };
    const outcome = addManualLine(cart, input, now);
    if (outcome.kind === "rejected") {
      toast("error", outcome.message);
      return;
    }
    setCart((current) => {
      const next = addManualLine(current, input, now);
      return next.kind === "changed" ? next.cart : current;
    });
    setManual({ name: "", price: "", qty: "1" });
    setShowManual(false);
    if (price <= 0) {
      toast("info", "Item manual ditambahkan. Isi harganya langsung di keranjang.");
    }
  };

  const updateManualPrice = (key: string, raw: string) => {
    const price = Number(digitsOnly(raw)) || 0;
    setCart((current) => changeManualPrice(current, key, price));
  };

  function openSaveDraft() {
    if (cart.length === 0) return;
    setDraftTitleInput(draftTitle(cart));
    setShowSaveDraft(true);
  }

  async function saveDraft() {
    if (savingDraft || cart.length === 0) return;
    setSavingDraft(true);
    try {
      await salesApi.saveDraft({
        title: draftTitleInput.trim(),
        discount: discountValue,
        items: draftItems(cart),
      });
      setShowSaveDraft(false);
      setDraftTitleInput("");
      setCart([]);
      setDiscount("0");
      setMobileCartOpen(false);
      loadDrafts();
      toast("success", "Draft disimpan. Keranjang kosong siap untuk transaksi baru.");
      searchRef.current?.focus();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSavingDraft(false);
    }
  }

  async function resumeDraft(draft: SaleDraft) {
    if (resumingDraft || savingDraft) return;
    setResumingDraft(true);
    const hadCart = cart.length > 0;
    try {
      if (hadCart) {
        await salesApi.saveDraft({
          title: draftTitle(cart),
          discount: discountValue,
          items: draftItems(cart),
        });
      }

      let latest = products;
      try {
        latest = await salesApi.listCashierProducts("");
        setProducts(latest);
      } catch {
        // Tetap lanjutkan dengan daftar produk yang sudah ada.
      }

      const {
        cart: restored,
        missing,
        lowStock,
        repriced,
      } = restoreDraft(draft.items, latest, Date.now());

      await salesApi.deleteDraft(draft.id);
      const { subtotal: restoredSubtotal } = totals(restored, 0);
      setCart(restored);
      setDiscount(String(Math.min(draft.discount, restoredSubtotal)));
      setShowDrafts(false);
      setMobileCartOpen(false);
      loadDrafts();

      if (missing.length > 0) {
        toast("error", `Produk tidak tersedia: ${missing.join(", ")}. Hapus item tersebut dari keranjang.`);
      }
      if (lowStock.length > 0) {
        toast("error", `Stok tidak cukup untuk: ${lowStock.join(", ")}. Periksa jumlah item.`);
      }
      if (repriced) {
        toast("info", "Harga produk disesuaikan dengan harga terbaru.");
      }
      toast(
        "success",
        hadCart
          ? "Draft dilanjutkan. Keranjang sebelumnya otomatis disimpan sebagai draft."
          : "Draft dilanjutkan.",
      );
      searchRef.current?.focus();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setResumingDraft(false);
    }
  }

  function requestDeleteDraft(draft: SaleDraft) {
    setShowDrafts(false);
    setDeleteDraftTarget(draft);
  }

  function cancelDeleteDraft() {
    setDeleteDraftTarget(null);
    setShowDrafts(true);
  }

  async function confirmDeleteDraft() {
    if (!deleteDraftTarget || deletingDraft) return;
    setDeletingDraft(true);
    try {
      await salesApi.deleteDraft(deleteDraftTarget.id);
      setDeleteDraftTarget(null);
      loadDrafts();
      setShowDrafts(true);
      toast("success", "Draft dihapus.");
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setDeletingDraft(false);
    }
  }

  const openPayment = useCallback(() => {
    if (cart.length === 0) return;
    if (unpricedManualCount > 0) {
      toast("error", "Isi harga item manual di keranjang sebelum membuat pesanan.");
      return;
    }
    setMobileCartOpen(false);
    setShowPayment(true);
  }, [cart.length, toast, unpricedManualCount]);

  useEffect(() => {
    if (cart.length === 0) setMobileCartOpen(false);
  }, [cart.length]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      const typing = ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
      if (event.key === "F2" || (event.key === "/" && !typing)) {
        event.preventDefault();
        searchRef.current?.focus();
      }
      if (
        event.key === "F9" &&
        !showPayment &&
        !receipt &&
        !showDrafts &&
        !showSaveDraft &&
        !deleteDraftTarget
      ) {
        event.preventDefault();
        openPayment();
      }
      if (event.key === "Escape" && !showPayment && !showManual) {
        if (mobileCartOpen) setMobileCartOpen(false);
        else setSearch("");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    deleteDraftTarget,
    mobileCartOpen,
    openPayment,
    receipt,
    showDrafts,
    showManual,
    showPayment,
    showSaveDraft,
  ]);

  async function checkout(payload: {
    amount: number;
    customerId: number | null;
    method: PaymentMethod;
  }) {
    if (checkoutBusyRef.current) return;
    checkoutBusyRef.current = true;
    setSubmitting(true);
    try {
      const sale = await salesApi.checkout({
        items: checkoutItems(cart),
        discount: discountValue,
        paid: payload.amount,
        method: payload.method,
        customerId: payload.customerId,
        note: "",
      });
      setShowPayment(false);
      setReceipt(sale);
      setCart([]);
      setDiscount("0");
      loadProducts();
      toast("success", `Transaksi ${sale.invoice} tersimpan.`);
      if (settings?.autoPrint) {
        salesApi.printReceipt(sale.id).catch((err) => {
          toast("error", `Transaksi tersimpan, tetapi struk gagal dicetak. ${humanError(err)}`);
        });
      }
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      checkoutBusyRef.current = false;
      setSubmitting(false);
    }
  }

  async function printReceipt(sale: Sale) {
    try {
      await salesApi.printReceipt(sale.id);
      toast("success", "Struk dikirim ke printer.");
    } catch (err) {
      toast("error", humanError(err));
    }
  }

  async function savePng(sale: Sale) {
    setSavingPng(true);
    try {
      const fileName = receiptFileName(sale.invoice);
      const saved = await saveReceiptPng(saleReceiptBlocks(sale, settings), fileName);
      if (saved) toast("success", `Struk disimpan sebagai ${fileName}.`);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSavingPng(false);
    }
  }

  return (
    <div className="pos-layout">
      <section className="pos-main">
        <div className="pos-tools">
          <div className="search-box">
            <IconSearch size={15} />
            <input
              ref={searchRef}
              className="input"
              aria-label="Cari nama atau SKU produk"
              placeholder="Cari nama / SKU produk... (tekan / atau F2)"
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              onKeyDown={(event) => {
                // Kolom kosong tidak boleh menambah produk pertama hanya karena
                // Enter ditekan (mis. sisa ketukan scanner barcode).
                if (event.key === "Enter" && search.trim() !== "" && filtered[0]) {
                  event.preventDefault();
                  addProduct(filtered[0], false);
                }
              }}
            />
          </div>
          <button type="button" className="btn btn-secondary" onClick={() => setShowDrafts(true)}>
            <IconClock size={15} /> Draft{drafts.length > 0 ? ` (${drafts.length})` : ""}
          </button>
          <button type="button" className="btn btn-secondary" onClick={() => setShowManual(true)}>
            <IconPackagePlus size={15} /> Item Manual
          </button>
        </div>

        <div className="filter-pills pos-categories">
          <button type="button" className={category === "all" ? "active" : ""} onClick={() => setCategory("all")}>
            Semua
          </button>
          {categories.map(([id, name]) => (
            <button
              type="button"
              key={id}
              className={category === id ? "active" : ""}
              onClick={() => setCategory(id)}
            >
              {name}
            </button>
          ))}
        </div>

        <div className="product-grid-wrap">
          {loading ? (
            <div className="loading-row"><span className="spinner" /> Memuat produk...</div>
          ) : loadError ? (
            <ErrorState title="Produk gagal dimuat" description={loadError} onRetry={loadProducts} />
          ) : filtered.length === 0 ? (
            <div className="pos-empty">Produk tidak ditemukan.</div>
          ) : (
            <div className="product-grid">
              {filtered.map((product) => {
                const level = stockLevel(product);
                return (
                  <div key={product.id} className={`product-tile ${level === "habis" ? "out" : ""}`}>
                    {product.image ? (
                      <img className="pt-image" src={product.image} alt={product.name} />
                    ) : null}
                    <p className="pt-name" title={product.name}>{product.name}</p>
                    {product.secondName ? (
                      <p className="pt-alt" title={product.secondName}>{product.secondName}</p>
                    ) : null}
                    <div className="pt-meta">
                      <span>{product.code}</span>
                      <span className={`stock-${level}`}>{product.stock} stok</span>
                    </div>
                    {level === "habis" ? (
                      <div className="out-label">Stok habis</div>
                    ) : (
                      <div className="pt-buttons">
                        <button type="button" className="price-btn normal" onClick={() => addProduct(product, false)}>
                          <span>Normal</span>
                          <span>{formatRupiah(product.sellPrice)}</span>
                        </button>
                        {product.resellerPrice != null ? (
                          <button type="button" className="price-btn reseller" onClick={() => addProduct(product, true)}>
                            <span>Reseller</span>
                            <span>{formatRupiah(product.resellerPrice)}</span>
                          </button>
                        ) : null}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </section>

      {mobileCartOpen ? (
        <button
          type="button"
          className="mobile-cart-backdrop backdrop-dismiss"
          onClick={() => setMobileCartOpen(false)}
          aria-label="Tutup keranjang"
          tabIndex={-1}
        />
      ) : null}

      <aside id="cart-panel" className={`cart-panel ${mobileCartOpen ? "mobile-open" : ""}`} aria-label="Keranjang">
        <div className="cart-head">
          <IconCart size={15} />
          <h2>Keranjang</h2>
          <span className="badge badge-neutral">{cart.reduce((sum, entry) => sum + entry.qty, 0)} item</span>
          {cart.length > 0 ? (
            <button
              type="button"
              className="btn btn-ghost btn-icon btn-sm"
              style={{ marginLeft: "auto" }}
              onClick={() => setCart([])}
              title="Kosongkan keranjang"
              aria-label="Kosongkan keranjang"
            >
              <IconTrash size={14} />
            </button>
          ) : null}
          <button
            type="button"
            className="btn btn-ghost btn-icon btn-sm cart-mobile-close"
            onClick={() => setMobileCartOpen(false)}
            aria-label="Tutup keranjang"
          >
            <IconX size={15} />
          </button>
        </div>
        <div className="cart-list">
          {cart.length === 0 ? (
            <div className="pos-empty">
              <IconCart size={26} />
              <p style={{ marginTop: "0.5rem" }}>Keranjang kosong.</p>
              <p>Pilih produk untuk mulai transaksi.</p>
            </div>
          ) : (
            cart.map((entry) => (
              <div className="cart-item" key={entry.key}>
                <div className="cart-item-top">
                  <div style={{ minWidth: 0 }}>
                    <p className="cart-item-name">{entry.name}</p>
                    {entry.productId === null ? (
                      <div className="cart-price-edit">
                        <span>Harga</span>
                        <input
                          className={`input cart-price-input ${entry.price <= 0 ? "missing" : ""}`}
                          aria-label={`Harga ${entry.name}`}
                          inputMode="numeric"
                          value={entry.price ? entry.price.toLocaleString("id-ID") : ""}
                          placeholder="Isi harga"
                          onChange={(event) => updateManualPrice(entry.key, event.target.value)}
                          onFocus={(event) => event.currentTarget.select()}
                        />
                      </div>
                    ) : (
                      <p className="cart-item-price">
                        {formatRupiah(entry.price)}
                        {entry.reseller ? <span className="tag" style={{ marginLeft: 4 }}>Reseller</span> : null}
                      </p>
                    )}
                  </div>
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon btn-sm"
                    onClick={() => setCart((current) => current.filter((item) => item.key !== entry.key))}
                    aria-label={`Hapus ${entry.name}`}
                  >
                    <IconX size={13} />
                  </button>
                </div>
                <div className="cart-item-bottom">
                  <div className="qty-controls">
                    <button type="button" className="qty-btn" onClick={() => changeQty(entry.key, -1)} aria-label="Kurangi">
                      <IconMinus size={12} />
                    </button>
                    <span className="qty-value">{entry.qty}</span>
                    <button type="button" className="qty-btn" onClick={() => changeQty(entry.key, 1)} aria-label="Tambah">
                      <IconPlus size={12} />
                    </button>
                  </div>
                  <span className="cart-item-total">{formatRupiah(entry.price * entry.qty)}</span>
                </div>
              </div>
            ))
          )}
        </div>
        <div className="cart-foot">
          <div className="row-between">
            <span className="small muted">Diskon</span>
            <input
              className="input"
              style={{ maxWidth: 130, minHeight: 32, textAlign: "right" }}
              inputMode="numeric"
              value={discount}
              onChange={(event) => setDiscount(digitsOnly(event.target.value))}
              placeholder="0"
              aria-label="Diskon"
            />
          </div>
          <div className="row-between small muted">
            <span>Subtotal</span>
            <span>{formatRupiah(subtotal)}</span>
          </div>
          <div className="cart-total-row">
            <span>Grand Total</span>
            <strong>{formatRupiah(total)}</strong>
          </div>
          <button
            type="button"
            className="btn btn-secondary btn-block"
            disabled={cart.length === 0}
            onClick={openSaveDraft}
          >
            <IconClock size={15} /> Simpan Draft
          </button>
          {unpricedManualCount > 0 ? (
            <p className="cart-price-warning">
              Isi harga {unpricedManualCount} item manual di keranjang sebelum membuat pesanan.
            </p>
          ) : null}
          <button
            type="button"
            className="btn btn-primary btn-lg btn-block"
            disabled={cart.length === 0 || unpricedManualCount > 0}
            onClick={openPayment}
          >
            Buat Pesanan <span className="small" style={{ opacity: 0.7 }}>(F9)</span>
          </button>
        </div>
      </aside>

      {cart.length > 0 ? (
        <div className="mobile-cart-bar">
          <div className="mobile-cart-summary">
            <span>Keranjang · {cart.reduce((sum, entry) => sum + entry.qty, 0)} item</span>
            <strong>{formatRupiah(total)}</strong>
          </div>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => setMobileCartOpen(true)}
            aria-controls="cart-panel"
            aria-expanded={mobileCartOpen}
          >
            <IconCart size={15} /> Lihat keranjang
          </button>
        </div>
      ) : null}

      <Modal
        open={showDrafts}
        title="Draft Transaksi"
        subtitle={
          cart.length > 0
            ? "Keranjang aktif akan disimpan otomatis sebagai draft sebelum draft ini dilanjutkan."
            : "Lanjutkan transaksi yang sudah disimpan."
        }
        onClose={() => setShowDrafts(false)}
        wide
      >
        {drafts.length === 0 ? (
          <div className="pos-empty">
            <IconClock size={26} />
            <p style={{ marginTop: "0.5rem" }}>Belum ada draft.</p>
            <p>Simpan keranjang dari tombol Simpan Draft untuk membuat transaksi baru tanpa kehilangan item.</p>
          </div>
        ) : (
          <div className="draft-list">
            {drafts.map((draft) => (
              <div className="draft-item" key={draft.id}>
                <div className="draft-item-main">
                  <strong className="draft-item-title">{draft.title}</strong>
                  <span className="small muted">
                    {draft.itemCount} item · {formatDateTime(draft.updatedAt)} · {draft.cashierName}
                  </span>
                  <span className="small muted">Total {formatRupiah(draft.total)}</span>
                </div>
                <div className="draft-item-actions">
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => resumeDraft(draft)}
                    disabled={resumingDraft || savingDraft}
                    aria-label={`Lanjutkan draft ${draft.title}`}
                  >
                    {resumingDraft ? "Memuat..." : "Lanjutkan"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon btn-sm"
                    onClick={() => requestDeleteDraft(draft)}
                    disabled={resumingDraft}
                    title="Hapus draft"
                    aria-label={`Hapus draft ${draft.title}`}
                  >
                    <IconTrash size={14} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </Modal>

      <Modal
        open={showSaveDraft}
        title="Simpan Draft"
        subtitle="Simpan keranjang ini, lalu mulai transaksi baru tanpa kehilangan item."
        onClose={() => setShowSaveDraft(false)}
      >
        <div className="stack">
          <label className="field">
            <span>Nama draft</span>
            <input
              className="input"
              value={draftTitleInput}
              onChange={(event) => setDraftTitleInput(event.target.value)}
              maxLength={80}
              placeholder="mis. Servis Beat Budi"
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void saveDraft();
                }
              }}
            />
          </label>
          <div className="draft-summary">
            <div className="row-between small">
              <span>{cart.reduce((sum, entry) => sum + entry.qty, 0)} item</span>
              <span>{formatRupiah(subtotal)}</span>
            </div>
            <div className="row-between small muted">
              <span>Diskon</span>
              <span>-{formatRupiah(discountValue)}</span>
            </div>
            <div className="row-between">
              <strong>Total draft</strong>
              <strong>{formatRupiah(total)}</strong>
            </div>
          </div>
          <p className="small muted">Draft tersimpan lokal di perangkat ini dan bisa dilanjutkan dari tombol Draft.</p>
          <div className="form-actions">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => setShowSaveDraft(false)}
              disabled={savingDraft}
            >
              Batal
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={saveDraft}
              disabled={savingDraft || cart.length === 0}
            >
              {savingDraft ? "Menyimpan..." : "Simpan & Transaksi Baru"}
            </button>
          </div>
        </div>
      </Modal>

      <ConfirmDialog
        open={deleteDraftTarget !== null}
        title="Hapus draft?"
        description={
          deleteDraftTarget
            ? `Draft "${deleteDraftTarget.title}" akan dihapus permanen.`
            : ""
        }
        confirmLabel="Hapus draft"
        busy={deletingDraft}
        onClose={cancelDeleteDraft}
        onConfirm={confirmDeleteDraft}
      />

      <PaymentModal
        open={showPayment}
        total={total}
        customers={customers}
        submitting={submitting}
        onClose={() => setShowPayment(false)}
        onConfirm={checkout}
      />

      <Modal
        open={showManual}
        title="Tambah Item Manual"
        subtitle="Harga opsional; bisa diisi sekarang atau diubah nanti di keranjang."
        onClose={() => setShowManual(false)}
      >
        <div className="stack">
          <label className="field">
            <span>Nama item</span>
            <input
              className="input"
              value={manual.name}
              onChange={(event) => setManual({ ...manual, name: event.target.value })}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  addManual();
                }
              }}
              placeholder="mis. Jasa pasang"
              autoFocus
            />
          </label>
          <div className="form-grid">
            <label className="field">
              <span>Harga (opsional)</span>
              <input
                className="input"
                inputMode="numeric"
                value={manual.price}
                onChange={(event) => setManual({ ...manual, price: digitsOnly(event.target.value) })}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    addManual();
                  }
                }}
                placeholder="Bisa diisi nanti"
              />
            </label>
            <label className="field">
              <span>Jumlah</span>
              <input
                className="input"
                inputMode="numeric"
                value={manual.qty}
                onChange={(event) => setManual({ ...manual, qty: digitsOnly(event.target.value) })}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    addManual();
                  }
                }}
                onFocus={(event) => event.currentTarget.select()}
              />
            </label>
          </div>
          <p className="small muted">
            Harga boleh dikosongkan. Harga tetap bisa diisi atau diubah langsung di keranjang
            sebelum pembayaran.
          </p>
          <div className="form-actions">
            <button type="button" className="btn btn-secondary" onClick={() => setShowManual(false)}>
              Batal
            </button>
            <button type="button" className="btn btn-primary" onClick={addManual}>
              Tambahkan
            </button>
          </div>
        </div>
      </Modal>

      <Modal
        open={receipt !== null}
        title="Transaksi Berhasil"
        subtitle={receipt ? `Invoice ${receipt.invoice}` : undefined}
        onClose={() => setReceipt(null)}
        wide
      >
        {receipt ? (
          <div className="stack">
            <ReceiptView sale={receipt} settings={settings} />
            <div className="form-actions">
              <button type="button" className="btn btn-secondary" onClick={() => setReceipt(null)}>
                Tutup
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => void savePng(receipt)}
                disabled={savingPng}
              >
                <IconDownload size={15} /> {savingPng ? "Menyimpan..." : "Simpan PNG"}
              </button>
              <button type="button" className="btn btn-primary" onClick={() => printReceipt(receipt)}>
                <IconPrint size={15} /> Cetak Struk
              </button>
            </div>
          </div>
        ) : null}
      </Modal>
    </div>
  );
}

function PaymentModal({
  open,
  total,
  customers,
  submitting,
  onClose,
  onConfirm,
}: {
  open: boolean;
  total: number;
  customers: Customer[];
  submitting: boolean;
  onClose: () => void;
  onConfirm: (payload: { amount: number; customerId: number | null; method: PaymentMethod }) => void;
}) {
  const [method, setMethod] = useState<PaymentMethod>("tunai");
  const [amount, setAmount] = useState("");
  const [isDebt, setIsDebt] = useState(false);
  const [customer, setCustomer] = useState<Customer | null>(null);
  const [customerSearch, setCustomerSearch] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setMethod("tunai");
    setAmount("");
    setIsDebt(false);
    setCustomer(null);
    setCustomerSearch("");
    window.setTimeout(() => inputRef.current?.focus(), 60);
  }, [open]);

  const paid = Number(digitsOnly(amount)) || 0;
  const effectiveMethod: PaymentMethod = isDebt ? "utang" : method;
  const change = paid - total;
  const enough = isDebt ? true : paid >= total;
  const filteredCustomers = customers
    .filter((item) => item.active)
    .filter((item) => {
      const query = customerSearch.trim().toLowerCase();
      if (!query) return true;
      return item.name.toLowerCase().includes(query) || (item.phone ?? "").includes(query);
    })
    .slice(0, 8);

  const methods: Array<{ id: PaymentMethod; label: string; icon: typeof IconBanknote }> = [
    { id: "tunai", label: "Tunai", icon: IconBanknote },
    { id: "qris", label: "QRIS", icon: IconQr },
    { id: "transfer", label: "Transfer", icon: IconTransfer },
    { id: "kartu", label: "Kartu", icon: IconCard },
  ];

  function submit() {
    if (submitting) return;
    if (isDebt) {
      if (!customer || paid >= total) return;
      onConfirm({ amount: paid, customerId: customer.id, method: "utang" });
      return;
    }
    if (!enough) return;
    onConfirm({ amount: paid, customerId: customer?.id ?? null, method });
  }

  return (
    <Modal open={open} title="Pembayaran" subtitle="Pilih metode dan masukkan nominal." onClose={onClose}>
      <div className="stack">
        <div className="payment-total">
          <span>Total tagihan</span>
          <strong>{formatRupiah(total)}</strong>
        </div>

        <div className="payment-methods">
          {methods.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                className={`payment-method ${!isDebt && method === item.id ? "active" : ""}`}
                onClick={() => {
                  setIsDebt(false);
                  setMethod(item.id);
                  if (item.id !== "tunai") setAmount(String(total));
                }}
              >
                <Icon size={17} />
                {item.label}
              </button>
            );
          })}
        </div>

        <label className="field">
          <span>{isDebt ? "Uang muka (DP, boleh 0)" : "Uang dibayar"}</span>
          <input
            ref={inputRef}
            className="input"
            inputMode="numeric"
            placeholder="0"
            value={amount ? Number(amount).toLocaleString("id-ID") : ""}
            onChange={(event) => setAmount(digitsOnly(event.target.value))}
            onKeyDown={(event) => {
              if (event.key === "Enter") submit();
            }}
          />
        </label>

        {!isDebt ? (
          <>
            <div className="quick-amounts">
              <button type="button" className="btn btn-secondary btn-sm" onClick={() => setAmount(String(total))}>
                Uang pas
              </button>
              {[50_000, 100_000, 150_000, 200_000, 500_000].map((value) => (
                <button key={value} type="button" className="btn btn-secondary btn-sm" onClick={() => setAmount(String(value))}>
                  {formatRupiah(value)}
                </button>
              ))}
            </div>
            <div className={`change-box ${enough ? "" : "less"}`}>
              <span>{enough ? "Kembalian" : "Kurang"}</span>
              <strong>{formatRupiah(Math.abs(change))}</strong>
            </div>
          </>
        ) : (
          <>
            <div className={`change-box ${paid >= total ? "less" : ""}`}>
              <span>Sisa dicatat sebagai utang</span>
              <strong>{formatRupiah(Math.max(0, total - paid))}</strong>
            </div>
            {paid >= total ? (
              <p className="small error" role="alert">
                Uang muka harus lebih kecil dari total agar sisanya dicatat sebagai utang.
              </p>
            ) : null}
          </>
        )}

        <div className="field">
          <span>Pelanggan (opsional)</span>
          {customer ? (
            <div className="customer-picked">
              <div className="avatar">{customer.name.slice(0, 1).toUpperCase()}</div>
              <div className="grow">
                <strong>{customer.name}</strong>
                <span>{customer.phone ?? "Tanpa telepon"}</span>
              </div>
              <button
                type="button"
                className="btn btn-ghost btn-icon btn-sm"
                onClick={() => {
                  setCustomer(null);
                  setIsDebt(false);
                }}
                aria-label="Hapus pelanggan"
              >
                <IconX size={13} />
              </button>
            </div>
          ) : (
            <>
              <div className="search-box" style={{ maxWidth: "none" }}>
                <IconSearch size={14} />
                <input
                  className="input"
                  aria-label="Cari pelanggan berdasarkan nama atau nomor telepon"
                  placeholder="Cari nama atau nomor telepon..."
                  value={customerSearch}
                  onChange={(event) => setCustomerSearch(event.target.value)}
                />
              </div>
              {customerSearch.trim() ? (
                <div className="customer-results">
                  {filteredCustomers.length === 0 ? (
                    <p className="small muted" style={{ padding: "0.5rem 0.6rem" }}>Pelanggan tidak ditemukan.</p>
                  ) : (
                    filteredCustomers.map((item) => (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => {
                          setCustomer(item);
                          setCustomerSearch("");
                        }}
                      >
                        <IconCustomer size={14} />
                        <span>{item.name}</span>
                        <span className="muted small" style={{ marginLeft: "auto" }}>{item.phone ?? "-"}</span>
                      </button>
                    ))
                  )}
                </div>
              ) : null}
            </>
          )}
        </div>

        <div className="switch-row">
          <div>
            <strong style={{ fontSize: "0.78rem", display: "block" }}>Bayar dengan utang</strong>
            <span className="small muted">
              {customer ? "Sisa tagihan dicatat ke pelanggan ini." : "Pilih pelanggan terlebih dahulu."}
            </span>
          </div>
          <button
            type="button"
            className={`switch ${isDebt ? "on" : ""}`}
            disabled={!customer}
            onClick={() => setIsDebt((current) => !current)}
            aria-label="Bayar dengan utang"
            aria-pressed={isDebt}
          />
        </div>

        <button
          type="button"
          className="btn btn-primary btn-lg btn-block"
          disabled={submitting || !enough || (isDebt && (!customer || paid >= total))}
          onClick={submit}
        >
          {submitting ? "Memproses..." : isDebt ? "Simpan sebagai Utang" : `Bayar ${PAYMENT_LABEL[effectiveMethod]}`}
          {!submitting ? <IconCheck size={16} /> : null}
        </button>
      </div>
    </Modal>
  );
}