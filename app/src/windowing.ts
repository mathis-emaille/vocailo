import { applyWindowEffect, isMac } from "./theme";
import { currentMonitor, Effect, getCurrentWindow, LogicalSize, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/window";

export const MIN_SIZE = { w: 480, h: 400 };
export const PIP_SIZE = { w: 300, h: 48 };
const MARGIN = 20;

interface Saved {
  size: PhysicalSize;
  pos: PhysicalPosition;
  maximized: boolean;
}
let saved: Saved | null = null;

/** Réduit la fenêtre en mini-lecteur flottant, toujours au premier plan, en bas à droite. */
export async function enterPip() {
  const w = getCurrentWindow();
  saved = { size: await w.innerSize(), pos: await w.outerPosition(), maximized: await w.isMaximized() };
  if (saved.maximized) await w.unmaximize();
  await w.setMinSize(new LogicalSize(PIP_SIZE.w, PIP_SIZE.h));
  await w.setSize(new LogicalSize(PIP_SIZE.w, PIP_SIZE.h));
  await w.setResizable(false);
  const mon = await currentMonitor();
  if (mon) {
    const area = mon.workArea ?? { position: mon.position, size: mon.size };
    const s = mon.scaleFactor;
    const x = area.position.x + area.size.width - Math.round((PIP_SIZE.w + MARGIN) * s);
    const y = area.position.y + area.size.height - Math.round((PIP_SIZE.h + MARGIN) * s);
    await w.setPosition(new PhysicalPosition(x, y));
  }
  await w.setAlwaysOnTop(true);
  document.documentElement.classList.add("pip");
  try {
    await w.setEffects({ effects: [Effect.Acrylic, Effect.HudWindow], radius: isMac ? 12 : undefined });
  } catch {
    // Effet indisponible sur cet OS.
  }
}

/** Restaure la fenêtre telle qu'elle était avant le mode PIP. */
export async function exitPip() {
  const w = getCurrentWindow();
  await w.setAlwaysOnTop(false);
  await applyWindowEffect();
  document.documentElement.classList.remove("pip");
  await w.setResizable(true);
  await w.setMinSize(new LogicalSize(MIN_SIZE.w, MIN_SIZE.h));
  if (saved) {
    await w.setSize(saved.size);
    await w.setPosition(saved.pos);
    if (saved.maximized) await w.maximize();
  } else {
    await w.setSize(new LogicalSize(1180, 780));
  }
  saved = null;
  await w.setFocus();
}
