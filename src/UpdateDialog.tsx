import { IconAlert, IconCheck, IconDownload, IconRefresh } from "./icons";
import ReleaseNotes from "./ReleaseNotes";
import { Modal } from "./ui";
import { useUpdate } from "./UpdateProvider";

function releaseDate(value?: string | null) {
  if (!value) return null;
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return null;
  return date.toLocaleDateString("id-ID", { day: "2-digit", month: "long", year: "numeric" });
}

export default function GlobalUpdateDialog() {
  const {
    currentVersion,
    channel,
    phase,
    update,
    progress,
    error,
    dialogOpen,
    check,
    install,
    dismiss,
  } = useUpdate();

  const isApk = channel === "apk";
  const installing = phase === "installing";
  const checking = phase === "checking";
  const notes = update?.body?.trim();
  const date = releaseDate(update?.date);
  const percent = progress?.percent ?? null;
  const title = installing
    ? "Memasang pembaruan"
    : checking
      ? "Memeriksa pembaruan"
      : error
        ? "Pembaruan gagal"
        : update
          ? "Pembaruan tersedia"
          : "Aplikasi sudah terbaru";
  const subtitle = installing
    ? "Aplikasi akan dimulai ulang otomatis setelah selesai."
    : checking
      ? "Menghubungi server pembaruan..."
      : error
        ? "Pembaruan belum dapat diselesaikan."
        : update
          ? isApk
            ? "Unduh dan pasang berkas APK terbaru langsung dari aplikasi."
            : "Versi baru siap dipasang di perangkat ini."
          : `Versi terpasang v${currentVersion} sudah yang terbaru.`;

  return (
    <Modal
      open={dialogOpen}
      title={title}
      subtitle={subtitle}
      onClose={dismiss}
      dismissible={!installing}
    >
      {update ? (
        <>
          <div className="update-dialog-summary">
            <div className="update-dialog-icon" aria-hidden="true">
              <IconDownload size={20} />
            </div>
            <div className="update-dialog-copy">
              <span className="update-label">Versi baru</span>
              <strong className="update-dialog-version">v{update.version}</strong>
              <span className="update-dialog-meta">
                Terpasang v{currentVersion}
                {date ? ` · Dirilis ${date}` : ""}
              </span>
            </div>
            <span className="badge badge-brand">{isApk ? "Pembaruan" : installing ? "Memasang" : "Tersedia"}</span>
          </div>

          {notes ? (
            <div className="update-dialog-notes">
              <span className="update-label">Catatan rilis</span>
              <div className="update-dialog-notes-body">
                <ReleaseNotes body={notes} />
              </div>
            </div>
          ) : (
            <p className="small muted update-dialog-empty-note">
              Catatan rilis untuk versi ini tidak tersedia.
            </p>
          )}
        </>
      ) : null}

      {checking ? (
        <div className="update-status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <span>Menghubungi server pembaruan...</span>
        </div>
      ) : null}

      {phase === "current" ? (
        <div className="update-status update-status-ok" role="status">
          <IconCheck size={16} />
          <span>Aplikasi sudah menggunakan versi terbaru.</span>
        </div>
      ) : null}

      {error ? (
        <div className="update-status update-status-error" role="alert">
          <IconAlert size={16} />
          <span>{error}</span>
        </div>
      ) : null}

      {installing ? (
        <div className="update-progress-wrap" aria-live="polite">
          <div className="update-progress-label">
            <span>{progress?.phase === "installing" ? "Memasang pembaruan..." : "Mengunduh pembaruan..."}</span>
            <span>{percent != null ? `${percent}%` : ""}</span>
          </div>
          <div
            className={`update-progress ${percent == null ? "indeterminate" : ""}`}
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent ?? undefined}
          >
            <span style={percent != null ? { width: `${percent}%` } : undefined} />
          </div>
          <p className="small muted update-progress-note">
            {isApk
              ? "Jangan tutup aplikasi selama APK diunduh. Pemasang Android muncul setelah unduhan selesai."
              : "Jangan tutup aplikasi selama pembaruan dipasang."}
          </p>
        </div>
      ) : null}

      <div className="update-actions update-dialog-actions">
        {installing ? (
          <>
            <button type="button" className="btn btn-secondary" disabled>
              Nanti
            </button>
            <button type="button" className="btn btn-primary" disabled>
              <span className="spinner" aria-hidden="true" />
              Memasang...
            </button>
          </>
        ) : update ? (
          <>
            <button type="button" className="btn btn-secondary" onClick={dismiss} data-modal-initial>
              Nanti
            </button>
            <button type="button" className="btn btn-primary" onClick={() => void install()}>
              <IconDownload size={15} />
              {isApk ? "Unduh & Pasang" : "Perbarui Sekarang"}
            </button>
          </>
        ) : (
          <>
            <button type="button" className="btn btn-secondary" onClick={dismiss} data-modal-initial>
              Tutup
            </button>
            {phase === "error" ? (
              <button type="button" className="btn btn-primary" onClick={() => void check({ openDialog: true })}>
                <IconRefresh size={15} />
                Coba Lagi
              </button>
            ) : null}
          </>
        )}
      </div>
    </Modal>
  );
}