import { useCallback, useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { databaseApi, onlineLabel, syncLabel, type DatabaseConfigView, type DatabaseMode, type DatabaseStatus, type DatabaseTestResult, type SyncFailureSummary } from "../database";
import { humanError } from "../errors";
import { Modal, useToast } from "../ui";
import BackupSection from "./BackupSection";

function when(value: string | null) {
 if (!value) return "Belum pernah";
 const date = new Date(value);
 return Number.isNaN(date.getTime()) ? value : date.toLocaleString("id-ID");
}

export default function DatabaseSettingsSection({ isOwner }: { isOwner: boolean }) {
 const toast = useToast();
 const [status, setStatus] = useState<DatabaseStatus | null>(null);
 const [config, setConfig] = useState<DatabaseConfigView | null>(null);
 const [error, setError] = useState<string | null>(null);
 const [busy, setBusy] = useState(false);
 const [open, setOpen] = useState(false);
 const [mode, setMode] = useState<DatabaseMode>("local");
 const [url, setUrl] = useState("");
 const [key, setKey] = useState("");
 const [sheetsUrl, setSheetsUrl] = useState("");
 const [sheetsToken, setSheetsToken] = useState("");
 const [firebaseProject, setFirebaseProject] = useState("");
 const [firebaseApiKey, setFirebaseApiKey] = useState("");
 const [firebaseEmail, setFirebaseEmail] = useState("");
 const [firebasePassword, setFirebasePassword] = useState("");
 const [storeId, setStoreId] = useState("");
 const [storeName, setStoreName] = useState("");
 const [test, setTest] = useState<DatabaseTestResult | null>(null);
 const [schema, setSchema] = useState<string | null>(null);
 const [showSchema, setShowSchema] = useState(false);
 const [syncFailures, setSyncFailures] = useState<SyncFailureSummary[] | null>(null);
 const [loadingSyncFailures, setLoadingSyncFailures] = useState(false);

 const load = useCallback(async () => {
  setError(null);
  try {
   const next = await databaseApi.status();
   setStatus(next);
   if (isOwner) setConfig(await databaseApi.config());
  } catch (err) {
   setError(humanError(err));
  }
 }, [isOwner]);

 useEffect(() => { void load(); }, [load, isOwner]);

 // Segarkan status sinkronisasi saat panel terbuka, kecuali modal edit sedang aktif.
 useEffect(() => {
  if (open || status?.mode === "local") return;
  const timer = window.setInterval(() => { void load(); }, 5000);
  return () => window.clearInterval(timer);
 }, [open, status?.mode, load]);

 function startEdit() {
  if (!config) return;
  setMode(config.mode);
  setUrl(config.supabaseUrl);
  setKey(config.supabaseKey);
  setSheetsUrl(config.sheetsUrl);
  setSheetsToken(config.sheetsToken);
  setFirebaseProject(config.firebaseProject);
  setFirebaseApiKey(config.firebaseApiKey);
  setFirebaseEmail(config.firebaseEmail);
  setFirebasePassword(config.firebasePassword);
  setStoreId(config.storeId);
  setStoreName(config.storeName);
  setTest(null);
  setShowSchema(false);
  setError(null);
  setOpen(true);
 }

 async function runTest() {
  setBusy(true);
  setError(null);
  try {
   const result = await databaseApi.test({
    mode,
    supabaseUrl: url,
    supabaseKey: key,
    sheetsUrl,
    sheetsToken,
    firebaseProject,
    firebaseApiKey,
    firebaseEmail,
    firebasePassword,
    storeId: storeId || undefined,
    // Hanya tes toko yang sedang terpasang yang boleh lolos walau belum punya akun tersinkron.
    allowEmpty: Boolean(config?.storeId && storeId.trim().toLowerCase() === config.storeId.toLowerCase()),
   });
   setTest(result);
   if (mode === "supabase" && result.ok && !result.schemaReady) {
    setShowSchema(true);
    if (schema === null) setSchema(await databaseApi.schemaSql());
   } else {
    setShowSchema(false);
   }
  } catch (err) {
   setError(humanError(err));
  } finally {
   setBusy(false);
  }
 }

 async function save() {
  if (mode !== "local" && (!test?.ok || !test.schemaReady)) {
   setError(mode === "sheets" ? "Tes koneksi Google Sheets terlebih dahulu." : mode === "firestore" ? "Tes koneksi Firestore terlebih dahulu." : "Tes koneksi dan skema Supabase terlebih dahulu.");
   return;
  }
  // Jangan simpan hasil tes untuk URL/ID toko lain.
  if (mode !== "local" && test && test.storeId !== storeId.trim().toLowerCase()) {
   setError("Tes ulang koneksi setelah mengubah URL atau ID toko.");
   return;
  }
  setBusy(true);
  setError(null);
  try {
   const next = await databaseApi.save({
    mode,
    supabaseUrl: mode === "supabase" ? url : undefined,
    supabaseKey: mode === "supabase" ? key : undefined,
    sheetsUrl: mode === "sheets" ? sheetsUrl : undefined,
    sheetsToken: mode === "sheets" ? sheetsToken : undefined,
    firebaseProject: mode === "firestore" ? firebaseProject : undefined,
    firebaseApiKey: mode === "firestore" ? firebaseApiKey : undefined,
    firebaseEmail: mode === "firestore" ? firebaseEmail : undefined,
    firebasePassword: mode === "firestore" ? firebasePassword : undefined,
    storeId: mode !== "local" ? storeId.trim() : undefined,
    storeName: mode !== "local" ? storeName : undefined,
   });
   setStatus(next);
   setOpen(false);
   setTest(null);
   setShowSchema(false);
   toast(
    "success",
    mode === "sheets" ? "Koneksi Google Sheets disimpan. Sinkronisasi berjalan." : mode === "firestore" ? "Koneksi Firestore disimpan. Sinkronisasi berjalan." : mode === "supabase" ? "Koneksi Supabase disimpan. Sinkronisasi berjalan." : "Mode SQLite lokal aktif.",
   );
   await load();
  } catch (err) {
   setError(humanError(err));
  } finally {
   setBusy(false);
  }
 }

 async function syncNow() {
  setBusy(true);
  try {
   const next = await databaseApi.syncNow();
   setStatus(next);
   toast(next.sync.failed > 0 ? "error" : "success", next.sync.failed > 0 ? `${next.sync.failed} event masih gagal diterapkan.` : "Sinkronisasi selesai.");
  } catch (err) {
   toast("error", humanError(err));
  } finally {
   setBusy(false);
  }
 }

 async function retryFailed() {
  setBusy(true);
  try {
   const next = await databaseApi.retryFailed();
   setStatus(next);
   toast(next.sync.failed > 0 ? "error" : "success", next.sync.failed > 0 ? `${next.sync.failed} event masih gagal. Perbaiki data yang bentrok lalu coba lagi.` : "Event yang gagal sudah diterapkan ulang.");
  } catch (err) {
   toast("error", humanError(err));
   await load();
  } finally {
   setBusy(false);
  }
 }

 async function loadSyncFailures() {
  setLoadingSyncFailures(true);
  try {
   setSyncFailures(await databaseApi.syncFailures());
  } catch (err) {
   toast("error", humanError(err));
  } finally {
   setLoadingSyncFailures(false);
  }
 }

 async function copySyncFailures() {
  if (!syncFailures) return;
  if (!navigator.clipboard?.writeText) {
   toast("error", "Clipboard tidak tersedia. Salin pesan diagnostik yang tampil.");
   return;
  }
  try {
   await navigator.clipboard.writeText(
    syncFailures.map(({ count, message }) => `${count} event: ${message}`).join("\n"),
   );
   toast("success", "Diagnostik event gagal disalin.");
  } catch (err) {
   toast("error", humanError(err));
  }
 }

 if (!status) {
  return <section className="card card-pad"><div className="loading-row"><span className="spinner" /> Memuat database...</div></section>;
 }

 const online = status.mode !== "local";
 const isSheets = status.mode === "sheets";
 const isFirestore = status.mode === "firestore";
 const canTest =
  mode === "sheets"
   ? Boolean(sheetsUrl.trim() && sheetsToken.trim())
   : mode === "firestore"
    ? Boolean(firebaseProject.trim() && firebaseApiKey.trim() && firebaseEmail.trim() && firebasePassword.trim())
    : Boolean(url.trim() && key.trim());
 const healthy = status.sync.state === "idle" && !status.sync.lastError && status.sync.failed === 0 && status.sync.pending === 0;
 const realtimeLabel = status.sync.realtime === "connected" ? "Aktif (websocket)" : status.sync.realtime === "connecting" ? "Menghubungkan..." : status.sync.realtime === "reconnecting" ? "Menyambung ulang" : "Polling 4 detik";
 const realtimeClass = status.sync.realtime === "connected" ? "success" : status.sync.realtime === "reconnecting" ? "warning" : "";
 const badgeClass = !online ? "badge-neutral" : status.sync.lastError ? "badge-danger" : status.sync.failed > 0 || status.sync.pending > 0 ? "badge-warning" : "badge-success";
 const projectRef = test?.projectRef ?? "";

 return (
  <>
   <section className="card card-pad">
    <div className="report-card-head">
     <div>
      <h3 className="section-title" style={{ marginBottom: "0.35rem" }}>Database</h3>
      <p className="card-subtitle">SQLite lokal selalu menjadi cache. Supabase, Google Sheets, atau Firestore menyinkronkan data antar perangkat.</p>
     </div>
     <span className={`badge ${badgeClass}`}>{onlineLabel(status.mode)}</span>
    </div>

    {error ? <p className="error" role="alert" style={{ marginTop: "0.5rem" }}>{error}</p> : null}

    <div className="db-status-grid">
     <div><span>Status</span><strong className={online ? (status.sync.lastError ? "error" : status.sync.failed > 0 || status.sync.pending > 0 ? "warning" : healthy ? "success" : "") : ""}>{online ? syncLabel(status.sync) : "Offline di perangkat ini"}</strong></div>
     {online && !isSheets && !isFirestore ? <div><span>Realtime</span><strong className={realtimeClass}>{realtimeLabel}</strong></div> : null}
     {isSheets ? <div><span>Metode</span><strong>Polling Apps Script</strong></div> : null}
     {isFirestore ? <div><span>Metode</span><strong>Polling Firestore</strong></div> : null}
     <div><span>Sinkron terakhir</span><strong>{online ? when(status.sync.lastSync) : "—"}</strong></div>
     <div><span>Perangkat</span><strong>{status.deviceName}</strong></div>
     <div><span>Kode perangkat</span><strong className="mono">{status.deviceCode || "—"}</strong></div>
     {isOwner ? (
      <div><span>ID toko</span><strong className="mono">{status.storeId || "Belum dibuat"}</strong></div>
     ) : null}
    </div>

    {online && status.sync.pending > 0 ? <p className="small muted">{status.sync.pending} perubahan menunggu koneksi.</p> : null}
    {online && status.sync.failed > 0 ? <p className="small error">{status.sync.failed} event gagal diterapkan. Periksa bentrok kode produk, nomor telepon, atau username.</p> : null}
    {online && status.sync.lastError ? <p className="small error">{status.sync.lastError}</p> : null}
    {online && isOwner && status.sync.failed > 0 ? (
     <div className="stack">
      <button type="button" className="btn btn-secondary" onClick={() => void loadSyncFailures()} disabled={loadingSyncFailures}>
       {loadingSyncFailures ? "Memuat diagnostik..." : "Lihat diagnostik event gagal"}
      </button>
      {syncFailures ? (
       <div className="stack">
        <p className="small muted">Diagnostik sementara hanya memuat pesan error dan jumlah event, tanpa ID atau payload.</p>
        <pre className="small" style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
         {syncFailures.length
          ? syncFailures.map(({ count, message }) => `${count} event: ${message}`).join("\n")
          : "Tidak ada detail event gagal yang tersimpan."}
        </pre>
        {syncFailures.length ? (
         <button type="button" className="btn btn-secondary" onClick={() => void copySyncFailures()}>Salin diagnostik</button>
        ) : null}
       </div>
      ) : null}
     </div>
    ) : null}

    <div className="action-row db-actions">
     {online && isOwner ? (
      <button type="button" className="btn btn-secondary" onClick={() => void syncNow()} disabled={busy}>Sinkron sekarang</button>
     ) : null}
     {online && isOwner && status.sync.failed > 0 ? (
      <button type="button" className="btn btn-secondary" onClick={() => void retryFailed()} disabled={busy}>Terapkan ulang event gagal</button>
     ) : null}
     {online && isOwner && status.storeId ? (
      <button type="button" className="btn btn-secondary" onClick={() => void navigator.clipboard?.writeText(status.storeId)}>Salin ID toko</button>
     ) : null}
     {isOwner ? <button type="button" className="btn btn-primary" onClick={startEdit}>Ubah koneksi</button> : null}
    </div>
   </section>

   {isOwner ? <BackupSection /> : null}

   <Modal open={open} title="Koneksi database" subtitle="Pilih penyimpanan data untuk toko ini." onClose={() => { if (!busy) setOpen(false); }}>
    <div className="stack">
     <div className="segmented" role="group" aria-label="Mode database">
      <button type="button" className={mode === "local" ? "active" : ""} onClick={() => { setMode("local"); setTest(null); }}>SQLite lokal</button>
      <button type="button" className={mode === "supabase" ? "active" : ""} onClick={() => { setMode("supabase"); setTest(null); }}>Supabase online</button>
      <button type="button" className={mode === "sheets" ? "active" : ""} onClick={() => { setMode("sheets"); setTest(null); }}>Google Sheets</button>
      <button type="button" className={mode === "firestore" ? "active" : ""} onClick={() => { setMode("firestore"); setTest(null); }}>Firestore</button>
     </div>

     {mode === "local" ? (
      <p className="small muted">Data tetap di perangkat ini. Mode ini tidak menyinkronkan transaksi ke perangkat lain.</p>
     ) : (
      <>
       {mode === "supabase" ? (
        <>
         <label className="field"><span>URL proyek</span><input className="input" value={url} onChange={(e) => { setUrl(e.target.value); setTest(null); }} placeholder="https://xxxx.supabase.co" /></label>
         <label className="field"><span>Publishable / anon key</span><input className="input" type="password" value={key} onChange={(e) => { setKey(e.target.value); setTest(null); }} autoComplete="off" /></label>
        </>
       ) : mode === "sheets" ? (
        <>
         <label className="field"><span>URL Web App Apps Script</span><input className="input" value={sheetsUrl} onChange={(e) => { setSheetsUrl(e.target.value); setTest(null); }} placeholder="https://script.google.com/macros/s/.../exec" /></label>
         <label className="field"><span>Token Apps Script</span><input className="input" type="password" value={sheetsToken} onChange={(e) => { setSheetsToken(e.target.value); setTest(null); }} autoComplete="off" /></label>
        </>
       ) : (
        <>
         <label className="field"><span>Project ID Firebase</span><input className="input" value={firebaseProject} onChange={(e) => { setFirebaseProject(e.target.value); setTest(null); }} placeholder="rizkimotor-1a2b3" /></label>
         <label className="field"><span>Web API key</span><input className="input" type="password" value={firebaseApiKey} onChange={(e) => { setFirebaseApiKey(e.target.value); setTest(null); }} placeholder="AIza..." autoComplete="off" /></label>
         <label className="field"><span>Email akun Firebase</span><input className="input" type="email" value={firebaseEmail} onChange={(e) => { setFirebaseEmail(e.target.value); setTest(null); }} autoComplete="off" /></label>
         <label className="field"><span>Password akun Firebase</span><input className="input" type="password" value={firebasePassword} onChange={(e) => { setFirebasePassword(e.target.value); setTest(null); }} autoComplete="off" /></label>
        </>
       )}
       <label className="field"><span>ID toko</span><input className="input mono" value={storeId} onChange={(e) => { setStoreId(e.target.value.trim()); setTest(null); }} placeholder={config?.storeId ? "ID toko saat ini" : "Kosongkan untuk membuat ID baru"} /></label>
       <label className="field"><span>Nama toko</span><input className="input" value={storeName} onChange={(e) => setStoreName(e.target.value)} /></label>
       <p className="db-hint">Isi ID toko yang sama hanya dari perangkat baru untuk bergabung. {config?.storeId ? "Kosongkan ID untuk mempertahankan toko saat ini." : "Kosongkan ID untuk membuat toko online baru dari data perangkat ini."} {mode === "supabase" ? "Jangan memakai service_role/secret key." : mode === "firestore" ? "Semua perangkat toko memakai satu akun Firebase yang sama." : "Token harus sama dengan Script Property TOKEN di Apps Script."}</p>
       <div className="db-test-row">
        <button type="button" className="btn btn-secondary" onClick={() => void runTest()} disabled={busy || !canTest}>Tes koneksi</button>
        {test ? <span className={`db-test ${test.ok && test.schemaReady ? "ok" : "warn"}`}>{test.message}</span> : null}
       </div>
       {showSchema && schema ? (
        <div className="schema-box">
         <div className="schema-head">
          <strong>Skema Supabase belum dibuat</strong>
          <button type="button" className="link-button" onClick={() => setShowSchema(false)}>Tutup</button>
         </div>
         <p>Buka SQL Editor proyek, tempel SQL di bawah, jalankan sekali, lalu tes koneksi lagi.</p>
         <div className="schema-actions">
          {projectRef ? (
           <button type="button" className="btn" onClick={() => { void openUrl(`https://supabase.com/dashboard/project/${projectRef}/sql/new`).catch(() => setError("Tidak bisa membuka browser. Salin SQL lalu buka SQL Editor secara manual.")); }}>Buka SQL Editor</button>
          ) : null}
          <button type="button" className="btn" onClick={() => void navigator.clipboard?.writeText(schema)}>Salin SQL</button>
         </div>
         <textarea className="schema-sql" readOnly value={schema} rows={8} />
        </div>
       ) : null}
      </>
     )}

     {error ? <p className="error" role="alert">{error}</p> : null}
     <div className="form-actions">
      <button type="button" className="btn btn-secondary" onClick={() => setOpen(false)} disabled={busy}>Batal</button>
      <button type="button" className="btn btn-primary" onClick={() => void save()} disabled={busy || (mode !== "local" && (!test?.ok || !test.schemaReady))}>
       {busy ? "Menyimpan..." : "Simpan koneksi"}
      </button>
     </div>
    </div>
   </Modal>
  </>
 );
}
