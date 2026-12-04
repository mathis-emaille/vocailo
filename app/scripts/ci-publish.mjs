// Assemble les artefacts de chaque plateforme, génère latest.json et publie la release GitHub.
// Usage (depuis la racine du dépôt) : node app/scripts/ci-publish.mjs <dossier-artefacts>
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const REPO = "mathis-emaille/vocailo";
const outDir = resolve(process.argv[2] ?? "release-out");
const version = JSON.parse(readFileSync("app/package.json", "utf8")).version;
const tag = `v${version}`;
const notes = execFileSync("git", ["tag", "-l", "--format=%(contents)", tag], { encoding: "utf8" }).trim() || `Vocailo ${version}`;

const files = readdirSync(outDir).filter((f) => statSync(join(outDir, f)).isFile());
const platforms = {};
for (const f of files.filter((n) => n.startsWith("platform-") && n.endsWith(".json"))) {
  const entry = JSON.parse(readFileSync(join(outDir, f), "utf8"));
  platforms[entry.platform] = { signature: entry.signature, url: entry.url };
}
if (Object.keys(platforms).length === 0) {
  throw new Error(`Aucun fichier platform-*.json trouvé dans ${outDir}`);
}

const latestPath = join(outDir, "latest.json");
writeFileSync(
  latestPath,
  JSON.stringify(
    {
      version,
      notes,
      pub_date: new Date().toISOString(),
      platforms,
    },
    null,
    2,
  ),
);

const notesFile = join(outDir, "notes.md");
writeFileSync(notesFile, notes + "\n");

const assets = [
  ...files.filter((f) => !f.startsWith("platform-") && f !== "notes.md" && f !== "latest.json"),
  "latest.json",
].map((f) => join(outDir, f));

execFileSync(
  "gh",
  ["release", "create", tag, "--repo", REPO, "--verify-tag", "--title", `Vocailo ${version}`, "--notes-file", notesFile, ...assets],
  { stdio: "inherit" },
);
console.log(`\n${tag} publiée (${Object.keys(platforms).join(", ")}) : https://github.com/${REPO}/releases/tag/${tag}`);
