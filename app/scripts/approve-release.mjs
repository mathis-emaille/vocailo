// Approuve le déploiement "release" du run CI d'un tag (seul un reviewer de l'environnement le peut).
// Usage : node scripts/approve-release.mjs v0.2.0 (appelé aussi par release.mjs).
import { execFileSync } from "node:child_process";

const REPO = "mathis-emaille/vocailo";
const gh = (...a) => execFileSync("gh", a, { encoding: "utf8" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function approveRelease(tag) {
  // Le run et sa demande d'approbation mettent quelques secondes à apparaître après le push.
  for (let i = 0; i < 40; i++) {
    const runs = JSON.parse(gh("run", "list", "--repo", REPO, "--workflow", "release.yml", "--branch", tag, "--json", "databaseId", "--limit", "1"));
    if (runs.length) {
      const id = runs[0].databaseId;
      const pending = JSON.parse(gh("api", `repos/${REPO}/actions/runs/${id}/pending_deployments`));
      const env = pending.find((p) => p.environment.name === "release");
      if (env) {
        if (!env.current_user_can_approve) throw new Error("Ce compte GitHub ne peut pas approuver la release.");
        gh("api", "-X", "POST", `repos/${REPO}/actions/runs/${id}/pending_deployments`,
          "-F", `environment_ids[]=${env.environment.id}`, "-f", "state=approved", "-f", `comment=Release ${tag}`);
        return `https://github.com/${REPO}/actions/runs/${id}`;
      }
    }
    await sleep(3000);
  }
  throw new Error(`Aucun run en attente d'approbation pour ${tag}.`);
}

if (process.argv[1]?.endsWith("approve-release.mjs")) {
  const tag = process.argv[2];
  if (!tag) throw new Error("Usage : node scripts/approve-release.mjs vX.Y.Z");
  console.log(`Release approuvée, build en cours : ${await approveRelease(tag)}`);
}
