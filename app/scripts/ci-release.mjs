// Builds and signs the Windows version (run by the CI on a vX.Y.Z tag): GPU installer
// (auto-update), its signature and the offline installer.
// --stage-only (multi-OS CI): writes platform-windows-x86_64.json without publishing.
// Without it (local fallback): writes latest.json and publishes with gh release create.
// Requires TAURI_SIGNING_PRIVATE_KEY(_PASSWORD) and a logged-in gh (GH_TOKEN in CI).
import { execFileSync, execSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { vsenvCommand } from "./vsenv.mjs";
import { prepareOfflineModel, prepareVulkanLoader } from "./bundle-extras.mjs";

const REPO = "mathis-emaille/vocailo";
const stageOnly = process.argv.includes("--stage-only");
const version = JSON.parse(readFileSync("package.json", "utf8")).version;
const tag = `v${version}`;
if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("TAURI_SIGNING_PRIVATE_KEY manquante");
// A secret read from a file keeps its trailing newline, which would break the password.
process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "").trim();
const sh = (c) => execSync(c, { stdio: "inherit", shell: "cmd.exe" });
const notes = execFileSync("git", ["tag", "-l", "--format=%(contents)", tag], { encoding: "utf8" }).trim() || `Vocailo ${version}`;

const build = (extra = "") => sh(vsenvCommand(`npm run tauri build -- --features gpu --config src-tauri/tauri.gpu.conf.json ${extra}`));
prepareVulkanLoader();
build();

// Copy to release-out/: the offline build overwrites the installer under the same name.
const target = JSON.parse(execSync("cargo metadata --format-version 1 --no-deps", { cwd: "src-tauri" })).target_directory;
const dir = join(target, "release", "bundle", "nsis");
const out = join(target, "release-out");
mkdirSync(out, { recursive: true });
const exe = `Vocailo_${version}_x64-setup.exe`;
copyFileSync(join(dir, exe), join(out, exe));
copyFileSync(join(dir, `${exe}.sig`), join(out, `${exe}.sig`));

const platformEntry = {
  platform: "windows-x86_64",
  signature: readFileSync(join(out, `${exe}.sig`), "utf8"),
  url: `https://github.com/${REPO}/releases/download/${tag}/${exe}`,
};
writeFileSync(join(out, "platform-windows-x86_64.json"), JSON.stringify(platformEntry, null, 2));

// Offline installer: same app with the bundled models, not covered by auto-update.
await prepareOfflineModel();
build("--config src-tauri/tauri.offline.conf.json");
const offExe = `Vocailo_${version}_x64-offline-setup.exe`;
copyFileSync(join(dir, exe), join(out, offExe));

if (stageOnly) {
  console.log(`\nArtefacts Windows prêts dans ${out}`);
  process.exit(0);
}

const latest = join(out, "latest.json");
writeFileSync(
  latest,
  JSON.stringify(
    {
      version,
      notes,
      pub_date: new Date().toISOString(),
      platforms: {
        [platformEntry.platform]: { signature: platformEntry.signature, url: platformEntry.url },
      },
    },
    null,
    2,
  ),
);

const notesFile = join(out, "notes.md");
writeFileSync(notesFile, notes + "\n");
const assets = [exe, `${exe}.sig`, "latest.json", offExe].map((f) => `"${join(out, f)}"`).join(" ");
sh(`gh release create ${tag} --repo ${REPO} --verify-tag --title "Vocailo ${version}" --notes-file "${notesFile}" ${assets}`);
console.log(`\n${tag} publiée : https://github.com/${REPO}/releases/tag/${tag}`);
