import { Effect, getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "dark" | "light" | "blur-dark" | "blur-light";
export const THEMES: Theme[] = ["dark", "light", "blur-dark", "blur-light"];
export const isTheme = (v: string): v is Theme => (THEMES as string[]).includes(v);
export const isBlur = (t: Theme) => t.startsWith("blur");
export const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/i.test(navigator.platform || navigator.userAgent);

let current: Theme = "dark";

/** Pose le thème sur `<html>` et l'effet de fenêtre qui va avec (acrylique Windows / vibrancy macOS). */
export async function applyTheme(t: Theme) {
  current = t;
  document.documentElement.dataset.theme = t;
  await applyWindowEffect();
}

/** Réapplique l'effet de fenêtre du thème courant (après la sortie du mode PIP, par exemple). */
export async function applyWindowEffect() {
  const w = getCurrentWindow();
  try {
    // Teinte de l'acrylique : sans elle, Windows pose un gris terne sous le thème clair.
    if (isBlur(current)) {
      await w.setEffects({
        effects: [Effect.Acrylic, Effect.UnderWindowBackground],
        color: current === "blur-light" ? [250, 250, 255, 60] : [12, 12, 18, 80],
        radius: isMac ? 12 : undefined,
      });
    } else {
      await w.clearEffects();
    }
  } catch {
    // Effet indisponible (Linux, ancienne version de Windows) : le fond semi-transparent reste lisible.
  }
}
