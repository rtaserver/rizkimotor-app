import { useState, type FormEvent } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { databaseApi, type DatabaseTestResult } from "../database";
import { humanError } from "../errors";
import logo from "../assets/logo.png";

type Props = { onDone: () => void };

const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const isStoreUuid = (value: string) => UUID_PATTERN.test(value);

const projectRefFrom = (url: string) => {
 try {
  return new URL(url.trim()).hostname.split(".")[0]?.toLowerCase() ?? "";
 } catch {
  return "";
 }
};

export function DatabaseSetupPage({ onDone }: Props) {
 const [mode, setMode] = useState<"local" | "supabase">("local");
 const [url, setUrl] = useState("");
 const [key, setKey] = useState("");
 const [storeMode, setStoreMode] = useState<"new" | "join">("new");
 const [storeId, setStoreId] = useState("");
 const [storeName, setStoreName] = useState("");
 const [test, setTest] = useState<DatabaseTestResult | null>(null);
 const [schema, setSchema] = useState<string | null>(null);
 const [showSchema, setShowSchema] = useState(false);
 const [busy, setBusy] = useState(false);
 const [error, setError] = useState<string | null>(null);

 function pick(next: "local" | "supabase") {
  setMode(next);
  setTest(null);
  setError(null);
  setShowSchema(false);
 }

 async function runTest() {
  setBusy(true);
  setError(null);
  try {
   const result = await databaseApi.test({ supabaseUrl: url, supabaseKey: key, storeId: storeMode === "join" ? storeId : undefined });
   setTest(result);
   if (result.ok && !result.schemaReady) {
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

 async function submit(e: FormEvent) {
  e.preventDefault();
  setError(null);
  // Hasil tes lama tidak boleh dipakai untuk URL atau ID toko yang sudah diganti.
  const testedStoreId = storeMode === "join" ? storeId.trim().toLowerCase() : "";
  if (mode === "supabase" && (!test?.ok || test.projectRef !== projectRefFrom(url) || test.storeId !== testedStoreId)) {
   setError("Tes koneksi Supabase untuk URL dan ID toko ini terlebih dahulu.");
   return;
  }
  if (mode === "supabase" && !test?.schemaReady) {
   setError("Skema Supabase belum siap. Jalankan SQL skema lalu tes ulang.");
   return;
  }
  if (mode === "supabase" && storeMode === "join" && !isStoreUuid(storeId.trim())) {
   setError("ID toko harus berupa UUID dari perangkat pertama.");
   return;
  }
  setBusy(true);
  try {
   await databaseApi.save({
    mode,
    supabaseUrl: mode === "supabase" ? url : undefined,
    supabaseKey: mode === "supabase" ? key : undefined,
    storeId: mode === "supabase" && storeMode === "join" ? storeId : undefined,
    storeName: mode === "supabase" ? storeName : undefined,
   });
   onDone();
  } catch (err) {
   setError(humanError(err));
  } finally {
   setBusy(false);
  }
 }

 const projectRef = test?.projectRef ?? "";

 return (
  <main className="auth-screen">
   <div className="auth-shell">
    <section className="auth-card wide">
     <div className="auth-card-brand">
      <img className="brand-logo" src={logo} alt="" />
      <div>
       <strong>RIZKI MOTOR</strong>
       <span>Point of Sale · Bengkel</span>
      </div>
     </div>
     <div className="auth-card-head">
      <span className="step-chip">Langkah 1 dari 2</span>
      <h1>Pilih database</h1>
      <p>Data lokal tetap bisa dipakai tanpa internet. Aktifkan Supabase jika toko punya lebih dari satu perangkat.</p>
     </div>

     <div className="db-choice-grid">
      <button type="button" className={`db-choice${mode === "local" ? " active" : ""}`} onClick={() => pick("local")}>
       <span className="db-choice-icon">▣</span>
       <strong>SQLite lokal</strong>
       <span>Offline penuh, data hanya di perangkat ini.</span>
      </button>
      <button type="button" className={`db-choice${mode === "supabase" ? " active" : ""}`} onClick={() => pick("supabase")}>
       <span className="db-choice-icon">☁</span>
       <strong>Supabase online</strong>
       <span>Sinkron antar perangkat via Realtime, dengan polling dan cache lokal.</span>
      </button>
     </div>

     <form className="stack" onSubmit={submit}>
      {mode === "supabase" && (
       <>
        <label>
         URL proyek
         <input value={url} onChange={(e) => { setUrl(e.target.value); setTest(null); }} placeholder="https://xxxx.supabase.co" required />
        </label>
        <label>
         Publishable / anon key
         <input type="password" value={key} onChange={(e) => { setKey(e.target.value); setTest(null); }} placeholder="sb_publishable_... atau anon key" required autoComplete="off" />
        </label>
        <p className="db-hint">Jangan memakai service_role/secret key di aplikasi desktop.</p>
        <div className="segmented" role="group" aria-label="Mode toko">
         <button type="button" className={storeMode === "new" ? "active" : ""} onClick={() => { setStoreMode("new"); setTest(null); }}>Buat toko baru</button>
         <button type="button" className={storeMode === "join" ? "active" : ""} onClick={() => { setStoreMode("join"); setTest(null); }}>Gabung toko</button>
        </div>
        {storeMode === "join" && (
         <label>
          ID toko
          <input value={storeId} onChange={(e) => { setStoreId(e.target.value.trim()); setTest(null); }} placeholder="UUID dari perangkat pertama" required />
         </label>
        )}
        <label>
         Nama toko (opsional)
         <input value={storeName} onChange={(e) => setStoreName(e.target.value)} placeholder="RIZKI MOTOR" />
        </label>
        <div className="db-test-row">
         <button type="button" className="btn" onClick={runTest} disabled={busy || !url.trim() || !key.trim()}>
          {busy ? "Menguji..." : "Tes koneksi"}
         </button>
         {test && <span className={`db-test ${test.ok && test.schemaReady ? "ok" : "warn"}`}>{test.message}</span>}
        </div>
        {showSchema && schema && (
         <div className="schema-box">
          <div className="schema-head">
           <strong>Skema Supabase belum dibuat</strong>
           <button type="button" className="link-button" onClick={() => setShowSchema(false)}>Tutup</button>
          </div>
          <p>Buka SQL Editor proyek, tempel SQL di bawah, jalankan, lalu tes koneksi lagi. Ulangi setelah pembaruan agar trigger Realtime ikut terpasang.</p>
          <div className="schema-actions">
           <button type="button" className="btn" onClick={() => { void openUrl(`https://supabase.com/dashboard/project/${projectRef}/sql/new`).catch(() => setError("Tidak bisa membuka browser. Salin SQL lalu buka SQL Editor secara manual.")); }}>Buka SQL Editor</button>
           <button type="button" className="btn" onClick={() => void navigator.clipboard?.writeText(schema)}>Salin SQL</button>
          </div>
          <textarea className="schema-sql" readOnly value={schema} rows={8} />
         </div>
        )}
       </>
      )}
      {error && <p className="error" role="alert">{error}</p>}
      <button type="submit" className="primary" disabled={busy}>
       {busy ? "Menyimpan..." : mode === "local" ? "Gunakan SQLite lokal" : "Simpan & lanjutkan"}
      </button>
     </form>
    </section>
   </div>
  </main>
 );
}
