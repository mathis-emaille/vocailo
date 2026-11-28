// Publie une nouvelle version : build signée, release GitHub publique, latest.json pour l'auto-update.
// Usage (depuis app/, sous Windows) : npm run release -- 0.2.0 [--cpu] [--notes "Texte"]
import { execSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { vsenvCommand } from "./vsenv.mjs";

const REPO = "mathis-emaille/vocailo-releases";
const args = process.argv.slice(2);
const version = args.find((a) => /^\d+\.\d+\.\d+$/.test(a));
const cpu = args.includes("--cpu");
const ni = args.indexOf("--notes");
const notes = ni >= 0 ? args[ni + 1] : `Vocailo ${version}`;
if (!version) {
  console.error("Usage : npm run release -- <x.y.z> [--cpu] [--notes \"...\"]");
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
process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";
sh(cpu ? "npm run tauri build" : vsenvCommand("npm run tauri build -- --features gpu"));

// 3. Manifeste de mise à jour.
const target = JSON.parse(execSync("cargo metadata --format-version 1 --no-deps", { cwd: "src-tauri" })).target_directory;
const dir = join(target, "release", "bundle", "nsis");
const exe = `Vocailo_${version}_x64-setup.exe`;
const sig = readFileSync(join(dir, `${exe}.sig`), "utf8");
const latest = join(dir, "latest.json");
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

// 4. Commit, tag, release.
sh(`git commit -s -am "Chore: release v${version}"`);
sh(`git tag v${version}`);
sh("git push --follow-tags");
sh(`gh release create v${version} --repo ${REPO} --title "Vocailo ${version}" --notes "${notes.replace(/"/g, '\\"')}" "${join(dir, exe)}" "${join(dir, exe)}.sig" "${latest}"`);
console.log(`\nv${version} publiée : https://github.com/${REPO}/releases/tag/v${version}`);
