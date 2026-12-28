import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const tag = process.argv[2];
const dir = process.argv[3] ?? "release-assets";
if (!tag || !/^v\d+\.\d+\.\d+$/.test(tag)) {
  throw new Error("Usage: node scripts/update-manifest.mjs <vX.Y.Z> [release-assets]");
}

const pkg = JSON.parse(readFileSync("package.json", "utf8"));
const version = pkg.version;
if (tag !== `v${version}`) {
  throw new Error(`Tag ${tag} does not match package version ${version}`);
}

const repo = process.env.GITHUB_REPOSITORY ?? "rtaserver/rizkimotor-app";
const base = `https://github.com/${repo}/releases/download/${tag}`;

const lines = readFileSync("CHANGELOG.md", "utf8").split(/\r?\n/);
const start = lines.findIndex((line) => line.startsWith(`## [${version}]`));
if (start < 0) throw new Error(`CHANGELOG.md has no section for ${version}`);
const end = lines.findIndex((line, index) => index > start && line.startsWith("## ["));
const notes = lines.slice(start + 1, end < 0 ? undefined : end).join("\n").trim();

const readSignature = (asset) => {
  const path = join(dir, `${asset}.sig`);
  if (!existsSync(path)) throw new Error(`Missing signature: ${path}`);
  return readFileSync(path, "utf8").trim();
};

const entry = (asset) => ({
  signature: readSignature(asset),
  url: `${base}/${encodeURIComponent(asset)}`,
});

const platforms = {};
const windows = `RizkiMotor_${version}_x64_setup.exe`;

// Hanya Windows desktop yang dibangun dan dirilis; macOS dan Linux dihapus dari alur rilis.
platforms["windows-x86_64"] = entry(windows);

const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms,
};

writeFileSync(join(dir, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`Wrote ${join(dir, "latest.json")} for ${version} (${Object.keys(platforms).length} platforms)`);
