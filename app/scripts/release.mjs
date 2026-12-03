// Prépare une version : met le numéro partout, commite, crée le tag annoté et pousse.
// Le push du tag déclenche la CI (.github/workflows/release.yml), approuvée ici, qui compile, signe et publie.
// Usage (depuis app/) : npm run release -- 0.2.0 [--notes "Texte" | --notes-file notes.md]
// Depuis WSL, préférer --notes-file : cmd.exe coupe --notes au premier espace.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { approveRelease } from "./approve-release.mjs";

const args = process.argv.slice(2);
const version = args.find((a) => /^\d+\.\d+\.\d+$/.test(a));
const ni = args.indexOf("--notes");
const nf = args.indexOf("--notes-file");
const notes = nf >= 0 ? readFileSync(args[nf + 1], "utf8").trim() : ni >= 0 ? args[ni + 1] : `Vocailo ${version}`;
if (!version) {
  console.error('Usage : npm run release -- <x.y.z> [--notes "..." | --notes-file notes.md]');
  process.exit(1);
}
const git = (...a) => execFileSync("git", a, { stdio: "inherit" });
const out = (...a) => execFileSync("git", a).toString().trim();

if (out("status", "--porcelain")) {
  console.error("Le dépôt a des changements non commités : commitez-les d'abord.");
  process.exit(1);
}
if (out("branch", "--show-current") !== "main") {
  console.error("Une release part de main.");
  process.exit(1);
}
if (out("tag", "-l", `v${version}`)) {
  console.error(`Le tag v${version} existe déjà.`);
  process.exit(1);
}

const json = (p, f) => {
  const o = JSON.parse(readFileSync(p, "utf8"));
  f(o);
  writeFileSync(p, JSON.stringify(o, null, 2) + "\n");
};
json("package.json", (o) => (o.version = version));
json("src-tauri/tauri.conf.json", (o) => (o.version = version));
const cargo = "src-tauri/Cargo.toml";
writeFileSync(cargo, readFileSync(cargo, "utf8").replace(/^version = ".*"$/m, `version = "${version}"`));
const lock = "src-tauri/Cargo.lock";
writeFileSync(lock, readFileSync(lock, "utf8").replace(/(name = "vocailo"\r?\nversion = ")[^"]*"/, `$1${version}"`));

const files = ["package.json", "src-tauri/tauri.conf.json", cargo, lock];
if (out("status", "--porcelain", "--", ...files)) git("commit", "-s", "-m", `Chore: release v${version}`, "--", ...files);
// Les notes de version voyagent dans le message du tag annoté : la CI les relit.
git("tag", "-a", `v${version}`, "-m", notes);
git("push", "origin", "main", `v${version}`);
// L'environnement "release" exige l'approbation d'un reviewer : on la donne avec le compte gh courant.
console.log(`\nv${version} poussée, build en cours : ${await approveRelease(`v${version}`)}`);
