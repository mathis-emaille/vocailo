import { ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import { Mic, AppWindow, RefreshCw, Star, Monitor, Square, Circle, Loader2, TriangleAlert } from "lucide-react";
import { api, AudioApp, errMsg, fmtDuration, InputDevice, RecordStatus, Settings, SourceSpec } from "../api";
import { Badge, Button, Card, cx, Input, Meter, Toggle } from "../components/ui";

interface Props {
  settings: Settings;
  updateSettings: (s: Settings) => void;
  status: RecordStatus | null;
  setStatus: (s: RecordStatus | null) => void;
  toast: (t: string, kind?: "error" | "info") => void;
  onStarted: () => void;
  onStopped: (id: string) => void;
  /** Encart affiché sous le titre (ex. préparation de la transcription locale). */
  banner?: ReactNode;
}

export default function RecordView({ settings, updateSettings, status, setStatus, toast, onStarted, onStopped, banner }: Props) {
  const [apps, setApps] = useState<AudioApp[]>([]);
  const [devices, setDevices] = useState<InputDevice[]>([]);
  const [picked, setPicked] = useState<Set<string>>(new Set(settings.favorite_apps));
  const [system, setSystem] = useState(false);
  const [title, setTitle] = useState("");
  const [busy, setBusy] = useState(false);
  const [loadingApps, setLoadingApps] = useState(false);

  const refresh = useCallback(async () => {
    setLoadingApps(true);
    try {
      const [a, d] = await Promise.all([api.listAudioApps(), api.listInputDevices()]);
      setApps(a);
      setDevices(d);
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setLoadingApps(false);
    }
  }, [toast]);

  useEffect(() => {
    if (status) return;
    refresh();
    const t = setInterval(() => api.listAudioApps().then(setApps).catch(() => {}), 4000);
    return () => clearInterval(t);
  }, [status === null]); // eslint-disable-line react-hooks/exhaustive-deps

  // Favoris non détectés (app fermée ou sans session audio) affichés en grisé.
  const rows = useMemo(() => {
    const known = new Set(apps.map((a) => a.exe));
    const missing: AudioApp[] = settings.favorite_apps
      .filter((exe) => !known.has(exe))
      .map((exe) => ({ exe, name: exe.replace(/\.exe$/, "").replace(/^./, (c) => c.toUpperCase()), active: false, running: false }));
    return [...apps, ...missing];
  }, [apps, settings.favorite_apps]);

  const toggleFav = (exe: string) => {
    const fav = settings.favorite_apps.includes(exe)
      ? settings.favorite_apps.filter((x) => x !== exe)
      : [...settings.favorite_apps, exe];
    updateSettings({ ...settings, favorite_apps: fav });
  };

  const togglePick = (exe: string) => {
    setPicked((p) => {
      const n = new Set(p);
      n.has(exe) ? n.delete(exe) : n.add(exe);
      return n;
    });
  };

  const sources: SourceSpec[] = useMemo(() => {
    const s: SourceSpec[] = [];
    if (settings.mic_enabled) s.push({ kind: "mic", device_id: settings.mic_device_id });
    if (system) s.push({ kind: "system" });
    else
      for (const a of rows)
        if (picked.has(a.exe) && a.running) s.push({ kind: "app", exe: a.exe, name: a.name });
    return s;
  }, [settings.mic_enabled, settings.mic_device_id, system, rows, picked]);

  const start = async () => {
    setBusy(true);
    try {
      const r = await api.startRecording(sources, title);
      r.warnings.forEach((w) => toast(w));
      setStatus(await api.recordStatus());
      onStarted();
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
      setStatus(null);
      setTitle("");
      onStopped(meta.id);
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  if (status) {
    return (
      <div className="mx-auto flex max-w-3xl flex-col items-center px-4 py-8 sm:px-8 sm:py-14">
        <Badge tone="red">
          <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-red-400" /> ENREGISTREMENT EN COURS
        </Badge>
        <h1 className="mt-4 text-center text-xl font-semibold text-zinc-200">{status.title}</h1>
        <div className="mt-6 font-mono text-5xl font-light tabular-nums tracking-tight sm:text-7xl">{fmtDuration(status.elapsed)}</div>

        <div className="mt-8 w-full space-y-3 sm:mt-10">
          {status.tracks.map((t) => (
            <div key={t.id} className="rounded-2xl border border-line bg-panel px-5 py-4">
              <div className="mb-2.5 flex flex-wrap items-center gap-2 text-sm">
                {t.kind === "mic" ? <Mic size={16} className="text-violet-300" /> : t.kind === "system" ? <Monitor size={16} className="text-pink-300" /> : <AppWindow size={16} className="text-pink-300" />}
                <span className="font-medium">{t.label}</span>
                {t.error && (
                  <span className="flex items-center gap-1 text-xs text-amber-300 sm:ml-auto">
                    <TriangleAlert size={14} /> {t.error}
                  </span>
                )}
              </div>
              <Meter level={t.level} />
            </div>
          ))}
        </div>

        <button
          onClick={stop}
          disabled={busy}
          className="recording-pulse mt-10 grid h-20 w-20 sm:mt-12 sm:h-24 sm:w-24 place-items-center rounded-full bg-red-500 text-white transition hover:scale-105 disabled:opacity-50"
          title="Arrêter l'enregistrement"
        >
          {busy ? <Loader2 className="animate-spin" size={34} /> : <Square size={32} fill="currentColor" />}
        </button>
        <p className="mt-4 text-sm text-muted">Arrêter et enregistrer</p>
        <p className="mt-8 max-w-md text-center text-xs text-muted">
          L'audio est écrit sur disque en continu : en cas de plantage, l'enregistrement pourra être récupéré au prochain lancement.
        </p>
      </div>
    );
  }

  const micDevice = devices.find((d) => d.id === settings.mic_device_id);

  return (
    <div className="mx-auto max-w-5xl px-4 py-6 sm:px-8 sm:py-8">
      <h1 className="text-2xl font-bold">
        Nouvel <span className="gradient-text">enregistrement</span>
      </h1>
      <p className="mt-1 text-sm text-muted">Choisissez votre micro et les applications à capturer (Discord, navigateur, Teams…).</p>
      {banner && <div className="mt-5">{banner}</div>}

      <div className="mt-6 grid grid-cols-1 gap-5 lg:grid-cols-[1fr_320px] xl:grid-cols-[1fr_340px]">
        <div className="space-y-5">
          <Card title="Micro" icon={<Mic size={16} className="text-violet-300" />} actions={<Toggle checked={settings.mic_enabled} onChange={(v) => updateSettings({ ...settings, mic_enabled: v })} />}>
            <select
              disabled={!settings.mic_enabled}
              value={settings.mic_device_id ?? ""}
              onChange={(e) => updateSettings({ ...settings, mic_device_id: e.target.value || null })}
              className="w-full rounded-xl border border-line bg-bg px-3 py-2 text-sm outline-none focus:border-accent disabled:opacity-40"
            >
              <option value="">Micro par défaut de Windows{devices.find((d) => d.is_default) ? ` (${devices.find((d) => d.is_default)!.name})` : ""}</option>
              {devices.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </select>
            {settings.mic_device_id && !micDevice && devices.length > 0 && <p className="mt-2 text-xs text-amber-300">Le micro choisi n'est plus branché.</p>}
          </Card>

          <Card
            title="Applications"
            icon={<AppWindow size={16} className="text-pink-300" />}
            actions={
              <Button variant="ghost" onClick={refresh} title="Rafraîchir">
                <RefreshCw size={15} className={cx(loadingApps && "animate-spin")} />
              </Button>
            }
          >
            <div className={cx("space-y-1.5", system && "pointer-events-none opacity-40")}>
              {rows.length === 0 && <p className="py-6 text-center text-sm text-muted">Aucune application ne joue de son pour l'instant.</p>}
              {rows.map((a) => {
                const fav = settings.favorite_apps.includes(a.exe);
                const on = picked.has(a.exe) && a.running;
                return (
                  <div
                    key={a.exe}
                    onClick={() => a.running && togglePick(a.exe)}
                    className={cx(
                      "flex cursor-pointer items-center gap-3 rounded-xl border px-3 py-2.5 transition",
                      on ? "border-accent/60 bg-accent/10" : "border-line bg-bg hover:border-zinc-600",
                      !a.running && "cursor-default opacity-50",
                    )}
                  >
                    <div className={cx("grid h-8 w-8 place-items-center rounded-lg text-sm font-bold", on ? "bg-gradient-to-br from-accent to-accent-2 text-white" : "bg-panel-2 text-zinc-300")}>
                      {a.name.charAt(0).toUpperCase()}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-medium">{a.name}</div>
                      <div className="truncate text-[11px] text-muted">{a.running ? a.exe : "non détecté — lancez l'application"}</div>
                    </div>
                    {a.active && <Badge tone="green">son actif</Badge>}
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        toggleFav(a.exe);
                      }}
                      title={fav ? "Retirer des favoris" : "Ajouter aux favoris (cochée par défaut)"}
                      className={cx("rounded-lg p-1.5 transition hover:bg-panel-2", fav ? "text-amber-300" : "text-zinc-600")}
                    >
                      <Star size={16} fill={fav ? "currentColor" : "none"} />
                    </button>
                    <input type="checkbox" readOnly checked={on} className="h-4 w-4 accent-violet-500" />
                  </div>
                );
              })}
            </div>
            <div className="mt-4 flex items-center gap-3 rounded-xl border border-dashed border-line px-3 py-3">
              <Monitor size={18} className="text-muted" />
              <div className="flex-1">
                <div className="text-sm font-medium">Tout le son du système</div>
                <div className="text-[11px] text-muted">Solution de secours : capture tout ce que vous entendez (remplace la sélection d'applis).</div>
              </div>
              <Toggle checked={system} onChange={setSystem} />
            </div>
          </Card>
        </div>

        <div className="order-first lg:order-none">
          <Card className="lg:sticky lg:top-6">
            <Input placeholder="Titre (optionnel) — ex. Brainstorm projet X" value={title} onChange={(e) => setTitle(e.target.value)} />
            <div className="my-6 flex flex-col items-center lg:my-8">
              <button
                onClick={start}
                disabled={busy || sources.length === 0}
                className="group grid h-24 w-24 place-items-center lg:h-32 lg:w-32 rounded-full bg-gradient-to-br from-red-500 to-pink-600 shadow-2xl shadow-red-500/30 transition hover:scale-105 disabled:cursor-not-allowed disabled:opacity-30 disabled:hover:scale-100"
                title="Démarrer l'enregistrement"
              >
                {busy ? <Loader2 className="animate-spin text-white" size={40} /> : <Circle size={44} className="text-white" fill="currentColor" />}
              </button>
              <p className="mt-4 text-sm font-medium">{sources.length === 0 ? "Sélectionnez au moins une source" : "Démarrer l'enregistrement"}</p>
            </div>
            <div className="space-y-1.5 border-t border-line pt-4">
              <div className="text-[11px] font-semibold uppercase tracking-wider text-muted">Pistes enregistrées</div>
              {sources.length === 0 && <div className="text-sm text-zinc-500">—</div>}
              {sources.map((s, i) => (
                <div key={i} className="flex items-center gap-2 text-sm text-zinc-300">
                  {s.kind === "mic" ? <Mic size={14} /> : s.kind === "system" ? <Monitor size={14} /> : <AppWindow size={14} />}
                  {s.kind === "mic" ? `Micro (${settings.user_name})` : s.kind === "system" ? "Son du système" : s.name}
                </div>
              ))}
              <p className="pt-2 text-[11px] leading-relaxed text-muted">
                Chaque source est une piste séparée : votre voix est identifiée sans IA, la diarisation ne sert que pour les autres. Utilisez un casque pour éviter que le micro ne capte vos interlocuteurs.
              </p>
            </div>
          </Card>
        </div>
      </div>
    </div>
  );
}
