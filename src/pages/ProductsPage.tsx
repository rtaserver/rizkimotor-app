import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  IconBarcode,
  IconEdit,
  IconImage,
  IconPackage,
  IconPlus,
  IconSearch,
  IconTrash,
  IconX,
} from "../icons";
import {
  formatRupiah,
  priceFilled,
  productCategoryPath,
  productsApi,
  stockLevel,
  type Category,
  type Product,
  type ProductInput,
} from "../products";
import { ConfirmDialog, ErrorState, Modal, digitsOnly, useToast } from "../ui";
import { humanError } from "../errors";
import { printBarcodeLabels } from "../print";

type FormState = {
  code: string;
  name: string;
  secondName: string;
  description: string;
  image: string;
  categoryId: string;
  costPrice: string;
  sellPrice: string;
  resellerPrice: string;
  stock: string;
  minStock: string;
  active: boolean;
};

const emptyForm: FormState = {
  code: "",
  name: "",
  secondName: "",
  description: "",
  image: "",
  categoryId: "",
  costPrice: "",
  sellPrice: "",
  resellerPrice: "",
  stock: "0",
  minStock: "5",
  active: true,
};

const readImage = (file: File) =>
  new Promise<string>((resolve, reject) => {
    if (!file.type.startsWith("image/")) {
      reject(new Error("File harus berupa gambar."));
      return;
    }
    if (file.size > 3_000_000) {
      reject(new Error("Ukuran gambar maksimal 3 MB."));
      return;
    }
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Gagal membaca gambar."));
    reader.onload = () => {
      const image = new Image();
      image.onerror = () => reject(new Error("Gambar tidak valid."));
      image.onload = () => {
        const max = 480;
        const scale = Math.min(1, max / Math.max(image.width, image.height));
        const canvas = document.createElement("canvas");
        canvas.width = Math.round(image.width * scale);
        canvas.height = Math.round(image.height * scale);
        const context = canvas.getContext("2d");
        if (!context) {
          resolve(String(reader.result));
          return;
        }
        context.drawImage(image, 0, 0, canvas.width, canvas.height);
        resolve(canvas.toDataURL("image/jpeg", 0.78));
      };
      image.src = String(reader.result);
    };
    reader.readAsDataURL(file);
  });

