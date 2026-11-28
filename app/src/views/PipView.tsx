import { useEffect, useState } from "react";
import { Loader2, Maximize2, Sparkles } from "lucide-react";
import { motion } from "motion/react";
import { TrackIcon } from "../components/Icons";
import { api, errMsg, fmtDuration, RecordStatus, Settings, SourceSpec } from "../api";
import { afterStartSound, sfx } from "../sfx";
import { cx } from "../components/ui";
import type { Jobs } from "../App";
import { locale, useT } from "../i18n";

interface Props {
  settings: Settings;
  status: RecordStatus | null;
  setStatus: (s: RecordStatus | null) => void;
  jobs: Jobs;
  onExit: () => void;
  onStopped: (id: string) => void;
  toast: (t: string) => void;
}

/** Mini-lecteur flottant : chrono, niveaux, démarrer / arrêter. Toute la surface déplace la fenêtre. */
export default function PipView({ settings, status, setStatus, jobs, onExit, onStopped, toast }: Props) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [sources, setSources] = useState<SourceSpec[]>([]);

  // Au repos : sources par défaut = micro + applis favorites lancées.
  useEffect(() => {
    if (status) return;
    const load = () =>
      api
        .listAudioApps()
        .then((apps) => {
          const s: SourceSpec[] = [];
          if (settings.mic_enabled) s.push({ kind: "mic", device_id: settings.mic_device_id });
          for (const a of apps) if (settings.favorite_apps.includes(a.exe)) s.push({ kind: "app", exe: a.exe, name: a.name });
          setSources(s);
        })
        .catch(() => {});
    load();
    const iv = setInterval(load, 4000);
    return () => clearInterval(iv);
  }, [status === null, settings.mic_enabled, settings.mic_device_id, settings.favorite_apps]); // eslint-disable-line react-hooks/exhaustive-deps

  const start = async () => {
    setBusy(true);
    try {
      sfx.start();
      await afterStartSound();
      const r = await api.startRecording(sources, "");
      r.warnings.forEach(toast);
      setStatus(await api.recordStatus());
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    setBusy(true);
    try {
      const meta = await api.stopRecording();
      sfx.stop();
      setStatus(null);
      onStopped(meta.id);
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  const tjob = Object.values(jobs.transcribe)[0];
  const fjob = Object.values(jobs.finalize).find((p) => p < 1);

  const peak = status ? Math.max(0, ...status.tracks.map((tr) => Math.min(1, tr.level * 3))) : 0;
  const ready = !busy && sources.length > 0;

  return (
    <div data-tauri-drag-region className="pip-card relative flex h-full items-center gap-2.5 overflow-hidden border border-fg/10 pl-2 pr-1.5">
      <div className="relative grid h-9 w-9 shrink-0 place-items-center" title={status ? t("record.stop") : ready ? t("record.pipStart") : t("record.pipNoSourceHint")}>
        {status && (
          <motion.span
            className="absolute inset-0.5 rounded-full bg-red-500/40 blur-[5px]"
            animate={{ scale: 1 + peak * 0.25, opacity: 0.4 + peak * 0.6 }}
            transition={{ type: "spring", stiffness: 300, damping: 20 }}
          />
        )}
        <motion.button
          onClick={status ? stop : start}
          disabled={status ? busy : !ready}
          whileHover={status || ready ? { scale: 1.08 } : undefined}
          whileTap={status || ready ? { scale: 0.92 } : undefined}
          className="relative grid h-8 w-8 place-items-center rounded-full bg-gradient-to-br from-red-500 to-pink-600 shadow-lg shadow-red-500/30 disabled:opacity-30"
        >
          {busy ? (
            <Loader2 size={14} className="animate-spin text-white" />
          ) : (
            <motion.span
              className="bg-white"
              animate={status ? { width: 10, height: 10, borderRadius: 3 } : { width: 12, height: 12, borderRadius: 6 }}
              transition={{ type: "spring", stiffness: 400, damping: 26 }}
            />
          )}
        </motion.button>
      </div>

      {status ? (
        <>
          <div data-tauri-drag-region className="pointer-events-none flex shrink-0 items-center gap-1.5">
            <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-red-500" />
            <span className="font-mono text-sm tabular-nums leading-none">{fmtDuration(status.elapsed)}</span>
          </div>
          <div data-tauri-drag-region className="pointer-events-none flex min-w-0 flex-1 items-center justify-end gap-2">
            {status.tracks.slice(0, 4).map((tr) => {
              const db = tr.level > 0 ? 20 * Math.log10(tr.level) : -60;
              const pct = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
              return (
                <div key={tr.id} title={tr.label} className="flex min-w-0 items-center gap-1 text-muted">
                  <TrackIcon kind={tr.kind} exe={tr.exe} size={11} className="text-current" />
                  <div className="h-1 w-8 overflow-hidden rounded-full bg-fg/10">
                    <div className={cx("h-full rounded-full transition-[width] duration-75", tr.error ? "bg-amber-400" : "bg-gradient-to-r from-accent to-accent-2")} style={{ width: `${pct}%` }} />
                  </div>
                </div>
              );
            })}
          </div>
        </>
      ) : (
        <div data-tauri-drag-region className="pointer-events-none flex min-w-0 flex-1 items-center gap-1.5 text-xs">
          {tjob ? (
            <>
              <Sparkles size={11} className="shrink-0 text-violet-300" />
              <span className="truncate">{new Intl.NumberFormat(locale(), { style: "percent" }).format(tjob.progress)} · {tjob.stage}</span>
            </>
          ) : fjob !== undefined ? (
            <span className="truncate text-muted">{t("record.encoding")}</span>
          ) : (
            <span className="truncate text-muted">
              {sources.length ? sources.map((s) => (s.kind === "mic" ? settings.user_name : s.kind === "app" ? s.name : t("record.system"))).join(" + ") : t("record.noSource")}
            </span>
          )}
        </div>
      )}

      <button onClick={onExit} title={t("record.backToFull")} className="grid h-7 w-7 shrink-0 place-items-center rounded-md text-muted transition hover:bg-fg/10 hover:text-fg">
        <Maximize2 size={13} />
      </button>
    </div>
  );
}
