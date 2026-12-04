// Compile et signe la version macOS de package.json (lancé par la CI sur macos-latest).
// Produit le DMG standard (Metal activé d'office), l'archive updater (.app.tar.gz + .sig)
// et le DMG hors ligne (avec Whisper Turbo + modèles de diarisation).
// Options :
//   --stage-only : prépare release-out/ + platform-darwin-<arch>.json pour le job publish.
//   --unsigned   : compile sans clé de signature ni installeur hors ligne (test CI manuel).
import { execSync } from "node:child_process";
import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { prepareOfflineModel } from "./bundle-extras.mjs";

const REPO = "mathis-emaille/vocailo";
const unsigned = process.argv.includes("--unsigned");
const version = JSON.parse(readFileSync("package.json", "utf8")).version;
const tag = `v${version}`;
const arch = process.arch === "arm64" ? "aarch64" : "x86_64";
const dmgArch = process.arch === "arm64" ? "aarch64" : "x64";

if (!unsigned) {
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("TAURI_SIGNING_PRIVATE_KEY manquante");
  process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "").trim();
}

const sh = (c) => execSync(c, { stdio: "inherit", env: { ...process.env, CI: "true" } });
const findOne = (dir, suffix) => {
  const f = readdirSync(dir).find((n) => n.endsWith(suffix));
  if (!f) throw new Error(`Fichier ${suffix} introuvable dans ${dir}`);
  return join(dir, f);
};

const target = JSON.parse(execSync("cargo metadata --format-version 1 --no-deps", { cwd: "src-tauri" })).target_directory;
const bundleDir = join(target, "release", "bundle");
const dmgDir = join(bundleDir, "dmg");
const macosDir = join(bundleDir, "macos");
const out = join(target, "release-out");
mkdirSync(out, { recursive: true });

const unsignedCfg = unsigned ? ` --config '{"bundle":{"createUpdaterArtifacts":false}}'` : "";
sh(`npm run tauri build -- --config src-tauri/tauri.macos.conf.json${unsignedCfg}`);

const dmgOut = `Vocailo_${version}_${dmgArch}.dmg`;
copyFileSync(findOne(dmgDir, ".dmg"), join(out, dmgOut));

if (unsigned) {
  console.log(`\nBuild macOS non signé prêt dans ${out}/${dmgOut}`);
  process.exit(0);
}

const tarName = `Vocailo_${version}_${dmgArch}.app.tar.gz`;
const tarSrc = findOne(macosDir, ".app.tar.gz");
const sigSrc = findOne(macosDir, ".app.tar.gz.sig");
copyFileSync(tarSrc, join(out, tarName));
copyFileSync(sigSrc, join(out, `${tarName}.sig`));

const platformKey = `darwin-${arch}`;
const platformEntry = {
  platform: platformKey,
  signature: readFileSync(join(out, `${tarName}.sig`), "utf8"),
  url: `https://github.com/${REPO}/releases/download/${tag}/${tarName}`,
};
writeFileSync(join(out, `platform-${platformKey}.json`), JSON.stringify(platformEntry, null, 2));

// Installeur hors ligne : même app, modèle Turbo et diarisation inclus. Hors auto-update.
await prepareOfflineModel();
rmSync(dmgDir, { recursive: true, force: true });
sh(`npm run tauri build -- --config src-tauri/tauri.macos.conf.json --config src-tauri/tauri.offline.conf.json`);
const offDmgOut = `Vocailo_${version}_${dmgArch}-offline.dmg`;
copyFileSync(findOne(dmgDir, ".dmg"), join(out, offDmgOut));

console.log(`\nArtefacts macOS prêts dans ${out}`);
