import { useEffect, useState } from "react";
import { Circle, Loader2, Maximize2, Mic, Monitor, AppWindow, Square, Sparkles } from "lucide-react";
import { api, errMsg, fmtDuration, RecordStatus, Settings, SourceSpec } from "../api";
import { afterStartSound, sfx } from "../sfx";
import { cx } from "../components/ui";
import type { Jobs } from "../App";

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
    const t = setInterval(load, 4000);
    return () => clearInterval(t);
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

  const icon = (kind: string) => (kind === "mic" ? <Mic size={11} /> : kind === "system" ? <Monitor size={11} /> : <AppWindow size={11} />);

  return (
    <div data-tauri-drag-region className="flex h-full items-center gap-3 border border-line bg-panel px-3">
      {status ? (
        <button onClick={stop} disabled={busy} title="Arrêter et enregistrer" className="recording-pulse grid h-12 w-12 shrink-0 place-items-center rounded-full bg-red-500 text-white transition hover:scale-105">
          {busy ? <Loader2 size={18} className="animate-spin" /> : <Square size={16} fill="currentColor" />}
        </button>
      ) : (
        <button
          onClick={start}
          disabled={busy || sources.length === 0}
          title={sources.length ? "Démarrer (micro + favoris)" : "Aucune source : ajoutez une appli en favori"}
          className="grid h-12 w-12 shrink-0 place-items-center rounded-full bg-gradient-to-br from-red-500 to-pink-600 text-white shadow-lg shadow-red-500/30 transition hover:scale-105 disabled:opacity-30"
        >
          {busy ? <Loader2 size={18} className="animate-spin" /> : <Circle size={18} fill="currentColor" />}
        </button>
      )}

      <div data-tauri-drag-region className="min-w-0 flex-1">
        {status ? (
          <>
            <div data-tauri-drag-region className="pointer-events-none font-mono text-xl font-light tabular-nums leading-none">{fmtDuration(status.elapsed)}</div>
            <div data-tauri-drag-region className="pointer-events-none mt-2 space-y-1">
              {status.tracks.slice(0, 3).map((t) => {
                const db = t.level > 0 ? 20 * Math.log10(t.level) : -60;
                const pct = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
                return (
                  <div key={t.id} className="flex items-center gap-1.5 text-muted">
                    {icon(t.kind)}
                    <div className="h-1 flex-1 overflow-hidden rounded-full bg-zinc-800">
                      <div className={cx("h-full rounded-full transition-[width] duration-75", t.error ? "bg-amber-400" : "bg-emerald-400")} style={{ width: `${pct}%` }} />
                    </div>
                  </div>
                );
              })}
            </div>
          </>
        ) : (
          <div data-tauri-drag-region className="pointer-events-none">
            <div className="text-sm font-medium">{fjob !== undefined ? "Encodage..." : tjob ? "Transcription..." : "Prêt à enregistrer"}</div>
            <div className="mt-1 flex items-center gap-1.5 truncate text-[11px] text-muted">
              {tjob ? (
                <>
                  <Sparkles size={11} className="text-violet-300" /> {Math.round(tjob.progress * 100)} % · {tjob.stage}
                </>
              ) : sources.length ? (
                sources.map((s) => (s.kind === "mic" ? settings.user_name : s.kind === "app" ? s.name : "Système")).join(" + ")
              ) : (
                "Mettez une appli en favori (★)"
              )}
            </div>
          </div>
        )}
      </div>

      <button onClick={onExit} title="Revenir à la fenêtre complète" className="grid h-8 w-8 shrink-0 place-items-center rounded-lg text-muted transition hover:bg-panel-2 hover:text-zinc-100">
        <Maximize2 size={15} />
      </button>
    </div>
  );
}
