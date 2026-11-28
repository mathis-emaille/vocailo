// Compile, signe et publie la version de package.json (lancé par la CI sur un tag vX.Y.Z).
// Produit l'installeur GPU (auto-update), sa signature, latest.json et l'installeur hors ligne.
// Prérequis : TAURI_SIGNING_PRIVATE_KEY(_PASSWORD), gh connecté (GH_TOKEN en CI).
import { execSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { vsenvCommand } from "./vsenv.mjs";
import { prepareOfflineModel, prepareVulkanLoader } from "./bundle-extras.mjs";

const REPO = "mathis-emaille/vocailo";
const version = JSON.parse(readFileSync("package.json", "utf8")).version;
const tag = `v${version}`;
if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("TAURI_SIGNING_PRIVATE_KEY manquante");
// Un secret lu depuis un fichier garde son saut de ligne final : il fausserait le mot de passe.
process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "").trim();
const sh = (c) => execSync(c, { stdio: "inherit", shell: "cmd.exe" });
const notes = execSync(`git tag -l --format=%(contents) ${tag}`).toString().trim() || `Vocailo ${version}`;

const build = (extra = "") => sh(vsenvCommand(`npm run tauri build -- --features gpu --config src-tauri/tauri.gpu.conf.json ${extra}`));
prepareVulkanLoader();
build();

// Les fichiers publiés sont copiés dans release-out/ : l'installeur hors ligne sort sous le même nom.
const target = JSON.parse(execSync("cargo metadata --format-version 1 --no-deps", { cwd: "src-tauri" })).target_directory;
const dir = join(target, "release", "bundle", "nsis");
const out = join(target, "release-out");
mkdirSync(out, { recursive: true });
const exe = `Vocailo_${version}_x64-setup.exe`;
copyFileSync(join(dir, exe), join(out, exe));
copyFileSync(join(dir, `${exe}.sig`), join(out, `${exe}.sig`));
const latest = join(out, "latest.json");
writeFileSync(
  latest,
  JSON.stringify(
    {
      version,
      notes,
      pub_date: new Date().toISOString(),
      platforms: {
        "windows-x86_64": {
          signature: readFileSync(join(out, `${exe}.sig`), "utf8"),
          url: `https://github.com/${REPO}/releases/download/${tag}/${exe}`,
        },
      },
    },
    null,
    2,
  ),
);

// Installeur hors ligne : même app, modèle Turbo inclus. Hors auto-update.
await prepareOfflineModel();
build("--config src-tauri/tauri.offline.conf.json");
const offExe = `Vocailo_${version}_x64-offline-setup.exe`;
copyFileSync(join(dir, exe), join(out, offExe));

const notesFile = join(out, "notes.md");
writeFileSync(notesFile, notes + "\n");
const assets = [exe, `${exe}.sig`, "latest.json", offExe].map((f) => `"${join(out, f)}"`).join(" ");
sh(`gh release create ${tag} --repo ${REPO} --verify-tag --title "Vocailo ${version}" --notes-file "${notesFile}" ${assets}`);
console.log(`\n${tag} publiée : https://github.com/${REPO}/releases/tag/${tag}`);
