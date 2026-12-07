import { describe, expect, it } from "vitest";
import {
  addDays,
  formatReportDate,
  isoDate,
  periodLabel,
  presetRange,
  reportBuckets,
} from "./reportPeriod";

const day = (date: string, revenue = 0, count = 0) => ({ date, revenue, count });

describe("rentang tanggal", () => {
  it("menulis tanggal dengan dua digit", () => {
    expect(isoDate(new Date(2026, 0, 5))).toBe("2026-01-05");
    expect(isoDate(new Date(2026, 11, 31))).toBe("2026-12-31");
  });

  it("memulai pekan pada hari Senin, termasuk lintas tahun", () => {
    expect(presetRange("week", new Date(2026, 0, 1))).toEqual({
      from: "2025-12-29",
      to: "2026-01-04",
    });
  });

  it("menutup bulan pada hari terakhirnya", () => {
    expect(presetRange("month", new Date(2026, 1, 15))).toEqual({
      from: "2026-02-01",
      to: "2026-02-28",
    });
  });

  it("mengambil satu tahun penuh", () => {
    expect(presetRange("year", new Date(2026, 5, 20))).toEqual({
      from: "2026-01-01",
      to: "2026-12-31",
    });
  });

  it("tidak mengubah tanggal yang diberikan", () => {
    const today = new Date(2026, 0, 1);
    addDays(today, 10);
    expect(isoDate(today)).toBe("2026-01-01");
  });
});

describe("label periode", () => {
  it("memakai satu tanggal bila awal dan akhir sama", () => {
    const label = periodLabel({ from: "2026-03-01", to: "2026-03-01", daily: [] });
    expect(label).not.toContain("–");
  });

  it("memakai rentang bila berbeda", () => {
    const label = periodLabel({ from: "2026-03-01", to: "2026-03-07", daily: [] });
    expect(label).toContain("–");
  });

  it("mengembalikan nilai apa adanya bila tanggal tidak sah", () => {
    expect(formatReportDate("bukan-tanggal")).toBe("bukan-tanggal");
  });
});

describe("pengelompokan grafik", () => {
  it("mengisi hari yang tidak punya penjualan dengan nol", () => {
    const { buckets, monthly } = reportBuckets({
      from: "2026-03-01",
      to: "2026-03-05",
      daily: [day("2026-03-01", 100, 2), day("2026-03-03", 50, 1)],
    });

    expect(monthly).toBe(false);
    expect(buckets.map((bucket) => bucket.key)).toEqual([
      "2026-03-01",
      "2026-03-02",
      "2026-03-03",
      "2026-03-04",
      "2026-03-05",
    ]);
    expect(buckets.map((bucket) => bucket.revenue)).toEqual([100, 0, 50, 0, 0]);
    expect(buckets.map((bucket) => bucket.count)).toEqual([2, 0, 1, 0, 0]);
  });

  it("tetap harian sampai 31 hari", () => {
    const { buckets, monthly } = reportBuckets({
      from: "2026-01-01",
      to: "2026-01-31",
      daily: [],
    });
    expect(monthly).toBe(false);
    expect(buckets).toHaveLength(31);
  });

  it("meringkas per bulan begitu lebih dari 31 hari", () => {
    const { buckets, monthly } = reportBuckets({
      from: "2026-01-01",
      to: "2026-02-01",
      daily: [],
    });
    expect(monthly).toBe(true);
    expect(buckets.map((bucket) => bucket.key)).toEqual(["2026-01", "2026-02"]);
  });

  it("menjumlahkan omzet per bulan dan mengisi bulan kosong", () => {
    const { buckets, monthly } = reportBuckets({
      from: "2026-01-01",
      to: "2026-04-30",
      daily: [
        day("2026-01-05", 100, 2),
        day("2026-01-20", 40, 1),
        day("2026-03-10", 70, 3),
      ],
    });

    expect(monthly).toBe(true);
    expect(buckets.map((bucket) => bucket.key)).toEqual([
      "2026-01",
      "2026-02",
      "2026-03",
      "2026-04",
    ]);
    expect(buckets.map((bucket) => bucket.revenue)).toEqual([140, 0, 70, 0]);
    expect(buckets.map((bucket) => bucket.count)).toEqual([3, 0, 3, 0]);
  });
});
