import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isMobilePlatform } from "./platform";
import { isNewerVersion, releaseToApkUpdate, RELEASE_API_URL, RELEASE_PAGE_URL, type ApkRelease } from "./apkUpdate";

export type UpdateProgress = {
  phase: "downloading" | "installing";
  downloaded: number;
  total?: number;
  percent?: number;
};

export async function currentAppVersion() {
  if (!isTauri()) return "—";
  return getVersion();
}

/** Desktop dan Android memasang pembaruan di dalam aplikasi. */
export type UpdateChannel = "desktop" | "apk" | "none";

export function updateChannel(): UpdateChannel {
  if (!isTauri()) return "none";
  return isMobilePlatform() ? "apk" : "desktop";
}

/** Pemeriksaan pembaruan tersedia di semua kanal aplikasi. */
export function isUpdaterSupported() {
  return updateChannel() !== "none";
}

export async function checkForUpdate() {
  if (updateChannel() !== "desktop") {
    throw new Error("Pemeriksaan pembaruan otomatis hanya tersedia di aplikasi desktop.");
  }
  return check({ timeout: 20_000 });
}

/**
 * Cari rilis terbaru di GitHub untuk kanal Android. Hasil null berarti versi
 * terpasang sudah yang terbaru.
 */
export async function checkApkUpdate(currentVersion: string): Promise<ApkRelease | null> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 15_000);

  try {
    const response = await fetch(RELEASE_API_URL, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller.signal,
      cache: "no-store",
    });

    if (response.status === 404) return null;
    if (response.status === 403 || response.status === 429) {
      throw new Error("Batas pemeriksaan GitHub tercapai. Coba lagi nanti atau buka halaman rilis.");
    }
    if (!response.ok) {
      throw new Error(`GitHub membalas ${response.status}. Periksa koneksi internet lalu coba lagi.`);
    }

    const release = releaseToApkUpdate(await response.json());
    if (!release || !isNewerVersion(release.version, currentVersion)) return null;
    return release;
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") {
      throw new Error("Pemeriksaan pembaruan melebihi batas waktu. Periksa koneksi internet.");
    }
    throw error;
  } finally {
    clearTimeout(timer);
  }
}

type ApkProgressEvent = { downloaded: number; total?: number | null; percent?: number | null };

/**
 * Unduh APK rilis di dalam aplikasi, lalu buka pemasang Android. Bila rilis
 * belum melampirkan APK, halaman rilis dibuka di browser sebagai cadangan.
 */
export async function installApkUpdate(
  target: { apkUrl: string | null; releaseUrl?: string | null },
  onProgress: (progress: UpdateProgress) => void,
) {
  const url = target.apkUrl;
  if (!url) {
    await openUrl(target.releaseUrl ?? RELEASE_PAGE_URL);
    return;
  }

  let unlisten: UnlistenFn | undefined;
  try {
    unlisten = await listen<ApkProgressEvent>("apk-download-progress", (event) => {
      const downloaded = event.payload.downloaded;
      const total = event.payload.total ?? undefined;
      const percent =
        event.payload.percent ??
        (total && total > 0 ? Math.min(100, Math.round((downloaded / total) * 100)) : undefined);
      onProgress({ phase: "downloading", downloaded, total, percent });
    });
    await invoke("apk_update_install", { url });
  } finally {
    unlisten?.();
  }
}

export async function installUpdate(update: Update, onProgress: (progress: UpdateProgress) => void) {
  let downloaded = 0;
  let total: number | undefined;

  const report = (phase: UpdateProgress["phase"]) => {
    const percent = total && total > 0 ? Math.min(100, Math.round((downloaded / total) * 100)) : undefined;
    onProgress({ phase, downloaded, total, percent });
  };

  try {
    await update.downloadAndInstall(
      (event) => {
        if (event.event === "Started") {
          total = event.data.contentLength;
          report("downloading");
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          report("downloading");
        } else if (event.event === "Finished") {
          report("installing");
        }
      },
      { timeout: 120_000, restartAfterInstall: true },
    );

    // Windows exits automatically while launching the NSIS installer.
    // macOS and Linux install in place, so restart the app explicitly.
    await relaunch();
  } finally {
    await update.close().catch(() => undefined);
  }
}