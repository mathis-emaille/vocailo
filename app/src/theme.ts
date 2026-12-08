import { Effect, getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "dark" | "light" | "blur-dark" | "blur-light";
export const THEMES: Theme[] = ["dark", "light", "blur-dark", "blur-light"];
export const isTheme = (v: string): v is Theme => (THEMES as string[]).includes(v);
export const isBlur = (t: Theme) => t.startsWith("blur");
export const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/i.test(navigator.platform || navigator.userAgent);

let current: Theme = "dark";

export async function applyTheme(t: Theme) {
  current = t;
  document.documentElement.dataset.theme = t;
  await applyWindowEffect();
}

/** Reapplies the current theme's window effect, e.g. after leaving PIP mode. */
export async function applyWindowEffect() {
  const w = getCurrentWindow();
  try {
    // Without a tint, Windows draws a dull gray under the light theme.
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
    // Unsupported (Linux, old Windows): the semi-transparent background stays readable.
  }
}
