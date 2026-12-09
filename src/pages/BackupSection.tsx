import { useCallback, useEffect, useState } from "react";
import { backupApi, formatBytes, type BackupEntry } from "../backup";
import { humanError } from "../errors";
import { Modal, useToast } from "../ui";

function when(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString("id-ID");
}

const rowStyle = {
  display: "flex",
  alignItems: "center",
  justifyContent: "space-between",
  gap: "0.75rem",
  padding: "0.55rem 0",
  borderTop: "1px solid var(--outline-variant)",
} as const;

export default function BackupSection() {
  const toast = useToast();
  const [items, setItems] = useState<BackupEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [target, setTarget] = useState<BackupEntry | null>(null);

  const load = useCallback(async () => {
    setError(null);
    try {
      setItems(await backupApi.list());
    } catch (err) {
      setError(humanError(err));
      setItems([]);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function createNow() {
    setBusy(true);
    setError(null);
    try {
      const entry = await backupApi.create();
      setItems(await backupApi.list());
      toast("success", `Cadangan ${when(entry.createdAt)} dibuat.`);
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setBusy(false);
    }
  }

  async function restoreNow() {
    if (!target) return;
    setBusy(true);
    setError(null);
    try {
      await backupApi.restore(target.name);
      setTarget(null);
      toast("success", "Data dipulihkan. Login lagi untuk memakai data dari cadangan.");
      // Sesi sengaja diakhiri di backend, jadi muat ulang untuk kembali ke login.
      window.setTimeout(() => window.location.reload(), 1500);
    } catch (err) {
      setError(humanError(err));
      setTarget(null);
      setBusy(false);
    }
  }

  return (
    <section className="card card-pad">
      <div className="report-card-head">
        <div>
          <h3 className="section-title" style={{ marginBottom: "0.35rem" }}>Cadangan database</h3>
          <p className="card-subtitle">
            Cadangan dibuat otomatis setiap hari dan disimpan di folder data aplikasi. Lima cadangan terakhir dipakai.
          </p>
        </div>
        <span className="badge badge-neutral">Otomatis harian</span>
      </div>

      {error ? <p className="error" role="alert" style={{ marginTop: "0.5rem" }}>{error}</p> : null}

      {items === null ? (
        <div className="loading-row"><span className="spinner" /> Memuat cadangan...</div>
      ) : items.length === 0 ? (
        <p className="small muted">Belum ada cadangan.</p>
      ) : (
        <ul style={{ listStyle: "none", margin: 0, padding: 0 }}>
          {items.map((item) => (
            <li key={item.name} style={rowStyle}>
              <div className="stack" style={{ gap: "0.15rem" }}>
                <strong>{when(item.createdAt)}</strong>
                <span className="small muted">{formatBytes(item.sizeBytes)}</span>
              </div>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => setTarget(item)}
                disabled={busy}
              >
                Pulihkan
              </button>
            </li>
          ))}
        </ul>
      )}

      <div className="action-row db-actions">
        <button type="button" className="btn btn-secondary" onClick={() => void createNow()} disabled={busy}>
          {busy ? "Memproses..." : "Cadangkan sekarang"}
        </button>
      </div>

      <Modal
        open={Boolean(target)}
        title="Pulihkan data dari cadangan?"
        subtitle={target ? `Cadangan ${when(target.createdAt)}` : undefined}
        onClose={() => { if (!busy) setTarget(null); }}
      >
        <div className="stack">
          <p>
            Semua data sekarang diganti dengan isi cadangan. Aplikasi membuat satu cadangan pengaman dulu, jadi
            pemulihan ini masih bisa dibatalkan.
          </p>
          <p className="small muted">
            Setelah dipulihkan, pengguna harus login lagi. Perangkat mode online akan mengirim ulang data dari
            cadangan saat sinkronisasi berjalan.
          </p>
          {error ? <p className="error" role="alert">{error}</p> : null}
          <div className="form-actions">
            <button type="button" className="btn btn-secondary" onClick={() => setTarget(null)} disabled={busy}>
              Batal
            </button>
            <button type="button" className="btn btn-primary" onClick={() => void restoreNow()} disabled={busy}>
              {busy ? "Memulihkan..." : "Pulihkan data"}
            </button>
          </div>
        </div>
      </Modal>
    </section>
  );
}
