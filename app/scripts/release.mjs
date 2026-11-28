// Publie une nouvelle version : build signée, release GitHub, latest.json pour l'auto-update.
// Usage (depuis app/, sous Windows) : npm run release -- 0.2.0 [--cpu] [--offline] [--notes "Texte"]
import { execSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { vsenvCommand } from "./vsenv.mjs";
import { prepareOfflineModel, prepareVulkanLoader } from "./bundle-extras.mjs";

const REPO = "mathis-emaille/vocailo";
const args = process.argv.slice(2);
const version = args.find((a) => /^\d+\.\d+\.\d+$/.test(a));
const cpu = args.includes("--cpu");
const offline = args.includes("--offline");
const ni = args.indexOf("--notes");
const notes = ni >= 0 ? args[ni + 1] : `Vocailo ${version}`;
if (!version) {
  console.error("Usage : npm run release -- <x.y.z> [--cpu] [--offline] [--notes \"...\"]");
  process.exit(1);
}
const sh = (c) => execSync(c, { stdio: "inherit", shell: "cmd.exe" });

if (execSync("git status --porcelain").toString().trim()) {
  console.error("Le dépôt a des changements non commités : commitez-les d'abord.");
  process.exit(1);
}

// 1. Version partout.
const json = (p, f) => {
  const o = JSON.parse(readFileSync(p, "utf8"));
  f(o);
  writeFileSync(p, JSON.stringify(o, null, 2) + "\n");
};
json("package.json", (o) => (o.version = version));
json("src-tauri/tauri.conf.json", (o) => (o.version = version));
const cargo = "src-tauri/Cargo.toml";
writeFileSync(cargo, readFileSync(cargo, "utf8").replace(/^version = ".*"$/m, `version = "${version}"`));

// 2. Build signée.
const key = join(homedir(), ".tauri", "vocailo.key");
if (!existsSync(key)) throw new Error(`Clé de signature introuvable : ${key}`);
process.env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(key, "utf8");
// Mot de passe de la clé, rangé à côté d'elle (à sauvegarder avec la clé).
const pwd = `${key}.password`;
process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= existsSync(pwd) ? readFileSync(pwd, "utf8").trim() : "";
const build = (extra = "") => {
  if (cpu) sh(`npm run tauri build -- ${extra}`);
  else sh(vsenvCommand(`npm run tauri build -- --features gpu --config src-tauri/tauri.gpu.conf.json ${extra}`));
};
if (!cpu) prepareVulkanLoader();
build();

// 3. Manifeste de mise à jour. Les fichiers publiés sont copiés dans release-out/ car
// l'installeur hors ligne est produit sous le même nom.
const target = JSON.parse(execSync("cargo metadata --format-version 1 --no-deps", { cwd: "src-tauri" })).target_directory;
const dir = join(target, "release", "bundle", "nsis");
const out = join(target, "release-out");
mkdirSync(out, { recursive: true });
const exe = `Vocailo_${version}_x64-setup.exe`;
copyFileSync(join(dir, exe), join(out, exe));
copyFileSync(join(dir, `${exe}.sig`), join(out, `${exe}.sig`));
const sig = readFileSync(join(out, `${exe}.sig`), "utf8");
const latest = join(out, "latest.json");
writeFileSync(
  latest,
  JSON.stringify(
    {
      version,
      notes,
      pub_date: new Date().toISOString(),
      platforms: { "windows-x86_64": { signature: sig, url: `https://github.com/${REPO}/releases/download/v${version}/${exe}` } },
    },
    null,
    2,
  ),
);
const assets = [join(out, exe), join(out, `${exe}.sig`), latest];

// Installeur hors ligne (optionnel) : même app, modèle Turbo inclus. Hors auto-update.
if (offline) {
  await prepareOfflineModel();
  build("--config src-tauri/tauri.offline.conf.json");
  const offExe = `Vocailo_${version}_x64-offline-setup.exe`;
  copyFileSync(join(dir, exe), join(out, offExe));
  assets.push(join(out, offExe));
}

// 4. Commit, tag, release.
// Seuls les fichiers de version sont commités. Si autre chose a changé pendant le build,
// la release s'arrête : le binaire ne correspondrait pas au commit.
const versionFiles = ["package.json", "src-tauri/tauri.conf.json", "src-tauri/Cargo.toml", "src-tauri/Cargo.lock"];
const changed = execSync("git status --porcelain -- .").toString().trim().split("\n").filter(Boolean);
const others = changed.filter((l) => !versionFiles.some((f) => l.endsWith(f)));
if (others.length) {
  console.error(`Le dépôt a changé pendant le build, release annulée :\n${others.join("\n")}`);
  process.exit(1);
}
if (changed.length) sh(`git commit -s -m "Chore: release v${version}" -- ${versionFiles.join(" ")}`);
sh(`git tag v${version}`);
sh("git push --follow-tags");
// Notes passées par fichier : cmd.exe casse les guillemets d'un --notes en ligne.
const notesFile = join(out, "notes.md");
writeFileSync(notesFile, notes + "\n");
sh(`gh release create v${version} --repo ${REPO} --title "Vocailo ${version}" --notes-file "${notesFile}" ${assets.map((a) => `"${a}"`).join(" ")}`);
console.log(`\nv${version} publiée : https://github.com/${REPO}/releases/tag/v${version}`);
