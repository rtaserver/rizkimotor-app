/** Pemeriksaan pembaruan Android: rilis terbaru di GitHub diunduh sebagai APK baru. */
export const GITHUB_REPO = "rtaserver/rizkimotor-app";
export const RELEASE_API_URL = `https://api.github.com/repos/${GITHUB_REPO}/releases/latest`;
export const RELEASE_PAGE_URL = `https://github.com/${GITHUB_REPO}/releases/latest`;

export type ApkRelease = {
  /** Versi rilis tanpa awalan `v`, misalnya `0.9.3`. */
  version: string;
  notes: string | null;
  date: string | null;
  /** Tautan unduhan APK langsung; null jika rilis tidak melampirkan APK. */
  apkUrl: string | null;
  /** Halaman rilis di GitHub, dipakai sebagai cadangan. */
  releaseUrl: string;
};

type GithubAsset = { name?: string | null; browser_download_url?: string | null };

export type GithubRelease = {
  tag_name?: string | null;
  body?: string | null;
  published_at?: string | null;
  html_url?: string | null;
  draft?: boolean | null;
  prerelease?: boolean | null;
  assets?: GithubAsset[] | null;
};

/** Pecah `v0.9.3` atau `0.9.3-beta.1` menjadi angka pembanding. */
export function versionParts(value: string): number[] {
  return value
    .trim()
    .replace(/^v/i, "")
    .split(/[.+-]/)
    .map((part) => Number.parseInt(part, 10))
    .filter((part) => !Number.isNaN(part));
}

export function compareVersions(a: string, b: string): number {
  const left = versionParts(a);
  const right = versionParts(b);
  const length = Math.max(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    const diff = (left[index] ?? 0) - (right[index] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

export function isNewerVersion(latest: string, current: string): boolean {
  // Tanpa nomor versi terpasang, jangan menawarkan pembaruan yang belum pasti.
  if (versionParts(latest).length === 0 || versionParts(current).length === 0) return false;
  return compareVersions(latest, current) > 0;
}

function pickApkAsset(assets: GithubAsset[] | null | undefined) {
  const list = (assets ?? []).filter((asset) => typeof asset?.browser_download_url === "string" && asset.browser_download_url);
  const apks = list.filter((asset) => /\.apk$/i.test(asset.name ?? ""));
  const preferred =
    apks.find((asset) => /android[-_ ]?universal/i.test(asset.name ?? "")) ??
    apks.find((asset) => /android[-_ ]?arm64/i.test(asset.name ?? ""));
  return preferred ?? apks[0] ?? null;
}

/** Ubah balasan GitHub menjadi data pembaruan APK; null jika rilis tidak bisa dipakai. */
export function releaseToApkUpdate(release: GithubRelease | null | undefined): ApkRelease | null {
  if (!release || release.draft || release.prerelease) return null;
  const tag = (release.tag_name ?? "").trim();
  const version = tag.replace(/^v/i, "");
  if (!version || Number.isNaN(Number.parseInt(version, 10))) return null;
  const apk = pickApkAsset(release.assets);
  const notes = (release.body ?? "").trim();
  return {
    version,
    notes: notes || null,
    date: release.published_at ?? null,
    apkUrl: apk?.browser_download_url ?? null,
    releaseUrl: release.html_url || RELEASE_PAGE_URL,
  };
}
