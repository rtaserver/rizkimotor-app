import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const failures = [];
const fail = (message) => failures.push(message);

/// Nama heading → anchor, mengikuti aturan GitHub.
const slug = (heading) =>
  heading
    .trim()
    .toLowerCase()
    .replace(/`/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .trim()
    .replace(/\s+/g, "-");

const pages = [];
const walk = (dir) => {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) walk(full);
    else if (entry.endsWith(".md")) pages.push(full);
  }
};
walk(join(root, "docs"));
pages.push(join(root, "README.md"));

const anchors = new Map();
const anchorsFor = (file) => {
  if (anchors.has(file)) return anchors.get(file);
  const set = new Set();
  let fence = false;
  for (const line of readFileSync(file, "utf8").split(/\r?\n/)) {
    if (line.trimStart().startsWith("```")) fence = !fence;
    if (fence) continue;
    const heading = line.match(/^#{1,6} (.+)$/);
    if (heading) set.add(slug(heading[1]));
  }
  anchors.set(file, set);
  return set;
};

let linkCount = 0;
for (const page of pages) {
  let fence = false;
  const lines = readFileSync(page, "utf8").split(/\r?\n/);
  lines.forEach((line, index) => {
    if (line.trimStart().startsWith("```")) fence = !fence;
    if (fence) return;
    for (const match of line.matchAll(/\]\(([^)\s]+)\)/g)) {
      const target = match[1];
      if (/^(https?:|mailto:)/.test(target)) continue;
      linkCount += 1;
      const [path, anchor] = target.split("#");
      const file = path ? resolve(dirname(page), decodeURI(path)) : page;
      const where = relative(root, page) + ":" + (index + 1);
      if (!existsSync(file)) {
        fail(where + " → " + target + " (berkas tidak ada)");
        continue;
      }
      if (anchor && !anchorsFor(file).has(anchor.toLowerCase())) {
        fail(where + " → " + target + " (anchor tidak ada)");
      }
    }
  });
}

/// Kebijakan peran: satu sumber di Rust, satu tabel di Learn, dan keduanya
/// harus sama. Tabel adalah prosa, jadi hanya pemeriksaan ini yang menjaganya.
const GROUPS = {
  OWNER: ["owner"],
  MANAGERS: ["owner", "admin"],
  ALL: ["owner", "admin", "pegawai"],
};
const rust = readFileSync(join(root, "src-tauri", "src", "auth.rs"), "utf8");
const policy = new Map();
for (const match of rust.matchAll(/\(\s*"([a-z]+)",\s*(OWNER|MANAGERS|ALL)\s*\)/g)) {
  policy.set(match[1], GROUPS[match[2]]);
}
if (policy.size === 0) fail("auth.rs: MODULES tidak terbaca");

const ROWS = {
  Dashboard: ["dashboard"],
  "POS / Kasir": ["kasir"],
  Transaksi: ["transaksi"],
  "Produk, Kategori, Cetak Barcode, Cetak Label": ["produk", "kategori", "barcode", "label"],
  "Daftar Belanja": ["shopping"],
  Laporan: ["laporan"],
  Pelanggan: ["pelanggan"],
  "Utang Piutang": ["utang"],
  Pengguna: ["pengguna"],
  Pengaturan: ["pengaturan"],
};
const learn = readFileSync(join(root, "docs", "learn", "README.md"), "utf8");
const documented = new Map();
for (const line of learn.split(/\r?\n/)) {
  if (!line.startsWith("| ")) continue;
  const cells = line.split("|").slice(1, -1).map((cell) => cell.trim());
  if (cells.length !== 4 || !ROWS[cells[0]]) continue;
  const allowed = ["owner", "admin", "pegawai"].filter((_, index) => cells[index + 1] === "✓");
  for (const key of ROWS[cells[0]]) documented.set(key, allowed);
}

for (const [key, allowed] of documented) {
  const enforced = policy.get(key);
  if (!enforced) {
    fail("docs/learn: modul " + key + " tidak ada di auth.rs");
    continue;
  }
  if (enforced.join(",") !== allowed.join(",")) {
    fail("docs/learn: modul " + key + " tertulis [" + allowed.join(",") + "] tetapi Rust memakai [" + enforced.join(",") + "]");
  }
}
for (const key of policy.keys()) {
  if (!documented.has(key)) fail("docs/learn: modul " + key + " tidak ada di tabel izin");
}

console.log("Tautan diperiksa: " + linkCount + " pada " + pages.length + " halaman.");
console.log("Modul diperiksa: " + documented.size + ".");
if (failures.length) {
  for (const failure of failures) console.error("  " + failure);
  console.error("\n" + failures.length + " masalah dokumentasi.");
  process.exit(1);
}
console.log("Dokumentasi konsisten.");
