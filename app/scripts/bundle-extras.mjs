// Prépare les fichiers ajoutés à l'installeur par les configurations tauri.gpu.conf.json et
// tauri.offline.conf.json (non versionnés, copiés dans src-tauri/vulkan et src-tauri/offline).
import { copyFileSync, createWriteStream, existsSync, mkdirSync, renameSync, chmodSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";

const ROOT = fileURLToPath(new URL("../src-tauri/", import.meta.url));

// Loader Vulkan (Khronos, Apache 2.0) placé à côté de l'exe : sans lui, la build GPU ne
// démarre pas sur une machine sans pilote graphique (VM). Copié depuis System32.
export function prepareVulkanLoader() {
  // Repli sur le SDK Vulkan : un runner CI n'a pas de pilote graphique, donc pas de loader système.
  const candidates = [
    join(process.env.SystemRoot ?? "C:\\Windows", "System32", "vulkan-1.dll"),
    ...(process.env.VULKAN_SDK ? [join(process.env.VULKAN_SDK, "Bin", "vulkan-1.dll"), join(process.env.VULKAN_SDK, "runtime", "x64", "vulkan-1.dll")] : []),
  ];
  const src = candidates.find((p) => existsSync(p));
  if (!src) throw new Error(`Loader Vulkan introuvable : ${candidates.join(", ")}`);
  mkdirSync(join(ROOT, "vulkan"), { recursive: true });
  const dest = join(ROOT, "vulkan", "vulkan-1.dll");
  // La copie garde l'attribut lecture seule de System32 : la remplacer échouerait sans ça.
  if (existsSync(dest)) chmodSync(dest, 0o666);
  copyFileSync(src, dest);
  chmodSync(dest, 0o666);
}

// Modèle Whisper embarqué dans l'installeur hors ligne (téléchargé une fois, gardé en cache).
export const OFFLINE_MODEL = "ggml-large-v3-turbo-q5_0.bin";
export async function prepareOfflineModel() {
  const dir = join(ROOT, "offline");
  const dest = join(dir, OFFLINE_MODEL);
  if (existsSync(dest)) return;
  mkdirSync(dir, { recursive: true });
  const url = `https://huggingface.co/ggerganov/whisper.cpp/resolve/main/${OFFLINE_MODEL}`;
  console.log(`Téléchargement de ${OFFLINE_MODEL}...`);
  const res = await fetch(url);
  if (!res.ok) throw new Error(`Téléchargement impossible : HTTP ${res.status}`);
  await pipeline(Readable.fromWeb(res.body), createWriteStream(`${dest}.part`));
  renameSync(`${dest}.part`, dest);
}
