// Prepares the extra installer files for tauri.gpu.conf.json and tauri.offline.conf.json
// (untracked, copied into src-tauri/vulkan and src-tauri/offline).
import { copyFileSync, createWriteStream, existsSync, mkdirSync, renameSync, chmodSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";

const ROOT = fileURLToPath(new URL("../src-tauri/", import.meta.url));

// Vulkan loader shipped next to the exe: without it, the GPU build does not start on a
// machine without a graphics driver (VM).
export function prepareVulkanLoader() {
  // Falls back to the Vulkan SDK: a CI runner has no graphics driver, so no system loader.
  const candidates = [
    join(process.env.SystemRoot ?? "C:\\Windows", "System32", "vulkan-1.dll"),
    ...(process.env.VULKAN_SDK ? [join(process.env.VULKAN_SDK, "Bin", "vulkan-1.dll"), join(process.env.VULKAN_SDK, "runtime", "x64", "vulkan-1.dll")] : []),
  ];
  const src = candidates.find((p) => existsSync(p));
  if (!src) throw new Error(`Loader Vulkan introuvable : ${candidates.join(", ")}`);
  mkdirSync(join(ROOT, "vulkan"), { recursive: true });
  const dest = join(ROOT, "vulkan", "vulkan-1.dll");
  // The copy keeps System32's read-only attribute, which would make overwriting it fail.
  if (existsSync(dest)) chmodSync(dest, 0o666);
  copyFileSync(src, dest);
  chmodSync(dest, 0o666);
}

// Models bundled in the offline installer, cached between builds.
export const OFFLINE_MODEL = "ggml-large-v3-turbo-q5_0.bin";
const OFFLINE_ASSETS = [
  { file: OFFLINE_MODEL, url: `https://huggingface.co/ggerganov/whisper.cpp/resolve/main/${OFFLINE_MODEL}` },
  {
    file: "segmentation-community-1.onnx",
    url: "https://huggingface.co/altunenes/speaker-diarization-community-1-onnx/resolve/e2e09da94ae093a56cd5a60a09b138ae3da1959c/segmentation-community-1.onnx",
  },
  {
    file: "campplus-voxceleb.onnx",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx",
  },
];

export async function prepareOfflineModel() {
  const dir = join(ROOT, "offline");
  mkdirSync(dir, { recursive: true });
  for (const { file, url } of OFFLINE_ASSETS) {
    const dest = join(dir, file);
    if (existsSync(dest)) continue;
    console.log(`Téléchargement de ${file}...`);
    const res = await fetch(url);
    if (!res.ok) throw new Error(`Téléchargement impossible (${file}) : HTTP ${res.status}`);
    await pipeline(Readable.fromWeb(res.body), createWriteStream(`${dest}.part`));
    renameSync(`${dest}.part`, dest);
  }
}
