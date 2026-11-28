import { memo, Ref, useEffect, useImperativeHandle, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { FolderOpen, Gauge, Pause, Play, RotateCcw, RotateCw, Volume1, Volume2, VolumeX } from "lucide-react";
import { api, fmtDuration } from "../api";
import { useContextMenu } from "./ContextMenu";
import { cx } from "./ui";
import { useT } from "../i18n";

export interface PlayerHandle {
  /** Se place à `t` secondes et lance la lecture. */
  seek: (t: number) => void;
}

/** Plage colorée sur la timeline (ex. un tour de parole). */
export interface Region {
  start: number;
  end: number;
  color: string;
  label: string;
}

const BINS = 600;
const SPEEDS = [0.75, 1, 1.25, 1.5, 1.75, 2];

export default function AudioPlayer({ src, path, regions = [], onTime, onReveal, ref }: {
  /** URL lisible par le webview (convertFileSrc). */
  src: string;
  /** Chemin disque du fichier, pour calculer la forme d'onde. */
  path: string;
  regions?: Region[];
  onTime?: (t: number) => void;
  onReveal?: () => void;
  ref?: Ref<PlayerHandle>;
}) {
  const t = useT();
  const el = useRef<HTMLAudioElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  const [playing, setPlaying] = useState(false);
  const [time, setTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [speed, setSpeed] = useState(1);
  const [volume, setVolume] = useState(1);
  const [muted, setMuted] = useState(false);
  const [hover, setHover] = useState<number | null>(null);
  const [dragging, setDragging] = useState(false);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const menu = useContextMenu();

  useImperativeHandle(ref, () => ({
    seek: (t) => {
      const a = el.current;
      if (!a) return;
      a.currentTime = t;
      a.play();
    },
  }));

  useEffect(() => {
    let alive = true;
    setPeaks(null);
    api.waveform(path, BINS).then((p) => alive && setPeaks(p)).catch(() => alive && setPeaks([]));
    return () => {
      alive = false;
    };
  }, [path]);

  // Suivi fluide de la position pendant la lecture (timeupdate n'arrive que ~4 fois par seconde).
  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const tick = () => {
      const t = el.current?.currentTime ?? 0;
      setTime(t);
      onTime?.(t);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing, onTime]);

  useEffect(() => {
    if (el.current) el.current.playbackRate = speed;
  }, [speed]);
  useEffect(() => {
    if (!el.current) return;
    el.current.volume = volume;
    el.current.muted = muted;
  }, [volume, muted]);

  const toggle = () => {
    const a = el.current;
    if (!a) return;
    if (a.paused) a.play();
    else a.pause();
  };
  const jump = (d: number) => {
    const a = el.current;
    if (!a) return;
    a.currentTime = Math.max(0, Math.min(duration, a.currentTime + d));
    setTime(a.currentTime);
    onTime?.(a.currentTime);
  };
  const at = (clientX: number) => {
    const r = bar.current!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (clientX - r.left) / r.width)) * duration;
  };
  const seekTo = (t: number) => {
    if (!el.current) return;
    el.current.currentTime = t;
    setTime(t);
    onTime?.(t);
  };

  // Glisser sur la forme d'onde pour se déplacer.
  useEffect(() => {
    if (!dragging) return;
    const move = (e: PointerEvent) => seekTo(at(e.clientX));
    const up = () => setDragging(false);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }); // eslint-disable-line react-hooks/exhaustive-deps

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === " " || e.key === "k") toggle();
    else if (e.key === "ArrowLeft") jump(-5);
    else if (e.key === "ArrowRight") jump(5);
    else if (e.key === "m") setMuted((m) => !m);
    else return;
    e.preventDefault();
  };

  const progress = duration ? time / duration : 0;
  const hoverRegion = hover !== null ? regions.find((r) => hover >= r.start && hover < r.end) : undefined;
  const bars = useMemo(() => peaks ?? Array.from({ length: 120 }, () => 0.15), [peaks]);
  const VolIcon = muted || volume === 0 ? VolumeX : volume < 0.5 ? Volume1 : Volume2;

  return (
    <div
      tabIndex={0}
      onKeyDown={onKey}
      className="rounded-xl outline-none focus-visible:ring-2 focus-visible:ring-accent/30"
      onContextMenu={(e) =>
        menu(e, [
          { label: playing ? t("sessions.ui.pause") : t("sessions.ui.play"), icon: playing ? <Pause size={14} /> : <Play size={14} />, shortcut: t("sessions.ui.key.space"), onSelect: toggle },
          { label: t("sessions.ui.back10"), icon: <RotateCcw size={14} />, shortcut: t("sessions.ui.key.left"), onSelect: () => jump(-10) },
          { label: t("sessions.ui.forward10"), icon: <RotateCw size={14} />, shortcut: t("sessions.ui.key.right"), onSelect: () => jump(10) },
          "separator",
          ...SPEEDS.map((s) => ({ label: t("sessions.ui.speed", { s }), icon: s === speed ? <Gauge size={14} /> : undefined, onSelect: () => setSpeed(s) })),
          ...(onReveal ? ["separator" as const, { label: t("sessions.ui.reveal"), icon: <FolderOpen size={14} />, onSelect: onReveal }] : []),
        ])
      }
    >
      <audio
        ref={el}
        src={src}
        preload="metadata"
        onLoadedMetadata={(e) => setDuration(e.currentTarget.duration || 0)}
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
        onEnded={() => setPlaying(false)}
        onTimeUpdate={(e) => !playing && setTime(e.currentTarget.currentTime)}
      />

      {/* Forme d'onde + tours de parole */}
      <div
        ref={bar}
        className="group relative h-16 cursor-pointer select-none"
        onPointerDown={(e) => {
          seekTo(at(e.clientX));
          setDragging(true);
        }}
        onPointerMove={(e) => setHover(at(e.clientX))}
        onPointerLeave={() => setHover(null)}
      >
        <Bars bars={bars} ready={!!peaks} className="bg-zinc-600 group-hover:bg-zinc-500" />
        <div className="absolute inset-0" style={{ clipPath: `inset(0 ${100 - progress * 100}% 0 0)` }}>
          <Bars bars={bars} ready={!!peaks} className="bg-gradient-to-t from-accent to-accent-2" />
        </div>
        {/* Bande des locuteurs */}
        <div className="absolute inset-x-0 bottom-0 h-1.5 overflow-hidden rounded-full bg-zinc-800/80">
          {duration > 0 &&
            regions.map((r, i) => (
              <span
                key={i}
                className="absolute inset-y-0 opacity-80"
                style={{ left: `${(r.start / duration) * 100}%`, width: `${Math.max(0.3, ((r.end - r.start) / duration) * 100)}%`, background: r.color }}
              />
            ))}
        </div>
        {/* Tête de lecture */}
        <span className="pointer-events-none absolute -top-1 bottom-0 w-0.5 rounded-full bg-fg shadow-[0_0_8px_var(--color-fg)]" style={{ left: `${progress * 100}%` }} />
        {/* Survol : temps et locuteur */}
        <AnimatePresence>
          {hover !== null && duration > 0 && (
            <motion.div
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.12 }}
              className="pointer-events-none absolute -top-8 z-10 -translate-x-1/2 whitespace-nowrap rounded-md border border-line bg-zinc-900/95 px-2 py-0.5 font-mono text-[11px] text-zinc-200 shadow-lg"
              style={{ left: `${(hover / duration) * 100}%` }}
            >
              {fmtDuration(hover)}
              {hoverRegion && (
                <span className="ml-1.5 font-sans font-medium" style={{ color: hoverRegion.color }}>
                  {hoverRegion.label}
                </span>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Commandes */}
      <div className="mt-3 flex items-center gap-1.5">
        <button onClick={() => jump(-10)} title={t("sessions.ui.back10Title")} className="grid h-9 w-9 place-items-center rounded-lg text-muted transition hover:bg-panel-2 hover:text-zinc-100">
          <RotateCcw size={16} />
        </button>
        <motion.button
          onClick={toggle}
          whileTap={{ scale: 0.9 }}
          title={playing ? t("sessions.ui.pauseTitle") : t("sessions.ui.playTitle")}
          className="grid h-11 w-11 place-items-center rounded-full bg-gradient-to-br from-accent to-accent-2 text-white shadow-lg shadow-accent/25 transition hover:brightness-110"
        >
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.span key={playing ? "p" : "l"} initial={{ scale: 0.5, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} exit={{ scale: 0.5, opacity: 0 }} transition={{ duration: 0.15 }}>
              {playing ? <Pause size={18} fill="currentColor" /> : <Play size={18} fill="currentColor" className="translate-x-px" />}
            </motion.span>
          </AnimatePresence>
        </motion.button>
        <button onClick={() => jump(10)} title={t("sessions.ui.forward10Title")} className="grid h-9 w-9 place-items-center rounded-lg text-muted transition hover:bg-panel-2 hover:text-zinc-100">
          <RotateCw size={16} />
        </button>

        <div className="ml-2 font-mono text-xs tabular-nums text-zinc-300">
          {fmtDuration(time)} <span className="text-muted">/ {fmtDuration(duration)}</span>
        </div>

        <div className="ml-auto flex items-center gap-1">
          <button
            onClick={() => setSpeed(SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.length])}
            title={t("sessions.ui.speedTitle")}
            className={cx("h-8 min-w-12 rounded-lg px-2 font-mono text-xs transition hover:bg-panel-2", speed === 1 ? "text-muted" : "bg-accent/15 text-violet-200")}
          >
            ×{speed}
          </button>
          <div className="group/vol flex items-center">
            <button onClick={() => setMuted((m) => !m)} title={muted ? t("sessions.ui.unmute") : t("sessions.ui.mute")} className="grid h-8 w-8 place-items-center rounded-lg text-muted transition hover:bg-panel-2 hover:text-zinc-100">
              <VolIcon size={16} />
            </button>
            <input
              type="range"
              min={0}
              max={1}
              step={0.01}
              value={muted ? 0 : volume}
              onChange={(e) => {
                setVolume(+e.target.value);
                setMuted(false);
              }}
              title={t("sessions.ui.volume")}
              className="volume w-0 opacity-0 transition-all duration-200 group-hover/vol:w-20 group-hover/vol:opacity-100"
            />
          </div>
          {onReveal && (
            <button onClick={onReveal} title={t("sessions.ui.revealMp3")} className="grid h-8 w-8 place-items-center rounded-lg text-muted transition hover:bg-panel-2 hover:text-zinc-100">
              <FolderOpen size={16} />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

/** Barres de la forme d'onde, mémorisées : la lecture ne les redessine pas. */
const Bars = memo(function Bars({ bars, ready, className }: { bars: number[]; ready: boolean; className: string }) {
  return (
    <div className="absolute inset-x-0 top-0 flex h-12 items-center gap-px">
      {bars.map((v, i) => (
        <motion.span
          key={i}
          initial={ready ? { scaleY: 0 } : false}
          animate={{ scaleY: 1 }}
          transition={{ delay: Math.min(i, 300) * 0.0015, duration: 0.3, ease: [0.22, 1, 0.36, 1] }}
          className={cx("flex-1 rounded-full transition-colors", ready ? className : "animate-pulse bg-zinc-800")}
          style={{ height: `${Math.max(8, v * 100)}%` }}
        />
      ))}
    </div>
  );
});
