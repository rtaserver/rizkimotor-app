import { useCallback, useEffect, useMemo, useState } from "react";
import { Barcode128 } from "../barcode";
import { IconBarcode, IconPrint, IconSearch } from "../icons";
import { formatRupiah, productsApi, type Product } from "../products";
import { priceCodeOrDash } from "../priceCode";
import { printBarcodeLabels } from "../print";
import { ErrorState, digitsOnly, useToast } from "../ui";
import { humanError } from "../errors";
import { matchesSearch } from "../search";

function PriceCodeChip({ label, code }: { label: string; code: string }) {
  return (
    <span className="price-code">
      <span className="price-code-label">{label}</span>
      <span className="price-code-value">{code}</span>
    </span>
  );
}

export default function BarcodePage() {
  const toast = useToast();
  const [products, setProducts] = useState<Product[]>([]);
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Record<number, number>>({});
  const [previewId, setPreviewId] = useState<number | null>(null);
  const [showNormalPrice, setShowNormalPrice] = useState(false);
  const [showPriceCode, setShowPriceCode] = useState(true);

  const load = useCallback(() => {
  setLoadError(null);
    setLoading(true);
    productsApi
      .listProducts("")
      .then((rows) => {
        setProducts(rows);
        if (rows.length > 0) setPreviewId((current) => current ?? rows[0].id);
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

  const filtered = useMemo(
    () => products.filter((product) => matchesSearch(product, search)),
    [products, search],
  );

  const preview = products.find((product) => product.id === previewId) ?? filtered[0] ?? null;
  const selectedCount = Object.values(selected).reduce((sum, qty) => sum + qty, 0);

  const toggle = (product: Product, qty: number) => {
    setPreviewId(product.id);
    setSelected((current) => {
      const next = { ...current };
      if (qty <= 0) delete next[product.id];
      else next[product.id] = Math.min(qty, 99);
      return next;
    });
  };

  const selectAll = () => {
    setSelected((current) => {
      const next = { ...current };
      for (const product of filtered) next[product.id] = next[product.id] ?? 1;
      return next;
    });
  };

  const print = () => {
    const labels = Object.entries(selected).flatMap(([id, qty]) => {
      const product = products.find((item) => item.id === Number(id));
      if (!product) return [];
      return Array.from({ length: qty }, () => ({
        name: product.name,
        code: product.code,
        price: product.sellPrice,
        normalPrice: product.sellPrice,
        resellerPrice: product.resellerPrice,
        showPrice: showNormalPrice,
        showPriceCode,
      }));
    });
    if (labels.length === 0) {
      toast("error", "Pilih minimal satu produk.");
      return;
    }
    printBarcodeLabels(labels);
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Barcode</h1>
          <p>Cetak label barcode Code128 untuk produk.</p>
        </div>
        <div className="page-actions">
          <button type="button" className="btn btn-primary" onClick={print} disabled={selectedCount === 0}>
            <IconPrint size={15} /> Cetak {selectedCount > 0 ? `(${selectedCount})` : ""}
          </button>
        </div>
      </header>

      {preview ? (
        <section className="barcode-hero">
          <Barcode128 value={preview.code} height={70} showText={false} />
          <div style={{ minWidth: 0 }}>
            <p className="badge badge-brand">{preview.code}</p>
            <h2 style={{ marginTop: "0.35rem" }}>{preview.name}</h2>
            <p className="small muted">{formatRupiah(preview.sellPrice)} · stok {preview.stock}</p>
            <div className="price-codes">
              <PriceCodeChip label="Normal" code={priceCodeOrDash(preview.sellPrice)} />
              <PriceCodeChip label="Reseller" code={priceCodeOrDash(preview.resellerPrice)} />
            </div>
          </div>
          <div style={{ marginLeft: "auto" }} className="row">
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => toggle(preview, 1)}>
              Pilih 1
            </button>
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => toggle(preview, 10)}>
              Pilih 10
            </button>
          </div>
        </section>
      ) : null}

      <div className="toolbar">
        <div className="search-box">
          <IconSearch size={15} />
          <input
            className="input"
            aria-label="Cari produk untuk label barcode"
            placeholder="Cari produk..."
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
        <button type="button" className="btn btn-secondary btn-sm" onClick={selectAll} disabled={filtered.length === 0}>
          Pilih semua hasil
        </button>
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => setSelected({})} disabled={selectedCount === 0}>
          Bersihkan pilihan
        </button>
      </div>

      <div className="barcode-options" role="group" aria-label="Opsi cetak barcode">
        <span className="barcode-options-title">Opsi cetak</span>
        <label className="barcode-option">
          <input
            type="checkbox"
            checked={showNormalPrice}
            onChange={(event) => setShowNormalPrice(event.target.checked)}
          />
          <span>Tampilkan Harga Normal <span className="muted">(Rp 50.000)</span></span>
        </label>
        <label className="barcode-option">
          <input
            type="checkbox"
            checked={showPriceCode}
            onChange={(event) => setShowPriceCode(event.target.checked)}
          />
          <span>Tampilkan Harga Kode <span className="muted">(mis. FAAA)</span></span>
        </label>
      </div>

      <section className="card">
        {loading ? (
          <div className="loading-row"><span className="spinner" /> Memuat produk...</div>
        ) : loadError ? (
          <ErrorState title="Produk gagal dimuat" description={loadError} onRetry={load} />
        ) : filtered.length === 0 ? (
          <div className="empty-state">
            <div className="empty-icon"><IconBarcode size={30} /></div>
            <p className="empty-title">Tidak ada produk</p>
            <p className="empty-description">Tambahkan produk terlebih dahulu.</p>
          </div>
        ) : (
          <div className="table-wrap">
            <table className="data-table barcode-table responsive-table">
              <thead>
                <tr>
                  <th style={{ width: 80 }}>Cetak</th>
                  <th>Produk</th>
                  <th>Barcode</th>
                  <th className="num">Harga</th>
                  <th>Kode harga</th>
                  <th className="num">Stok</th>
                  <th style={{ width: 110 }}>Jumlah</th>
                </tr>
              </thead>
              <tbody>
                {filtered.map((product) => {
                  const qty = selected[product.id] ?? 0;
                  const isPreviewed = preview?.id === product.id;
                  return (
                    <tr key={product.id} className={isPreviewed ? "is-selected" : undefined}>
                      <td data-label="Cetak">
                        <label className="checkbox-hit">
                          <input
                            type="checkbox"
                            checked={qty > 0}
                            onChange={(event) => toggle(product, event.target.checked ? 1 : 0)}
                            aria-label={`Pilih ${product.name}`}
                          />
                        </label>
                      </td>
                      <td className="cell-primary">
                        <button
                          type="button"
                          className="row-link"
                          aria-current={isPreviewed ? "true" : undefined}
                          onClick={() => setPreviewId(product.id)}
                        >
                          {product.name}
                        </button>
                        <p className="small muted">{product.code}</p>
                        {product.secondName ? <p className="small muted">{product.secondName}</p> : null}
                      </td>
                      <td data-label="Barcode"><Barcode128 value={product.code} height={22} showText={false} className="barcode-mini" /></td>
                      <td className="num nowrap" data-label="Harga">{formatRupiah(product.sellPrice)}</td>
                      <td data-label="Kode harga">
                        <div className="price-codes">
                          <PriceCodeChip label="Normal" code={priceCodeOrDash(product.sellPrice)} />
                          <PriceCodeChip label="Reseller" code={priceCodeOrDash(product.resellerPrice)} />
                        </div>
                      </td>
                      <td className="num" data-label="Stok">{product.stock}</td>
                      <td className="qty-cell" data-label="Jumlah">
                        <input
                          className="input"
                          inputMode="numeric"
                          style={{ minHeight: 32, textAlign: "center" }}
                          value={qty === 0 ? "" : String(qty)}
                          placeholder="0"
                          onChange={(event) => toggle(product, Number(digitsOnly(event.target.value)) || 0)}
                          aria-label={`Jumlah label ${product.name}`}
                        />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}