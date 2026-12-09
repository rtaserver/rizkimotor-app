import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type { Update } from "@tauri-apps/plugin-updater";
import { humanUpdateError } from "./errors";
import {
  checkApkUpdate,
  checkForUpdate,
  currentAppVersion,
  installApkUpdate,
  installUpdate,
  isUpdaterSupported,
  updateChannel,
  type UpdateChannel,
  type UpdateProgress,
} from "./updater";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "current"
  | "available"
  | "installing"
  | "error";

/** Ringkasan versi baru, berlaku untuk pembaruan desktop maupun APK Android. */
export type UpdateInfo = {
  version: string;
  body: string | null;
  date: string | null;
  /** Tautan unduhan APK; hanya terisi di Android. */
  apkUrl: string | null;
  releaseUrl: string | null;
};

type CheckOptions = { openDialog?: boolean };

type UpdateContextValue = {
  currentVersion: string;
  channel: UpdateChannel;
  phase: UpdatePhase;
  update: UpdateInfo | null;
  progress: UpdateProgress | null;
  error: string | null;
  dialogOpen: boolean;
  check: (options?: CheckOptions) => Promise<UpdateInfo | null>;
  install: () => Promise<void>;
  dismiss: () => void;
};

const UpdateContext = createContext<UpdateContextValue | null>(null);

export function UpdateProvider({ children }: { children: ReactNode }) {
  const [currentVersion, setCurrentVersion] = useState("—");
  const [phase, setPhase] = useState<UpdatePhase>("idle");
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);

  const channel = useMemo(() => updateChannel(), []);
  const mountedRef = useRef(true);
  const installingRef = useRef(false);
  const desktopUpdateRef = useRef<Update | null>(null);
  const apkUpdateRef = useRef<UpdateInfo | null>(null);
  const versionRef = useRef("—");
  const checkSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      const current = desktopUpdateRef.current;
      desktopUpdateRef.current = null;
      void current?.close().catch(() => undefined);
    };
  }, []);

  const check = useCallback(async (options: CheckOptions = {}) => {
    if (installingRef.current) return null;

    const seq = ++checkSeqRef.current;
    const previous = desktopUpdateRef.current;
    desktopUpdateRef.current = null;
    apkUpdateRef.current = null;
    setUpdate(null);
    setProgress(null);
    setError(null);

    if (previous) await previous.close().catch(() => undefined);

    if (!isUpdaterSupported()) {
      if (mountedRef.current && seq === checkSeqRef.current) {
        setPhase("error");
        setError("Pemeriksaan pembaruan hanya tersedia di aplikasi RIZKI MOTOR.");
      }
      return null;
    }

    setPhase("checking");
    try {
      if (channel === "apk") {
        const version = versionRef.current === "—" ? await currentAppVersion() : versionRef.current;
        const found = await checkApkUpdate(version);
        if (seq !== checkSeqRef.current || !mountedRef.current) return null;

        if (!found) {
          setPhase("current");
          return null;
        }

        const info: UpdateInfo = {
          version: found.version,
          body: found.notes,
          date: found.date,
          apkUrl: found.apkUrl,
          releaseUrl: found.releaseUrl,
        };
        apkUpdateRef.current = info;
        setUpdate(info);
        setPhase("available");
        if (options.openDialog) setDialogOpen(true);
        return info;
      }

      const found = await checkForUpdate();
      if (seq !== checkSeqRef.current || !mountedRef.current) {
        if (found) await found.close().catch(() => undefined);
        return null;
      }

      if (!found) {
        setPhase("current");
        return null;
      }

      const info: UpdateInfo = {
        version: found.version,
        body: found.body ?? null,
        date: found.date ?? null,
        apkUrl: null,
        releaseUrl: null,
      };
      desktopUpdateRef.current = found;
      setUpdate(info);
      setPhase("available");
      if (options.openDialog) setDialogOpen(true);
      return info;
    } catch (err) {
      if (seq === checkSeqRef.current && mountedRef.current) {
        setPhase("error");
        setError(humanUpdateError(err));
      }
      return null;
    }
  }, [channel]);

  useEffect(() => {
    let cancelled = false;
    currentAppVersion()
      .then((value) => {
        if (cancelled) return;
        versionRef.current = value;
        setCurrentVersion(value);
      })
      .catch(() => undefined);

    if (!isUpdaterSupported()) {
      return () => {
        cancelled = true;
      };
    }

    const timer = window.setTimeout(() => {
      if (!cancelled) void check({ openDialog: true });
    }, 900);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [check]);

  const install = useCallback(async () => {
    if (installingRef.current) return;

    if (channel === "apk") {
      const target = apkUpdateRef.current;
      if (!target) return;

      installingRef.current = true;
      setError(null);
      setProgress({ phase: "downloading", downloaded: 0 });
      setPhase("installing");

      try {
        await installApkUpdate({ apkUrl: target.apkUrl, releaseUrl: target.releaseUrl }, (next) => {
          if (mountedRef.current) setProgress(next);
        });
        if (!mountedRef.current) return;
        // Pemasang Android kini di depan aplikasi; biarkan kartu kembali siap.
        setProgress(null);
        setPhase("available");
        setDialogOpen(false);
      } catch (err) {
        if (!mountedRef.current) return;
        setProgress(null);
        setPhase("error");
        setError(humanUpdateError(err, "Pembaruan gagal diunduh. Periksa koneksi lalu coba lagi."));
      } finally {
        installingRef.current = false;
      }
      return;
    }

    const target = desktopUpdateRef.current;
    if (!target) return;

    installingRef.current = true;
    setError(null);
    setProgress({ phase: "downloading", downloaded: 0 });
    setPhase("installing");

    try {
      await installUpdate(target, (next) => {
        if (mountedRef.current) setProgress(next);
      });
    } catch (err) {
      desktopUpdateRef.current = null;
      if (!mountedRef.current) return;
      setUpdate(null);
      setProgress(null);
      setPhase("error");
      setError(humanUpdateError(err, "Pembaruan gagal dipasang. Coba lagi."));
    } finally {
      installingRef.current = false;
    }
  }, [channel]);

  const dismiss = useCallback(() => {
    if (!installingRef.current) setDialogOpen(false);
  }, []);

  const value = useMemo<UpdateContextValue>(
    () => ({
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
    }),
    [currentVersion, channel, phase, update, progress, error, dialogOpen, check, install, dismiss],
  );

  return <UpdateContext.Provider value={value}>{children}</UpdateContext.Provider>;
}

export function useUpdate() {
  const context = useContext(UpdateContext);
  if (!context) throw new Error("useUpdate harus dipakai di dalam UpdateProvider.");
  return context;
}
