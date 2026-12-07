import { useCallback, useEffect, useState } from "react";
import { customersApi, type Customer } from "../customers";
import { DEBT_STATUS_LABEL, debtsApi, type Debt, type DebtStatus, type DebtSummary } from "../debts";
import { DebtReceiptView } from "../DebtReceipt";
import { printDebtReceipt } from "../debtReceiptPrint";
import { debtReceiptBlocks } from "../receiptBlocks";
import { receiptFileName, saveReceiptPng } from "../receiptSave";
import { IconBanknote, IconDownload, IconPlus, IconPrint, IconReceipt, IconSearch, IconWallet } from "../icons";
import { formatRupiah } from "../products";
import { salesApi } from "../sales";
import { settingsApi, type Settings } from "../settings";
import { ErrorState, formatDate, digitsOnly, useToast } from "../ui";
import { Modal } from "../ui";
import { humanError } from "../errors";

export default function DebtsPage() {
  const toast = useToast();
  const [rows, setRows] = useState<Debt[]>([]);
  const [summary, setSummary] = useState<DebtSummary | null>(null);
  const [status, setStatus] = useState<DebtStatus | "ALL">("ALL");
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [detail, setDetail] = useState<Debt | null>(null);
  const [paying, setPaying] = useState<Debt | null>(null);
  const [amount, setAmount] = useState("");
  const [saving, setSaving] = useState(false);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [loadingCustomers, setLoadingCustomers] = useState(true);
  const [adding, setAdding] = useState(false);
  const [newCustomerId, setNewCustomerId] = useState("");
  const [newAmount, setNewAmount] = useState("");
  const [newNote, setNewNote] = useState("");
  const [creating, setCreating] = useState(false);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [receipt, setReceipt] = useState<Debt | null>(null);
  const [printing, setPrinting] = useState(false);
  const [savingPdf, setSavingPdf] = useState(false);
  const [savingPng, setSavingPng] = useState(false);

  const loadCustomers = useCallback(() => {
    setLoadingCustomers(true);
    customersApi
      .list("")
      .then((list) => setCustomers(list.filter((customer) => customer.active)))
      .catch((err) => toast("error", humanError(err)))
      .finally(() => setLoadingCustomers(false));
  }, [toast]);

  const load = useCallback(() => {
    setLoading(true);
    setLoadError(null);
    Promise.all([
      debtsApi.list(status === "ALL" ? null : status, search),
      debtsApi.summary(),
    ])
      .then(([debtRows, debtSummary]) => {
        setRows(debtRows);
        setSummary(debtSummary);
      })
      .catch((err) => {
        const message = humanError(err);
        setLoadError(message);
      })
      .finally(() => setLoading(false));
  }, [status, search, toast]);

  useEffect(() => {
    const timer = window.setTimeout(load, 180);
    return () => window.clearTimeout(timer);
  }, [load]);

  useEffect(() => {
    loadCustomers();
  }, [loadCustomers]);

  useEffect(() => {
    settingsApi.get().then(setSettings).catch(() => undefined);
  }, []);

  function openAdd() {
    setNewCustomerId("");
    setNewAmount("");
    setNewNote("");
    setAdding(true);
    loadCustomers();
  }

  async function submitNewDebt() {
    if (creating) return;
    const customer = customers.find((item) => item.id === Number(newCustomerId));
    const value = Number(digitsOnly(newAmount));
    if (!customer) return toast("error", "Pilih pelanggan terlebih dahulu.");
    if (value <= 0) return toast("error", "Nominal utang harus lebih dari nol.");

    setCreating(true);
    try {
      const description = newNote.trim() || "Utang manual";
      const sale = await salesApi.checkout({
        items: [
          {
            productId: null,
            name: description,
            code: "UTANG",
            price: value,
            qty: 1,
          },
        ],
        discount: 0,
        paid: 0,
        method: "utang",
        customerId: customer.id,
        note: `Utang manual: ${description}`,
      });
      toast(
        "success",
        `Utang ${customer.name} sebesar ${formatRupiah(value)} tercatat dengan invoice ${sale.invoice}.`,
      );
      setAdding(false);
      setNewAmount("");
      setNewNote("");
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setCreating(false);
    }
  }

  const openPay = (debt: Debt) => {
    setPaying(debt);
    setAmount(String(debt.amount - debt.paid));
  };

  const submitPay = async () => {
    if (!paying) return;
    const value = Number(digitsOnly(amount));
    if (value <= 0) return toast("error", "Nominal pembayaran harus lebih dari nol.");
    if (value > paying.amount - paying.paid) {
      return toast("error", "Nominal melebihi sisa utang.");
    }
    setSaving(true);
    try {
      await debtsApi.pay(paying.id, value);
      toast("success", "Pembayaran utang dicatat.");
      setPaying(null);
      setAmount("");
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSaving(false);
    }
  };

  const openReceipt = (debt: Debt) => {
    setReceipt(debt);
  };

  const saveReceiptPdf = () => {
    if (!receipt) return;
    setSavingPdf(true);
    try {
      printDebtReceipt(receipt, settings);
      toast("info", "Dialog cetak dibuka. Pilih Simpan sebagai PDF.");
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSavingPdf(false);
    }
  };

  const saveReceiptPngFile = async () => {
    if (!receipt) return;
    setSavingPng(true);
    try {
      const fileName = receiptFileName(receipt.invoice, "Struk-Utang");
      const saved = await saveReceiptPng(debtReceiptBlocks(receipt, settings), fileName);
      if (saved) toast("success", `Struk utang disimpan sebagai ${fileName}.`);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSavingPng(false);
    }
  };

  const printReceipt = async () => {
    if (!receipt) return;
    setPrinting(true);
    try {
      await debtsApi.printReceipt(receipt.id);
      toast("success", "Struk utang dikirim ke printer.");
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setPrinting(false);
    }
  };

  const outstanding = summary?.outstanding;

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Utang</h1>
          <p>Pantau piutang pelanggan dan catat pembayaran.</p>
        </div>
        <div className="page-actions">
          <button type="button" className="btn btn-primary" onClick={openAdd}>
            <IconPlus size={15} /> Catat Utang
          </button>
        </div>
      </header>

      <div className="stat-grid">
        <div className="card stat-card">
          <div className="stat-icon amber"><IconWallet size={18} /></div>
          <div>
            <p className="stat-label">Total Piutang</p>
            <p className="stat-value">{outstanding === undefined ? "—" : formatRupiah(outstanding)}</p>
          </div>
        </div>
        <div className="card stat-card">
          <div className="stat-icon brand"><IconBanknote size={18} /></div>
          <div>
            <p className="stat-label">Belum Bayar</p>
            <p className="stat-value">{summary?.unpaidCount ?? "—"}</p>
          </div>
        </div>
        <div className="card stat-card">
          <div className="stat-icon blue"><IconBanknote size={18} /></div>
          <div>
            <p className="stat-label">Dibayar Sebagian</p>
            <p className="stat-value">{summary?.partialCount ?? "—"}</p>
          </div>
        </div>
        <div className="card stat-card">
          <div className="stat-icon green"><IconBanknote size={18} /></div>
          <div>
            <p className="stat-label">Lunas</p>
            <p className="stat-value">{summary?.paidCount ?? "—"}</p>
          </div>
        </div>
      </div>

      <div className="toolbar">
        <div className="search-box">
          <IconSearch size={15} />
          <input
            className="input"
            aria-label="Cari invoice atau pelanggan"
            placeholder="Cari invoice atau pelanggan..."
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
        <div className="filter-pills">
          {(["ALL", "UNPAID", "PARTIAL", "PAID"] as const).map((value) => (
            <button
              key={value}
              type="button"
              className={status === value ? "active" : ""}
              onClick={() => setStatus(value)}
            >
              {value === "ALL" ? "Semua" : DEBT_STATUS_LABEL[value]}
            </button>
          ))}
        </div>
      </div>

      <section className="card">
        {loading ? (
          <div className="loading-row"><span className="spinner" /> Memuat utang...</div>
        ) : loadError ? (
          <ErrorState title="Data utang gagal dimuat" description={loadError} onRetry={load} />
        ) : rows.length === 0 ? (
          <div className="empty-state">
            <div className="empty-icon"><IconWallet size={30} /></div>
            <p className="empty-title">Tidak ada catatan utang</p>
            <p className="empty-description">
              Transaksi dengan metode utang atau utang yang dicatat manual akan muncul di sini.
            </p>
          </div>
        ) : (
          <div className="table-wrap">
            <table className="data-table debts-table responsive-table">
              <thead>
                <tr>
                  <th>Invoice</th>
                  <th>Pelanggan</th>
                  <th className="num">Total Utang</th>
                  <th className="num">Dibayar</th>
                  <th className="num">Sisa</th>
                  <th>Status</th>
                  <th className="num">Tanggal</th>
                  <th className="actions">Aksi</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((debt) => {
                  const remaining = debt.amount - debt.paid;
                  return (
                    <tr key={debt.id}>
                      <td className="cell-primary">
                        <button type="button" className="card-link mono" onClick={() => setDetail(debt)}>
                          {debt.invoice}
                        </button>
                      </td>
                      <td data-label="Pelanggan">
                        <div className="cell-stack">
                          <p style={{ fontWeight: 600 }}>{debt.customerName}</p>
                          <p className="small muted">{debt.customerPhone ?? "-"}</p>
                        </div>
                      </td>
                      <td className="num" data-label="Total utang">{formatRupiah(debt.amount)}</td>
                      <td className="num" data-label="Dibayar">{formatRupiah(debt.paid)}</td>
                      <td className="num" data-label="Sisa" style={{ fontWeight: 600, color: remaining > 0 ? "var(--amber)" : "var(--green)" }}>
                        {formatRupiah(remaining)}
                      </td>
                      <td data-label="Status">
                        <span
                          className={`badge ${
                            debt.status === "PAID"
                              ? "badge-success"
                              : debt.status === "PARTIAL"
                                ? "badge-warning"
                                : "badge-danger"
                          }`}
                        >
                          {DEBT_STATUS_LABEL[debt.status]}
                        </span>
                      </td>
                      <td className="num nowrap small" data-label="Tanggal">{formatDate(debt.createdAt)}</td>
                      <td className="actions">
                        <div className="row-actions">
                          <button type="button" className="btn btn-secondary btn-sm" onClick={() => openReceipt(debt)}>
                            <IconReceipt size={14} /> Struk
                          </button>
                          <button
                            type="button"
                            className="btn btn-soft btn-sm"
                            disabled={debt.status === "PAID"}
                            onClick={() => openPay(debt)}
                          >
                            <IconBanknote size={14} /> Bayar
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
        open={adding}
        title="Catat Utang Baru"
        subtitle="Buat catatan utang pelanggan tanpa membuka kasir."
        onClose={() => setAdding(false)}
      >
        {customers.length === 0 && loadingCustomers ? (
          <div className="stack">
            <p className="small muted">Memuat daftar pelanggan...</p>
          </div>
        ) : customers.length === 0 ? (
          <div className="stack">
            <p className="small muted">
              Belum ada pelanggan aktif. Tambahkan pelanggan terlebih dahulu di menu Pelanggan,
              lalu catat utangnya di sini.
            </p>
            <div className="form-actions">
              <button type="button" className="btn btn-secondary" onClick={() => setAdding(false)}>
                Tutup
              </button>
            </div>
          </div>
        ) : (
          <div className="stack">
            <label className="field">
              <span>Pelanggan</span>
              <select
                className="select"
                value={newCustomerId}
                onChange={(event) => setNewCustomerId(event.target.value)}
                autoFocus
              >
                <option value="">Pilih pelanggan...</option>
                {customers.map((customer) => (
                  <option key={customer.id} value={customer.id}>
                    {customer.name}
                    {customer.phone ? ` · ${customer.phone}` : ""}
                  </option>
                ))}
              </select>
            </label>
            <label className="field">
              <span>Keterangan utang</span>
              <input
                className="input"
                value={newNote}
                onChange={(event) => setNewNote(event.target.value)}
                maxLength={120}
                placeholder="mis. Servis bulan lalu"
              />
            </label>
            <label className="field">
              <span>Nominal utang</span>
              <input
                className="input"
                inputMode="numeric"
                value={newAmount}
                onChange={(event) => setNewAmount(digitsOnly(event.target.value))}
                placeholder="0"
              />
            </label>
            {newAmount ? (
              <p className="small muted" style={{ marginTop: "-0.35rem" }}>
                {formatRupiah(Number(digitsOnly(newAmount)))}
              </p>
            ) : null}
            <p className="small muted">
              Utang dicatat sebagai transaksi utang baru dengan invoice. Stok tidak berubah
              karena tidak ada produk yang dipotong.
            </p>
            <div className="form-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => setAdding(false)}
                disabled={creating}
              >
                Batal
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={submitNewDebt}
                disabled={
                  creating ||
                  !newCustomerId ||
                  Number(digitsOnly(newAmount)) <= 0
                }
              >
                {creating ? "Menyimpan..." : "Simpan Utang"}
              </button>
            </div>
          </div>
        )}
      </Modal>

      <Modal
        open={paying !== null}
        title="Bayar Utang"
        subtitle={paying ? `${paying.customerName} · ${paying.invoice}` : undefined}
        onClose={() => setPaying(null)}
      >
        {paying ? (
          <div className="stack">
            <div className="payment-total">
              <span>Sisa utang</span>
              <strong>{formatRupiah(paying.amount - paying.paid)}</strong>
            </div>
            <label className="field">
              <span>Nominal pembayaran</span>
              <input
                className="input"
                inputMode="numeric"
                value={amount}
                onChange={(event) => setAmount(digitsOnly(event.target.value))}
                autoFocus
                onKeyDown={(event) => {
                  if (event.key === "Enter") void submitPay();
                }}
              />
            </label>
            <div className="quick-amounts">
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => setAmount(String(paying.amount - paying.paid))}
              >
                Lunasi
              </button>
              {[50_000, 100_000, 200_000].map((value) => (
                <button key={value} type="button" className="btn btn-secondary btn-sm" onClick={() => setAmount(String(value))}>
                  {formatRupiah(value)}
                </button>
              ))}
            </div>
            <div className="form-actions">
              <button type="button" className="btn btn-secondary" onClick={() => setPaying(null)}>Batal</button>
              <button type="button" className="btn btn-primary" onClick={submitPay} disabled={saving}>
                {saving ? "Menyimpan..." : "Simpan Pembayaran"}
              </button>
            </div>
          </div>
        ) : null}
      </Modal>

      <Modal
        open={detail !== null}
        title="Detail Utang"
        subtitle={detail ? detail.invoice : undefined}
        onClose={() => setDetail(null)}
        wide
      >
        {detail ? (
          <div className="stack">
            <div className="row-between">
              <div>
                <p style={{ fontWeight: 600 }}>{detail.customerName}</p>
                <p className="small muted">{detail.customerPhone ?? "-"}</p>
              </div>
              <span className={`badge ${detail.status === "PAID" ? "badge-success" : detail.status === "PARTIAL" ? "badge-warning" : "badge-danger"}`}>
                {DEBT_STATUS_LABEL[detail.status]}
              </span>
            </div>
            <div className="table-wrap card">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Item</th>
                    <th className="num">Qty</th>
                    <th className="num">Harga</th>
                    <th className="num">Total</th>
                  </tr>
                </thead>
                <tbody>
                  {detail.items.map((item, index) => (
                    <tr key={`${item.name}-${index}`}>
                      <td className="debt-item-name">{item.name}</td>
                      <td className="num">{item.qty}</td>
                      <td className="num">{formatRupiah(item.price)}</td>
                      <td className="num">{formatRupiah(item.lineTotal)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div className="kv"><span>Total transaksi</span><strong>{formatRupiah(detail.transactionTotal)}</strong></div>
            <div className="kv"><span>Dibayar saat transaksi</span><strong>{formatRupiah(detail.transactionPaid)}</strong></div>
            <div className="kv"><span>Total utang</span><strong>{formatRupiah(detail.amount)}</strong></div>
            <div className="kv"><span>Sudah dibayar</span><strong>{formatRupiah(detail.paid)}</strong></div>
            <div className="kv"><span>Sisa</span><strong className="text-amber">{formatRupiah(detail.amount - detail.paid)}</strong></div>
            <div className="form-actions">
              <button type="button" className="btn btn-secondary" onClick={() => setDetail(null)}>Tutup</button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  setDetail(null);
                  openReceipt(detail);
                }}
              >
                <IconReceipt size={15} /> Lihat Struk
              </button>
            </div>
          </div>
        ) : null}
      </Modal>

      <Modal
        open={receipt !== null}
        title="Struk Utang"
        subtitle={receipt ? `${receipt.customerName} · ${receipt.invoice}` : undefined}
        onClose={() => setReceipt(null)}
        wide
      >
        {receipt ? (
          <div className="stack">
            <DebtReceiptView debt={receipt} settings={settings} />
            <div className="form-actions">
              <button type="button" className="btn btn-secondary" onClick={() => setReceipt(null)}>Tutup</button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => void saveReceiptPngFile()}
                disabled={savingPng || savingPdf || printing}
              >
                <IconDownload size={15} /> {savingPng ? "Menyimpan..." : "Simpan PNG"}
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={saveReceiptPdf}
                disabled={savingPdf || savingPng || printing}
              >
                <IconDownload size={15} /> {savingPdf ? "Menyiapkan..." : "Simpan PDF"}
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => void printReceipt()}
                disabled={printing || savingPdf || savingPng}
              >
                <IconPrint size={15} /> {printing ? "Mencetak..." : "Cetak Struk"}
              </button>
            </div>
          </div>
        ) : null}
      </Modal>
    </div>
  );
}