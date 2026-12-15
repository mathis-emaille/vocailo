import { useEffect, useState } from "react";
import { AppWindow, FileAudio, Mic, Monitor, Server } from "lucide-react";
import { siClaude, siDeepgram, siElevenlabs, siOpenai, type SimpleIcon } from "simple-icons";
import { api, EngineId } from "../api";
import { cx } from "./ui";

/** One icon extraction per exe per app launch. */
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

export function AppIcon({ exe, size, fallback, className }: { exe: string | null | undefined; size: number; fallback: React.ReactNode; className?: string }) {
  const src = useAppIcon(exe);
  if (!src) return <>{fallback}</>;
  return <img src={src} width={size} height={size} alt="" draggable={false} className={cx("shrink-0 object-contain", className)} />;
}

export function TrackIcon({ kind, exe, size, className }: { kind: string; exe?: string | null; size: number; className?: string }) {
  if (kind === "mic") return <Mic size={size} className={cx("shrink-0 text-violet-300", className)} />;
  if (kind === "file") return <FileAudio size={size} className={cx("shrink-0 text-sky-300", className)} />;
  if (kind === "system") return <Monitor size={size} className={cx("shrink-0 text-pink-300", className)} />;
  return <AppIcon exe={exe} size={size} fallback={<AppWindow size={size} className={cx("shrink-0 text-pink-300", className)} />} />;
}

const BRANDS: Partial<Record<EngineId, SimpleIcon>> = { deepgram: siDeepgram, elevenlabs: siElevenlabs, openai: siOpenai };

/** Brand color, or the theme text color when it would vanish on the background (black logos). */
function brandColor(hex: string) {
  const n = parseInt(hex, 16);
  const lum = (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
  return lum < 0.35 ? "var(--color-fg)" : `#${hex}`;
}

export function EngineLogo({ engine, size = 16 }: { engine: EngineId; size?: number }) {
  const icon = BRANDS[engine];
  if (!icon) return <Server size={size} className="text-sky-300" />;
  return (
    <svg role="img" aria-label={icon.title} viewBox="0 0 24 24" width={size} height={size} fill={brandColor(icon.hex)} className="shrink-0">
      <path d={icon.path} />
    </svg>
  );
}

export function ClaudeLogo({ size = 16 }: { size?: number }) {
  return (
    <svg role="img" aria-label={siClaude.title} viewBox="0 0 24 24" width={size} height={size} fill={brandColor(siClaude.hex)} className="shrink-0">
      <path d={siClaude.path} />
    </svg>
  );
}
