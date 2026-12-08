import { describe, expect, it } from "vitest";
import { compareVersions, isNewerVersion, releaseToApkUpdate, RELEASE_PAGE_URL, versionParts } from "./apkUpdate";

const asset = (name: string) => ({ name, browser_download_url: `https://example.com/${name}` });

describe("perbandingan versi rilis", () => {
  it("membaca awalan v dan pemisah tambahan", () => {
    expect(versionParts("v0.9.3")).toEqual([0, 9, 3]);
    expect(versionParts("0.9.3-beta.1")).toEqual([0, 9, 3, 1]);
  });

  it("membandingkan angka per segmen, bukan urutan teks", () => {
    expect(compareVersions("0.9.10", "0.9.2")).toBeGreaterThan(0);
    expect(compareVersions("v0.10.0", "0.9.9")).toBeGreaterThan(0);
    expect(compareVersions("0.9.2", "0.9.2")).toBe(0);
  });

  it("hanya menandai versi yang benar-benar lebih baru", () => {
    expect(isNewerVersion("0.9.3", "0.9.2")).toBe(true);
    expect(isNewerVersion("0.9.2", "0.9.2")).toBe(false);
    expect(isNewerVersion("0.9.1", "0.9.2")).toBe(false);
    expect(isNewerVersion("0.9.3", "—")).toBe(false);
  });
});

describe("data rilis APK", () => {
  it("mengambil aset APK android beserta catatan rilis", () => {
    const release = releaseToApkUpdate({
      tag_name: "v0.9.4",
      body: "  Perbaikan tata letak.  ",
      published_at: "2026-12-08T01:00:00Z",
      assets: [asset("RizkiMotor_0.9.4_x64_setup.exe"), asset("RizkiMotor_0.9.4_android-universal.apk")],
    });
    expect(release).toEqual({
      version: "0.9.4",
      notes: "Perbaikan tata letak.",
      date: "2026-12-08T01:00:00Z",
      apkUrl: "https://example.com/RizkiMotor_0.9.4_android-universal.apk",
      releaseUrl: RELEASE_PAGE_URL,
    });
  });

  it("memprioritaskan APK universal daripada APK per-ABI", () => {
    const release = releaseToApkUpdate({
      tag_name: "v0.9.4",
      assets: [asset("RizkiMotor_0.9.4_android-arm64.apk"), asset("RizkiMotor_0.9.4_android-universal.apk")],
    });
    expect(release?.apkUrl).toBe("https://example.com/RizkiMotor_0.9.4_android-universal.apk");
  });

  it("tetap memberi halaman rilis saat APK belum terlampir", () => {
    const release = releaseToApkUpdate({ tag_name: "0.9.3", body: "", assets: [] });
    expect(release?.apkUrl).toBeNull();
    expect(release?.notes).toBeNull();
    expect(release?.releaseUrl).toBe(RELEASE_PAGE_URL);
  });

  it("mengabaikan draf, prarilis, dan tag yang tidak masuk akal", () => {
    expect(releaseToApkUpdate({ tag_name: "v0.9.3", draft: true })).toBeNull();
    expect(releaseToApkUpdate({ tag_name: "v0.9.3", prerelease: true })).toBeNull();
    expect(releaseToApkUpdate({ tag_name: "" })).toBeNull();
    expect(releaseToApkUpdate(null)).toBeNull();
  });
});
