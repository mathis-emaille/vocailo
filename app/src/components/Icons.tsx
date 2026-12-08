import { useEffect, useState } from "react";
import { AppWindow, Mic, Monitor, Server } from "lucide-react";
import { siClaude, siDeepgram, siElevenlabs, siOpenai, type SimpleIcon } from "simple-icons";
import { api, EngineId } from "../api";
import { cx } from "./ui";

// ------------------------------------------------------------------ icônes d'applications

/** Cache partagé : une seule extraction par exécutable et par lancement de l'app. */
const cache = new Map<string, Promise<string | null>>();
const iconOf = (exe: string) => {
  let p = cache.get(exe);
  if (!p) {
    p = api.appIcon(exe).catch(() => null);
    cache.set(exe, p);
  }
  return p;
};

export function useAppIcon(exe: string | null | undefined) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    setSrc(null);
    if (!exe) return;
    let alive = true;
    iconOf(exe).then((s) => alive && setSrc(s));
    return () => {
      alive = false;
    };
  }, [exe]);
  return src;
}

/** Icône réelle de l'application, sinon `fallback`. */
export function AppIcon({ exe, size, fallback, className }: { exe: string | null | undefined; size: number; fallback: React.ReactNode; className?: string }) {
  const src = useAppIcon(exe);
  if (!src) return <>{fallback}</>;
  return <img src={src} width={size} height={size} alt="" draggable={false} className={cx("shrink-0 object-contain", className)} />;
}

/** Icône d'une piste : micro, son du système, ou icône de l'application. */
export function TrackIcon({ kind, exe, size, className }: { kind: string; exe?: string | null; size: number; className?: string }) {
  if (kind === "mic") return <Mic size={size} className={cx("shrink-0 text-violet-300", className)} />;
  if (kind === "system") return <Monitor size={size} className={cx("shrink-0 text-pink-300", className)} />;
  return <AppIcon exe={exe} size={size} fallback={<AppWindow size={size} className={cx("shrink-0 text-pink-300", className)} />} />;
}

// ------------------------------------------------------------------ logos des fournisseurs

const BRANDS: Partial<Record<EngineId, SimpleIcon>> = { deepgram: siDeepgram, elevenlabs: siElevenlabs, openai: siOpenai };

/** Couleur de marque, ou couleur du texte du thème si elle disparaîtrait sur le fond (logos noirs). */
function brandColor(hex: string) {
  const n = parseInt(hex, 16);
  const lum = (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
  return lum < 0.35 ? "var(--color-fg)" : `#${hex}`;
}

/** Logo officiel du fournisseur (simple-icons), ou icône serveur pour le moteur perso. */
export function EngineLogo({ engine, size = 16 }: { engine: EngineId; size?: number }) {
  const icon = BRANDS[engine];
  if (!icon) return <Server size={size} className="text-sky-300" />;
  return (
    <svg role="img" aria-label={icon.title} viewBox="0 0 24 24" width={size} height={size} fill={brandColor(icon.hex)} className="shrink-0">
      <path d={icon.path} />
    </svg>
  );
}

/** Claude logo, for the Claude Code actions. */
export function ClaudeLogo({ size = 16 }: { size?: number }) {
  return (
    <svg role="img" aria-label={siClaude.title} viewBox="0 0 24 24" width={size} height={size} fill={brandColor(siClaude.hex)} className="shrink-0">
      <path d={siClaude.path} />
    </svg>
  );
}