export default function ProductsPage() {
  const toast = useToast();
  const [rows, setRows] = useState<Product[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [search, setSearch] = useState("");
  const [categoryFilter, setCategoryFilter] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "aman" | "menipis" | "habis">("all");
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<Product | null>(null);
  const [deleteBusy, setDeleteBusy] = useState(false);
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<Product | null>(null);
  const [form, setForm] = useState<FormState>(emptyForm);
  const [saving, setSaving] = useState(false);
  const [stockProduct, setStockProduct] = useState<Product | null>(null);
  const [stockMode, setStockMode] = useState<"in" | "out">("in");
  const [stockQty, setStockQty] = useState("");
  const [stockNote, setStockNote] = useState("");
  const [stockSaving, setStockSaving] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  const load = useCallback(() => {
    setLoading(true);
    setLoadError(null);
    Promise.all([productsApi.listProducts(""), productsApi.listCategories()])
      .then(([productRows, categoryRows]) => {
        setRows(productRows);
        setCategories(categoryRows);
      })
      .catch((err) => {
        const message = humanError(err);
        setLoadError(message);
      })
      .finally(() => setLoading(false));
  }, [toast]);

  useEffect(() => {
    load();
  }, [load]);

  const parentOptions = useMemo(() => categories.filter((category) => category.parentId === null), [categories]);
  const filtered = useMemo(() => {
    const query = search.trim().toLowerCase();
    return rows.filter((product) => {
      if (categoryFilter) {
        const selected = Number(categoryFilter);
        const parent = categories.find((category) => category.id === selected);
        const children = categories.filter((category) => category.parentId === selected).map((c) => c.id);
        const allowed = [selected, ...children];
        if (!allowed.includes(product.categoryId ?? -1)) return false;
        if (parent?.parentId !== null && parent?.parentId !== undefined) {
          /* child category filter: exact match only */
        }
      }
      if (statusFilter !== "all" && stockLevel(product) !== statusFilter) return false;
      if (!query) return true;
      return (
        product.name.toLowerCase().includes(query) ||
        (product.secondName ?? "").toLowerCase().includes(query) ||
        product.code.toLowerCase().includes(query) ||
        (product.description ?? "").toLowerCase().includes(query)
      );
    });
  }, [rows, categories, search, categoryFilter, statusFilter]);

  const openCreate = () => {
    setEditing(null);
    setForm(emptyForm);
    setFormOpen(true);
  };

  const openEdit = (product: Product) => {
    setEditing(product);
    setForm({
      code: product.code,
      name: product.name,
      secondName: product.secondName ?? "",
      description: product.description ?? "",
      image: product.image ?? "",
      categoryId: product.categoryId ? String(product.categoryId) : "",
      costPrice: product.costPrice > 0 ? String(product.costPrice) : "",
      sellPrice: product.sellPrice > 0 ? String(product.sellPrice) : "",
      resellerPrice: product.resellerPrice != null ? String(product.resellerPrice) : "",
      stock: String(product.stock),
      minStock: String(product.minStock),
      active: product.active,
    });
    setFormOpen(true);
  };

  const submit = async () => {
    const code = form.code.trim().toUpperCase();
    const name = form.name.trim();
    const secondName = form.secondName.trim();
    // Harga boleh dikosongkan: produk dicatat dulu, harganya diisi nanti.
    const costRaw = digitsOnly(form.costPrice);
    const sellRaw = digitsOnly(form.sellPrice);
    const resellerRaw = digitsOnly(form.resellerPrice);
    const stock = Number(digitsOnly(form.stock));
    const minStock = Number(digitsOnly(form.minStock));
    if (!name) return toast("error", "Nama produk wajib diisi.");
    if (costRaw && Number(costRaw) <= 0) return toast("error", "Harga normal tidak valid.");
    if (sellRaw && Number(sellRaw) <= 0) return toast("error", "Harga jual tidak valid.");
    if (resellerRaw && Number(resellerRaw) <= 0) return toast("error", "Harga reseller tidak valid.");
    const input: ProductInput = {
      code,
      name,
      secondName,
      description: form.description.trim(),
      image: form.image,
      categoryId: form.categoryId ? Number(form.categoryId) : null,
      costPrice: costRaw ? Number(costRaw) : null,
      sellPrice: sellRaw ? Number(sellRaw) : null,
      resellerPrice: resellerRaw ? Number(resellerRaw) : null,
      stock,
      minStock,
      active: form.active,
    };
    setSaving(true);
    try {
      if (editing) {
        await productsApi.updateProduct(editing.id, input);
        toast("success", "Produk diperbarui.");
      } else {
        const created = await productsApi.createProduct(input);
        toast("success", `Produk ${created.code} ditambahkan.`);
      }
      setFormOpen(false);
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSaving(false);
    }
  };

  const remove = async () => {
    if (!deleting) return;
    setDeleteBusy(true);
    try {
      await productsApi.deleteProduct(deleting.id);
      toast("success", `Produk "${deleting.name}" dihapus.`);
      setDeleting(null);
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setDeleteBusy(false);
    }
  };

  const pickImage = async (file: File | undefined) => {
    if (!file) return;
    try {
      const image = await readImage(file);
      setForm((current) => ({ ...current, image }));
    } catch (err) {
      toast("error", humanError(err));
    }
  };

  const openStock = (product: Product) => {
    setStockProduct(product);
    setStockMode("in");
    setStockQty("");
    setStockNote("");
  };

  const submitStock = async () => {
    if (!stockProduct) return;
    const qty = Number(digitsOnly(stockQty));
    if (qty <= 0) return toast("error", "Jumlah harus lebih dari nol.");
    const delta = stockMode === "in" ? qty : -qty;
    if (stockProduct.stock + delta < 0) return toast("error", "Stok tidak boleh minus.");
    setStockSaving(true);
    try {
      await productsApi.adjustStock(stockProduct.id, delta, stockNote.trim());
      toast("success", "Stok diperbarui.");
      setStockProduct(null);
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setStockSaving(false);
    }
  };

  const print = (product: Product) => {
    printBarcodeLabels([
      {
        name: product.name,
        code: product.code,
        price: priceFilled(product.sellPrice) ? product.sellPrice : undefined,
        normalPrice: priceFilled(product.sellPrice) ? product.sellPrice : undefined,
        resellerPrice: product.resellerPrice,
      },
    ]);
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Produk</h1>
          <p>Kelola sparepart, harga, dan stok gudang.</p>
        </div>
        <div className="page-actions">
          <button type="button" className="btn btn-primary" onClick={openCreate}>
            <IconPlus size={15} /> Tambah Produk
          </button>
        </div>
      </header>

      <div className="toolbar">
        <div className="search-box">
          <IconSearch size={15} />
          <input
            className="input"
            aria-label="Cari nama atau kode produk"
 placeholder="Cari nama atau kode produk..."
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
        <select className="select filter-select" value={categoryFilter} onChange={(event) => setCategoryFilter(event.target.value)}>
          <option value="">Semua kategori</option>
          {parentOptions.map((parent) => (
            <optgroup key={parent.id} label={parent.name}>
              <option value={parent.id}>{parent.name} (semua)</option>
              {categories
                .filter((category) => category.parentId === parent.id)
                .map((child) => (
                  <option key={child.id} value={child.id}>
                    {child.name}
                  </option>
                ))}
            </optgroup>
          ))}
        </select>
        <div className="filter-pills">
          {(["all", "aman", "menipis", "habis"] as const).map((value) => (
            <button
              key={value}
              type="button"
              className={statusFilter === value ? "active" : ""}
              onClick={() => setStatusFilter(value)}
            >
              {value === "all" ? "Semua" : value === "aman" ? "Aman" : value === "menipis" ? "Menipis" : "Habis"}
            </button>
          ))}
        </div>
        <span className="toolbar-count">{loadError ? "—" : `${filtered.length} produk`}</span>
      </div>

      <section className="card">
        {loading ? (
          <div className="loading-row"><span className="spinner" /> Memuat produk...</div>
        ) : loadError ? (
 <ErrorState title="Produk gagal dimuat" description={loadError} onRetry={load} />
 ) : filtered.length === 0 ? (
          <div className="empty-state">
            <div className="empty-icon"><IconPackage size={30} /></div>
            <p className="empty-title">{rows.length === 0 ? "Belum ada produk" : "Produk tidak ditemukan"}</p>
            <p className="empty-description">
              {rows.length === 0 ? "Tambahkan sparepart pertama Anda." : "Coba ubah kata kunci atau filter."}
            </p>
          </div>
        ) : (
          <div className="table-wrap">
            <table className="data-table product-table responsive-table">
              <thead>
                <tr>
                  <th>Produk</th>
                  <th>Kategori</th>
                  <th className="num">Harga Jual</th>
                  <th className="num">Reseller</th>
                  <th className="num">Stok</th>
                  <th>Status</th>
                  <th className="actions">Aksi</th>
                </tr>
              </thead>
              <tbody>
                {filtered.map((product) => {
                  const level = stockLevel(product);
                  return (
                    <tr key={product.id}>
                      <td className="cell-primary">
                        <div className="product-name-cell">
                          {product.image ? <img className="thumb" src={product.image} alt="" /> : null}
                          <div style={{ minWidth: 0 }}>
                            <p className="name">{product.name}</p>
                            <p className="sub mono">{product.code}</p>
                            {product.secondName ? <p className="sub product-alt-name">{product.secondName}</p> : null}
                          </div>
                        </div>
                      </td>
                      <td className="category-cell" data-label="Kategori" title={productCategoryPath(product)}>{productCategoryPath(product)}</td>
                      <td className="num nowrap strong" data-label="Harga jual">
                        {priceFilled(product.sellPrice) ? formatRupiah(product.sellPrice) : <span className="muted">Belum diisi</span>}
                      </td>
                      <td className="num nowrap" data-label="Reseller">
                        {product.resellerPrice != null ? formatRupiah(product.resellerPrice) : <span className="muted">-</span>}
                      </td>
                      <td className="num nowrap" data-label="Stok" title={`Stok ${product.stock}, minimum ${product.minStock}`}>
                        <span className="stock-value">
                          <span className={`stock-pill stock-${level}`}>{product.stock}</span>
                          <span className="stock-min">/ min {product.minStock}</span>
                        </span>
                      </td>
                      <td data-label="Status">
                        {!product.active ? (
                          <span className="badge badge-neutral">Nonaktif</span>
                        ) : level === "habis" ? (
                          <span className="badge badge-danger">Habis</span>
                        ) : level === "menipis" ? (
                          <span className="badge badge-warning">Menipis</span>
                        ) : (
                          <span className="badge badge-success">Aman</span>
                        )}
                      </td>
                      <td className="actions">
                        <div className="row-actions">
                          <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => openStock(product)} title="Sesuaikan stok" aria-label={`Sesuaikan stok ${product.name}`}>
                            <IconPackage size={14} />
                          </button>
                          <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => print(product)} title="Cetak barcode" aria-label={`Cetak barcode ${product.name}`}>
                            <IconBarcode size={14} />
                          </button>
                          <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => openEdit(product)} title="Edit" aria-label={`Edit ${product.name}`}>
                            <IconEdit size={14} />
                          </button>
                          <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => setDeleting(product)} title="Hapus" aria-label={`Hapus ${product.name}`} style={{ color: "var(--red)" }}>
                            <IconTrash size={14} />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>

      <Modal
        open={formOpen}
        title={editing ? "Edit Produk" : "Tambah Produk"}
        subtitle={editing ? editing.code : "Isi data sparepart baru."}
        onClose={() => setFormOpen(false)}
        wide
      >
        <div className="stack">
          <div className="form-grid">
            <label className="field">
              <span>Kode / SKU</span>
              <input
                className="input mono"
                value={form.code}
                onChange={(event) => setForm({ ...form, code: event.target.value })}
                placeholder={editing ? editing.code : "Otomatis (RM-0001)"}
                autoFocus
              />
              <span className="field-help">Kosongkan agar dibuat otomatis.</span>
            </label>
            <label className="field">
              <span>Nama produk</span>
              <input
                className="input"
                value={form.name}
                onChange={(event) => setForm({ ...form, name: event.target.value })}
                placeholder="mis. Kampas Rem Depan"
              />
            </label>
            <label className="field">
              <span>Nama kedua (opsional)</span>
              <input
                className="input"
                value={form.secondName}
                onChange={(event) => setForm({ ...form, secondName: event.target.value })}
                placeholder="mis. nama lain atau sebutan di toko"
              />
              <span className="field-help">Dipakai untuk pencarian. Transaksi tetap memakai nama pertama.</span>
            </label>
            <label className="field">
              <span>Kategori</span>
              <select className="select" value={form.categoryId} onChange={(event) => setForm({ ...form, categoryId: event.target.value })}>
                <option value="">Tanpa kategori</option>
                {parentOptions.map((parent) => (
                  <optgroup key={parent.id} label={parent.name}>
                    <option value={parent.id}>{parent.name} (induk)</option>
                    {categories
                      .filter((category) => category.parentId === parent.id)
                      .map((child) => (
                        <option key={child.id} value={child.id}>{child.name}</option>
                      ))}
                  </optgroup>
                ))}
              </select>
            </label>
            <label className="field">
              <span>Stok saat ini</span>
              <input
                className="input"
                inputMode="numeric"
                value={form.stock}
                onChange={(event) => setForm({ ...form, stock: digitsOnly(event.target.value) })}
                disabled={Boolean(editing)}
              />
              {editing ? <span className="field-help">Gunakan tombol stok untuk menyesuaikan.</span> : null}
            </label>
          </div>

          <label className="field">
            <span>Deskripsi (opsional)</span>
            <textarea
              className="textarea"
              value={form.description}
              onChange={(event) => setForm({ ...form, description: event.target.value })}
              placeholder="Bahan, ukuran, atau catatan lain..."
            />
          </label>

          <div className="field">
            <span>Foto produk (opsional)</span>
            <div className="row" style={{ alignItems: "flex-start" }}>
              {form.image ? (
                <div style={{ position: "relative" }}>
                  <img src={form.image} alt="Pratinjau" style={{ width: 84, height: 84, objectFit: "cover", borderRadius: 10, border: "1px solid var(--outline-variant)" }} />
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon btn-sm"
                    style={{ position: "absolute", top: -8, right: -8, background: "var(--surface-container)", border: "1px solid var(--outline)" }}
                    onClick={() => setForm({ ...form, image: "" })}
                    aria-label="Hapus foto"
                  >
                    <IconX size={12} />
                  </button>
                </div>
              ) : (
                <div className="thumb thumb-empty" style={{ width: 84, height: 84 }}><IconImage size={20} /></div>
              )}
              <div>
                <button type="button" className="btn btn-secondary btn-sm" onClick={() => fileRef.current?.click()}>
                  Pilih gambar
                </button>
                <p className="field-help" style={{ marginTop: 4 }}>JPG/PNG, otomatis dikompres.
                </p>
                <input
                  ref={fileRef}
                  type="file"
                  accept="image/*"
                  hidden
                  onChange={(event) => {
                    void pickImage(event.target.files?.[0]);
                    event.target.value = "";
                  }}
                />
              </div>
            </div>
          </div>

          <p className="field-help">Harga normal dan harga jual normal boleh dikosongkan dulu, lalu diisi kapan saja lewat Edit Produk.</p>

          <div className="form-grid">
            <label className="field">
              <span>Harga normal (modal)</span>
              <input
                className="input"
                inputMode="numeric"
                value={form.costPrice}
                onChange={(event) => setForm({ ...form, costPrice: digitsOnly(event.target.value) })}
                placeholder="Kosongkan bila belum ada"
              />
            </label>
            <label className="field">
              <span>Harga jual normal</span>
              <input
                className="input"
                inputMode="numeric"
                value={form.sellPrice}
                onChange={(event) => setForm({ ...form, sellPrice: digitsOnly(event.target.value) })}
                placeholder="Kosongkan bila belum ada"
              />
            </label>
            <label className="field">
              <span>Harga reseller (opsional)</span>
              <input
                className="input"
                inputMode="numeric"
                value={form.resellerPrice}
                onChange={(event) => setForm({ ...form, resellerPrice: digitsOnly(event.target.value) })}
                placeholder="Kosongkan bila tidak ada"
              />
            </label>
            <label className="field">
              <span>Stok minimum</span>
              <input
                className="input"
                inputMode="numeric"
                value={form.minStock}
                onChange={(event) => setForm({ ...form, minStock: digitsOnly(event.target.value) })}
              />
            </label>
          </div>

          <div className="switch-row">
            <div>
              <strong style={{ fontSize: "0.78rem", display: "block" }}>Produk aktif</strong>
              <span className="small muted">Produk nonaktif tidak tampil di kasir.</span>
            </div>
            <button
              type="button"
              className={`switch ${form.active ? "on" : ""}`}
              onClick={() => setForm({ ...form, active: !form.active })}
              aria-pressed={form.active}
              aria-label="Produk aktif"
            />
          </div>

          <div className="form-actions">
            <button type="button" className="btn btn-secondary" onClick={() => setFormOpen(false)}>Batal</button>
            <button type="button" className="btn btn-primary" onClick={submit} disabled={saving}>
              {saving ? "Menyimpan..." : editing ? "Simpan Perubahan" : "Tambah Produk"}
            </button>
          </div>
        </div>
      </Modal>

      <Modal
        open={stockProduct !== null}
        title="Sesuaikan Stok"
        subtitle={stockProduct ? `${stockProduct.name} · stok ${stockProduct.stock}` : undefined}
        onClose={() => setStockProduct(null)}
      >
        <div className="stack">
          <div className="filter-pills">
            <button type="button" className={stockMode === "in" ? "active" : ""} onClick={() => setStockMode("in")}>Stok Masuk</button>
            <button type="button" className={stockMode === "out" ? "active" : ""} onClick={() => setStockMode("out")}>Stok Keluar</button>
          </div>
          <label className="field">
            <span>Jumlah</span>
            <input
              className="input"
              inputMode="numeric"
              value={stockQty}
              onChange={(event) => setStockQty(digitsOnly(event.target.value))}
              placeholder="0"
              autoFocus
            />
            <span className="field-help">
          <span className="field-help">Jumlah yang masuk atau keluar dari gudang.</span>
            </span>
          </label>
          <label className="field">
            <span>Catatan</span>
            <input
              className="input"
              value={stockNote}
              onChange={(event) => setStockNote(event.target.value)}
              placeholder="mis. Barang datang dari supplier"
            />
          </label>
          {stockProduct ? (
            <div className="kv">
              <span>Stok setelah penyesuaian</span>
              <strong>
                {stockMode === "in"
                  ? stockProduct.stock + (Number(digitsOnly(stockQty)) || 0)
                  : Math.max(0, stockProduct.stock - (Number(digitsOnly(stockQty)) || 0))}
              </strong>
            </div>
          ) : null}
          <div className="form-actions">
            <button type="button" className="btn btn-secondary" onClick={() => setStockProduct(null)}>Batal</button>
            <button type="button" className="btn btn-primary" onClick={submitStock} disabled={stockSaving}>
              {stockSaving ? "Menyimpan..." : "Simpan Stok"}
            </button>
          </div>
        </div>
      </Modal>

 <ConfirmDialog
 open={deleting !== null}
 title="Hapus produk?"
 description={deleting ? `"${deleting.name}" akan dihapus permanen. Riwayat penjualan yang memakai produk ini tetap tersimpan.` : ""}
 confirmLabel="Hapus produk"
 busy={deleteBusy}
 onConfirm={remove}
 onClose={() => {
 if (!deleteBusy) setDeleting(null);
 }}
 />
    </div>
  );
}