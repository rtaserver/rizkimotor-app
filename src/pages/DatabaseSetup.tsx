import { useState, type FormEvent } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { databaseApi, type DatabaseMode, type DatabaseTestResult } from "../database";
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
 const [mode, setMode] = useState<DatabaseMode>("local");
 const [url, setUrl] = useState("");
 const [key, setKey] = useState("");
 const [sheetsUrl, setSheetsUrl] = useState("");
 const [sheetsToken, setSheetsToken] = useState("");
 const [firebaseProject, setFirebaseProject] = useState("");
 const [firebaseApiKey, setFirebaseApiKey] = useState("");
 const [firebaseEmail, setFirebaseEmail] = useState("");
 const [firebasePassword, setFirebasePassword] = useState("");
 const [storeMode, setStoreMode] = useState<"new" | "join">("new");
 const [storeId, setStoreId] = useState("");
 const [storeName, setStoreName] = useState("");
 const [test, setTest] = useState<DatabaseTestResult | null>(null);
 const [schema, setSchema] = useState<string | null>(null);
 const [showSchema, setShowSchema] = useState(false);
 const [busy, setBusy] = useState(false);
 const [error, setError] = useState<string | null>(null);

 const online = mode !== "local";

 function pick(next: DatabaseMode) {
  setMode(next);
  setTest(null);
  setError(null);
  setShowSchema(false);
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
    storeId: storeMode === "join" ? storeId : undefined,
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

 async function submit(e: FormEvent) {
  e.preventDefault();
  setError(null);
  // Hasil tes lama tidak boleh dipakai untuk URL atau ID toko yang sudah diganti.
  const testedStoreId = storeMode === "join" ? storeId.trim().toLowerCase() : "";
  if (
   online &&
   (!test?.ok ||
    test.storeId !== testedStoreId ||
    (mode === "supabase" && test.projectRef !== projectRefFrom(url)) ||
    (mode === "firestore" && test.projectRef !== firebaseProject.trim().toLowerCase()))
  ) {
   const label = mode === "sheets" ? "Google Sheets" : mode === "firestore" ? "Firestore" : "Supabase";
   setError(`Tes koneksi ${label} untuk data ini terlebih dahulu.`);
   return;
  }
  if (online && !test?.schemaReady) {
   setError(mode === "sheets" ? "Spreadsheet belum siap. Jalankan fungsi siapkan() di Apps Script lalu tes ulang." : mode === "firestore" ? "Firestore belum siap. Periksa project dan aturan Firestore lalu tes ulang." : "Skema Supabase belum siap. Jalankan SQL skema lalu tes ulang.");
   return;
  }
  if (online && storeMode === "join" && !isStoreUuid(storeId.trim())) {
   setError("ID toko harus berupa UUID dari perangkat pertama.");
   return;
  }
  setBusy(true);
  try {
   await databaseApi.save({
    mode,
    supabaseUrl: mode === "supabase" ? url : undefined,
    supabaseKey: mode === "supabase" ? key : undefined,
    sheetsUrl: mode === "sheets" ? sheetsUrl : undefined,
    sheetsToken: mode === "sheets" ? sheetsToken : undefined,
    firebaseProject: mode === "firestore" ? firebaseProject : undefined,
    firebaseApiKey: mode === "firestore" ? firebaseApiKey : undefined,
    firebaseEmail: mode === "firestore" ? firebaseEmail : undefined,
    firebasePassword: mode === "firestore" ? firebasePassword : undefined,
    storeId: online && storeMode === "join" ? storeId : undefined,
    storeName: online ? storeName : undefined,
   });
   onDone();
  } catch (err) {
   setError(humanError(err));
  } finally {
   setBusy(false);
  }
 }

 const projectRef = test?.projectRef ?? "";
 const canTest =
  mode === "sheets"
   ? Boolean(sheetsUrl.trim() && sheetsToken.trim())
   : mode === "firestore"
    ? Boolean(firebaseProject.trim() && firebaseApiKey.trim() && firebaseEmail.trim() && firebasePassword.trim())
    : mode === "supabase"
     ? Boolean(url.trim() && key.trim())
     : false;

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
      <p>Data lokal tetap bisa dipakai tanpa internet. Aktifkan Supabase, Google Sheets, atau Firestore jika toko punya lebih dari satu perangkat.</p>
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
      <button type="button" className={`db-choice${mode === "sheets" ? " active" : ""}`} onClick={() => pick("sheets")}>
       <span className="db-choice-icon">▦</span>
       <strong>Google Sheets</strong>
       <span>Sinkron lewat Apps Script. Data bisa dibuka langsung di Spreadsheet.</span>
      </button>
      <button type="button" className={`db-choice${mode === "firestore" ? " active" : ""}`} onClick={() => pick("firestore")}>
       <span className="db-choice-icon">◆</span>
       <strong>Firebase Firestore</strong>
       <span>Sinkron lewat Firestore. Cepat lewat REST dan login email/password.</span>
      </button>
     </div>

     <form className="stack" onSubmit={submit}>
      {mode !== "local" && (
       <>
        {mode === "supabase" ? (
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
         </>
        ) : mode === "sheets" ? (
         <>
          <label>
           URL Web App Apps Script
           <input value={sheetsUrl} onChange={(e) => { setSheetsUrl(e.target.value); setTest(null); }} placeholder="https://script.google.com/macros/s/.../exec" required />
          </label>
          <label>
           Token Apps Script
           <input type="password" value={sheetsToken} onChange={(e) => { setSheetsToken(e.target.value); setTest(null); }} placeholder="Isi sama dengan Script Property TOKEN" required autoComplete="off" />
          </label>
          <p className="db-hint">Deploy Apps Script sebagai Web App dengan akses Anyone. Lihat panduan di folder google-sheets.</p>
         </>
        ) : (
         <>
          <label>
           Project ID Firebase
           <input value={firebaseProject} onChange={(e) => { setFirebaseProject(e.target.value); setTest(null); }} placeholder="rizkimotor-1a2b3" required />
          </label>
          <label>
           Web API key
           <input type="password" value={firebaseApiKey} onChange={(e) => { setFirebaseApiKey(e.target.value); setTest(null); }} placeholder="AIza..." required autoComplete="off" />
          </label>
          <label>
           Email akun Firebase
           <input type="email" value={firebaseEmail} onChange={(e) => { setFirebaseEmail(e.target.value); setTest(null); }} placeholder="toko@contoh.com" required autoComplete="off" />
          </label>
          <label>
           Password akun Firebase
           <input type="password" value={firebasePassword} onChange={(e) => { setFirebasePassword(e.target.value); setTest(null); }} required autoComplete="off" />
          </label>
          <p className="db-hint">Aktifkan Authentication email/password dan Firestore di Firebase Console. Aturan dan panduan ada di folder firebase.</p>
         </>
        )}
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
         <button type="button" className="btn" onClick={runTest} disabled={busy || !canTest}>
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
