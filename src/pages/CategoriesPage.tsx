import { useCallback, useEffect, useMemo, useState } from "react";
import { IconEdit, IconPlus, IconTag, IconTrash } from "../icons";
import { productsApi, type CategoryRow } from "../products";
import { ConfirmDialog, ErrorState, Modal, useToast } from "../ui";
import { humanError } from "../errors";

export default function CategoriesPage() {
  const toast = useToast();
  const [rows, setRows] = useState<CategoryRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<CategoryRow | null>(null);
  const [deleteBusy, setDeleteBusy] = useState(false);
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<CategoryRow | null>(null);
  const [name, setName] = useState("");
  const [parentId, setParentId] = useState("");
  const [saving, setSaving] = useState(false);

  const load = useCallback(() => {
  setLoadError(null);
    setLoading(true);
    productsApi
      .listCategoryRows()
      .then(setRows)
      .catch((err) => {
        const message = humanError(err);
        setLoadError(message);
      })
      .finally(() => setLoading(false));
  }, [toast]);

  useEffect(() => {
    load();
  }, [load]);

  const parents = useMemo(() => rows.filter((row) => row.parentId === null), [rows]);
  const childrenOf = useCallback(
    (parentIdValue: number) => rows.filter((row) => row.parentId === parentIdValue),
    [rows],
  );
  // productCount kategori induk sudah mencakup produk sub-kategorinya, jadi
  // total hanya menjumlahkan kategori induk agar tidak terhitung dua kali.
  const totalProducts = parents.reduce((sum, row) => sum + row.productCount, 0);

  const openCreate = (parent: CategoryRow | null = null) => {
    setEditing(null);
    setName("");
    setParentId(parent ? String(parent.id) : "");
    setOpen(true);
  };

  const openEdit = (row: CategoryRow) => {
    setEditing(row);
    setName(row.name);
    setParentId(row.parentId ? String(row.parentId) : "");
    setOpen(true);
  };

  const submit = async () => {
    const value = name.trim();
    if (!value) return toast("error", "Nama kategori wajib diisi.");
    const parent = parentId ? Number(parentId) : null;
    if (editing && parent === editing.id) return toast("error", "Kategori tidak bisa menjadi induk dirinya sendiri.");
    setSaving(true);
    try {
      if (editing) {
        await productsApi.updateCategory(editing.id, value, parent);
        toast("success", "Kategori diperbarui.");
      } else {
        await productsApi.createCategory(value, parent);
        toast("success", "Kategori ditambahkan.");
      }
      setOpen(false);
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
      await productsApi.deleteCategory(deleting.id);
      toast("success", `Kategori "${deleting.name}" dihapus.`);
      setDeleting(null);
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setDeleteBusy(false);
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Kategori</h1>
          <p>Kelompokkan produk dalam kategori dan sub-kategori.</p>
        </div>
        <div className="page-actions">
          <button type="button" className="btn btn-primary" onClick={() => openCreate()}>
            <IconPlus size={15} /> Tambah Kategori
          </button>
        </div>
      </header>

      <div className="toolbar">
        <span className="badge badge-neutral">{loadError ? "—" : `${parents.length} kategori induk`}</span>
        <span className="badge badge-neutral">{loadError ? "—" : `${rows.length - parents.length} sub-kategori`}</span>
        <span className="badge badge-brand">{loadError ? "—" : `${totalProducts} produk terkait`}</span>
      </div>

      {loading ? (
        <div className="loading-row"><span className="spinner" /> Memuat kategori...</div>
      ) : loadError ? (
        <section className="card"><ErrorState title="Kategori gagal dimuat" description={loadError} onRetry={load} /></section>
      ) : parents.length === 0 ? (
        <div className="card empty-state">
          <div className="empty-icon"><IconTag size={30} /></div>
          <p className="empty-title">Belum ada kategori</p>
          <p className="empty-description">Buat kategori induk terlebih dahulu.</p>
        </div>
      ) : (
        <div className="category-grid">
          {parents.map((parent) => {
            const children = childrenOf(parent.id);
            return (
              <div className="card category-card" key={parent.id}>
                <div className="row-between">
                  <div className="row">
                    <span className="stat-icon brand" style={{ width: 30, height: 30, borderRadius: 8 }}>
                      <IconTag size={14} />
                    </span>
                    <div>
                      <h3>{parent.name}</h3>
                      <p className="small muted">
                  {parent.productCount} produk
                </p>
                    </div>
                  </div>
                  <div className="row-actions category-actions">
                    <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => openCreate(parent)} title="Tambah sub-kategori" aria-label="Tambah sub-kategori">
                      <IconPlus size={13} />
                    </button>
                    <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => openEdit(parent)} title="Edit" aria-label="Edit">
                      <IconEdit size={13} />
                    </button>
                    <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => setDeleting(parent)} title="Hapus" aria-label="Hapus" style={{ color: "var(--red)" }}>
                      <IconTrash size={13} />
                    </button>
                  </div>
                </div>
                {children.length > 0 ? (
                  <div className="category-children">
                    {children.map((child) => (
                      <span key={child.id} className="row" style={{ gap: 2 }}>
                        <button
                          type="button"
                          className="child-chip"
                          style={{ border: 0, cursor: "pointer" }}
                          onClick={() => openEdit(child)}
                          title="Edit sub-kategori"
                        >
                          {child.name} · {child.productCount}
                        </button>
                      </span>
                    ))}
                  </div>
                ) : (
                  <p className="small muted">Belum ada sub-kategori.</p>
                )}
              </div>
            );
          })}
        </div>
      )}

      <Modal
        open={open}
        title={editing ? "Edit Kategori" : "Tambah Kategori"}
        subtitle={editing ? editing.name : "Buat kategori induk atau sub-kategori."}
        onClose={() => setOpen(false)}
      >
        <div className="stack">
          <label className="field">
            <span>Nama kategori</span>
            <input
              className="input"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="mis. Rem & Kopling"
              autoFocus
              onKeyDown={(event) => {
                if (event.key === "Enter") void submit();
              }}
            />
          </label>
          <label className="field">
            <span>Kategori induk (opsional)</span>
            <select className="select" value={parentId} onChange={(event) => setParentId(event.target.value)}>
              <option value="">Jadikan kategori induk</option>
              {parents
                .filter((parent) => !editing || parent.id !== editing.id)
                .map((parent) => (
                  <option key={parent.id} value={parent.id}>{parent.name}</option>
                ))}
            </select>
          </label>
          <div className="form-actions">
            <button type="button" className="btn btn-secondary" onClick={() => setOpen(false)}>Batal</button>
            <button type="button" className="btn btn-primary" onClick={submit} disabled={saving}>
              {saving ? "Menyimpan..." : "Simpan"}
            </button>
          </div>
        </div>
      </Modal>

      <ConfirmDialog
        open={deleting !== null}
        title="Hapus kategori?"
        description={deleting ? `${deleting.name} akan dihapus. Sub-kategori harus dihapus terlebih dahulu; produk di dalamnya menjadi tanpa kategori.` : ""}
        confirmLabel="Hapus kategori"
        busy={deleteBusy}
        onConfirm={remove}
        onClose={() => {
          if (!deleteBusy) setDeleting(null);
        }}
      />
    </div>
  );
}