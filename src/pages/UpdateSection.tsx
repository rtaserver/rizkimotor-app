import { IconCheck, IconClock, IconDownload, IconRefresh } from "../icons";
import ReleaseNotes from "../ReleaseNotes";
import { useUpdate } from "../UpdateProvider";

function formatDate(value?: string | null) {
  if (!value) return null;
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return null;
  return date.toLocaleDateString("id-ID", { day: "2-digit", month: "long", year: "numeric" });
}

export default function UpdateSection() {
  const { currentVersion, channel, phase, update, progress, error, check, install } = useUpdate();
  const isApk = channel === "apk";
  const installing = phase === "installing";
  const checking = phase === "checking";
  // Versi baru tetap ditampilkan saat unduhan gagal, agar tombol bisa dicoba lagi.
  const available = update;
  const releaseDate = formatDate(available?.date);
  const notes = available?.body?.trim();
  const badge = installing
    ? "Memasang"
    : checking
      ? "Memeriksa"
      : available
        ? "Tersedia"
        : phase === "current"
          ? "Terbaru"
          : phase === "error"
            ? "Gagal"
            : "Siap";

  return (
    <section className="card card-pad update-card">
      <div className="update-head">
        <div className="update-icon" aria-hidden="true">
          <IconDownload size={19} />
        </div>
        <div className="update-heading">
          <h3 className="section-title">Pembaruan Aplikasi</h3>
          <p className="card-subtitle">
            Versi terpasang <strong>v{currentVersion}</strong>.
            {isApk
              ? " Pembaruan Android diunduh dan dipasang langsung dari aplikasi ini."
              : " Periksa dan pasang pembaruan langsung dari aplikasi."}
          </p>
        </div>
        <span
          className={`badge ${
            available
              ? "badge-brand"
              : phase === "current"
                ? "badge-success"
                : phase === "error"
                  ? "badge-danger"
                  : "badge-neutral"
          }`}
        >
          {badge}
        </span>
      </div>

      {phase === "idle" ? (
        <div className="update-status">
          <IconClock size={16} />
          <span>Pembaruan dicek otomatis saat aplikasi dibuka.</span>
        </div>
      ) : null}

      {checking ? (
        <div className="update-status">
          <span className="spinner" aria-hidden="true" />
          <span>Menghubungi server pembaruan...</span>
        </div>
      ) : null}

      {phase === "current" ? (
        <div className="update-status update-status-ok">
          <IconCheck size={16} />
          <span>Aplikasi sudah menggunakan versi terbaru.</span>
        </div>
      ) : null}

      {phase === "error" ? (
        <div className="update-status update-status-error" role="alert">
          <span>{error ?? "Pembaruan belum dapat diproses. Coba lagi."}</span>
        </div>
      ) : null}

      {available ? (
        <div className="update-release">
          <div className="update-version-row">
            <div>
              <span className="update-label">Versi baru tersedia</span>
              <strong className="update-version">v{available.version}</strong>
            </div>
            {releaseDate ? <span className="small muted">Dirilis {releaseDate}</span> : null}
          </div>
          {notes ? (
            <div className="update-notes">
              <span className="update-label">Catatan rilis</span>
              <div className="update-notes-body">
                <ReleaseNotes body={notes} />
              </div>
            </div>
          ) : null}
        </div>
      ) : null}

      {installing ? (
        <div className="update-progress-wrap" aria-live="polite">
          <div className="update-progress-label">
            <span>{progress?.phase === "installing" ? "Memasang pembaruan..." : "Mengunduh pembaruan..."}</span>
            <span>{progress?.percent != null ? `${progress.percent}%` : ""}</span>
          </div>
          <div
            className={`update-progress ${progress?.percent == null ? "indeterminate" : ""}`}
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={progress?.percent ?? undefined}
          >
            <span style={progress?.percent != null ? { width: `${progress.percent}%` } : undefined} />
          </div>
          <p className="small muted update-progress-note">
            {isApk
              ? "Jangan tutup aplikasi selama APK diunduh. Pemasang Android muncul setelah unduhan selesai."
              : "Jangan tutup aplikasi. Aplikasi akan dimulai ulang otomatis setelah pembaruan terpasang."}
          </p>
        </div>
      ) : null}

      {available && isApk ? (
        <p className="small muted update-apk-note">
          Tombol <strong>Unduh &amp; Pasang</strong> mengunduh APK rilis ini di dalam aplikasi, lalu membuka pemasang
          Android. Setujui pemasangan saat diminta; data toko tetap tersimpan.
        </p>
      ) : null}

      <div className="update-actions">
        <button type="button" className="btn btn-secondary" onClick={() => void check()} disabled={installing || checking}>
          {checking ? <span className="spinner" /> : <IconRefresh size={15} />}
          {checking ? "Memeriksa..." : "Cek Pembaruan"}
        </button>
        {available ? (
          <button type="button" className="btn btn-primary" onClick={() => void install()} disabled={installing}>
            <IconDownload size={15} />
            {isApk ? (installing ? "Mengunduh..." : "Unduh & Pasang") : installing ? "Memasang..." : "Perbarui Sekarang"}
          </button>
        ) : null}
      </div>
    </section>
  );
}
