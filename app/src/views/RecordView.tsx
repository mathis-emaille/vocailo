import { ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, LayoutGroup, motion } from "motion/react";
import { Mic, AppWindow, RefreshCw, Star, Monitor, Square, Loader2, TriangleAlert, Check, Headphones } from "lucide-react";
import { api, AudioApp, errMsg, fmtDuration, InputDevice, RecordStatus, Settings, SourceSpec, TrackStatus } from "../api";
import { Badge, Button, cx, Input, Toggle } from "../components/ui";
import { Select } from "../components/Select";
import { useContextMenu } from "../components/ContextMenu";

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

const spring = { type: "spring", stiffness: 380, damping: 32 } as const;

export default function RecordView(props: Props) {
  const { status } = props;
  const [busy, setBusy] = useState(false);
  return (
    <LayoutGroup>
      <AnimatePresence mode="popLayout" initial={false}>
        {status ? (
          <Recording key="rec" {...props} status={status} busy={busy} setBusy={setBusy} />
        ) : (
          <Setup key="setup" {...props} busy={busy} setBusy={setBusy} />
        )}
      </AnimatePresence>
    </LayoutGroup>
  );
}

/* ───────────────────────── Préparation ───────────────────────── */

function Setup({ settings, updateSettings, setStatus, toast, onStarted, banner, busy, setBusy }: Props & { busy: boolean; setBusy: (b: boolean) => void }) {
  const [apps, setApps] = useState<AudioApp[]>([]);
  const [devices, setDevices] = useState<InputDevice[]>([]);
  const [picked, setPicked] = useState<Set<string>>(new Set(settings.favorite_apps));
  const [system, setSystem] = useState(false);
  const [title, setTitle] = useState("");
  const [loadingApps, setLoadingApps] = useState(false);
  const menu = useContextMenu();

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
    refresh();
    const t = setInterval(() => api.listAudioApps().then(setApps).catch(() => {}), 4000);
    return () => clearInterval(t);
  }, [refresh]);

  // Favoris non détectés (app fermée ou sans session audio) affichés en grisé.
  const rows = useMemo(() => {
    const known = new Set(apps.map((a) => a.exe));
    const missing: AudioApp[] = settings.favorite_apps
      .filter((exe) => !known.has(exe))
      .map((exe) => ({ exe, name: exe.replace(/\.exe$/, "").replace(/^./, (c) => c.toUpperCase()), active: false, running: false }));
    return [...apps, ...missing];
  }, [apps, settings.favorite_apps]);

  const toggleFav = (exe: string) => {
    const fav = settings.favorite_apps.includes(exe) ? settings.favorite_apps.filter((x) => x !== exe) : [...settings.favorite_apps, exe];
    updateSettings({ ...settings, favorite_apps: fav });
  };

  const togglePick = (exe: string) =>
    setPicked((p) => {
      const n = new Set(p);
      n.has(exe) ? n.delete(exe) : n.add(exe);
      return n;
    });

  const sources: SourceSpec[] = useMemo(() => {
    const s: SourceSpec[] = [];
    if (settings.mic_enabled) s.push({ kind: "mic", device_id: settings.mic_device_id });
    if (system) s.push({ kind: "system" });
    else for (const a of rows) if (picked.has(a.exe) && a.running) s.push({ kind: "app", exe: a.exe, name: a.name });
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

  const micDevice = devices.find((d) => d.id === settings.mic_device_id);
  const defaultMic = devices.find((d) => d.is_default);
  const ready = sources.length > 0;

  return (
    <motion.div
      initial={{ opacity: 0, y: 16 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.97, filter: "blur(6px)" }}
      transition={{ duration: 0.3, ease: [0.22, 1, 0.36, 1] }}
      className="mx-auto max-w-5xl px-4 py-6 sm:px-8 sm:py-8"
    >
      {banner && <div className="mb-5">{banner}</div>}

      {/* Héros : bouton d'enregistrement et pistes sélectionnées. */}
      <section className="hero-card relative overflow-hidden rounded-3xl border border-line p-6 sm:p-8">
        <div className="relative flex flex-col items-center gap-6 md:flex-row md:gap-10">
          <div className="relative grid place-items-center">
            {ready && <span className="idle-halo absolute inset-0 rounded-full" />}
            <motion.button
              layoutId="rec-button"
              transition={spring}
              onClick={start}
              disabled={busy || !ready}
              whileHover={ready ? { scale: 1.06 } : undefined}
              whileTap={ready ? { scale: 0.94 } : undefined}
              className="relative grid h-28 w-28 place-items-center rounded-full bg-gradient-to-br from-red-500 to-pink-600 shadow-2xl shadow-red-500/30 disabled:cursor-not-allowed disabled:opacity-30 sm:h-32 sm:w-32"
              title="Démarrer l'enregistrement"
            >
              {busy ? <Loader2 className="animate-spin text-white" size={40} /> : <motion.span layoutId="rec-icon" className="h-10 w-10 rounded-full bg-white" />}
            </motion.button>
          </div>

          <div className="w-full min-w-0 flex-1">
            <h1 className="text-center text-2xl font-bold tracking-tight md:text-left sm:text-3xl">
              {ready ? "Prêt à enregistrer" : <span className="text-zinc-400">Choisissez une source</span>}
            </h1>
            <p className="mt-1 text-center text-sm text-muted md:text-left">
              {ready ? "Cliquez sur le bouton pour démarrer. Chaque source devient une piste séparée." : "Activez le micro ou sélectionnez une application ci-dessous."}
            </p>
            <Input className="mt-4" placeholder="Titre (optionnel) — ex. Brainstorm projet X" value={title} onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => e.key === "Enter" && ready && start()} />
            <div className="mt-3 flex min-h-8 flex-wrap justify-center gap-2 md:justify-start">
              <AnimatePresence initial={false}>
                {sources.map((s) => {
                  const key = s.kind === "app" ? s.exe : s.kind;
                  return (
                    <motion.span
                      key={key}
                      layout
                      initial={{ opacity: 0, scale: 0.6 }}
                      animate={{ opacity: 1, scale: 1 }}
                      exit={{ opacity: 0, scale: 0.6 }}
                      transition={spring}
                      className="inline-flex items-center gap-1.5 rounded-full border border-line bg-panel-2/80 px-3 py-1 text-xs text-zinc-200"
                    >
                      {s.kind === "mic" ? <Mic size={12} className="text-violet-300" /> : s.kind === "system" ? <Monitor size={12} className="text-pink-300" /> : <AppWindow size={12} className="text-pink-300" />}
                      {s.kind === "mic" ? `Micro (${settings.user_name})` : s.kind === "system" ? "Son du système" : s.name}
                    </motion.span>
                  );
                })}
              </AnimatePresence>
            </div>
          </div>
        </div>
      </section>

      <div className="mt-5 grid grid-cols-1 gap-5 lg:grid-cols-[320px_1fr]">
        {/* Micro */}
        <Panel delay={0.05}>
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <IconTile on={settings.mic_enabled} tone="violet">
                <Mic size={18} />
              </IconTile>
              <div>
                <div className="text-sm font-semibold">Votre micro</div>
                <div className="text-xs text-muted">Votre voix, sur sa propre piste</div>
              </div>
            </div>
            <Toggle checked={settings.mic_enabled} onChange={(v) => updateSettings({ ...settings, mic_enabled: v })} />
          </div>
          <motion.div animate={{ opacity: settings.mic_enabled ? 1 : 0.4 }} className="mt-4">
            <Select
              className="w-full"
              disabled={!settings.mic_enabled}
              value={settings.mic_device_id ?? ""}
              onChange={(v) => updateSettings({ ...settings, mic_device_id: v || null })}
              options={[
                { value: "", label: "Micro par défaut de Windows", hint: defaultMic?.name },
                ...devices.map((d) => ({ value: d.id, label: d.name.replace(/\s*\(.*\)$/, ""), hint: d.name.match(/\((.*)\)$/)?.[1] })),
              ]}
            />
            {settings.mic_device_id && !micDevice && devices.length > 0 && <p className="mt-2 text-xs text-amber-300">Le micro choisi n'est plus branché.</p>}
          </motion.div>
          <div className="mt-4 flex gap-2.5 rounded-xl bg-bg/60 p-3 text-[11px] leading-relaxed text-muted">
            <Headphones size={15} className="mt-0.5 shrink-0" />
            Utilisez un casque : sinon le micro capte aussi vos interlocuteurs.
          </div>
        </Panel>

        {/* Applications */}
        <Panel delay={0.1}>
          <div className="mb-4 flex items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <IconTile on={sources.some((s) => s.kind !== "mic")} tone="pink">
                <AppWindow size={18} />
              </IconTile>
              <div>
                <div className="text-sm font-semibold">Applications</div>
                <div className="text-xs text-muted">Discord, navigateur, Teams… chacune sur sa piste</div>
              </div>
            </div>
            <Button variant="ghost" onClick={refresh} title="Rafraîchir">
              <RefreshCw size={15} className={cx(loadingApps && "animate-spin")} />
            </Button>
          </div>

          <motion.div animate={{ opacity: system ? 0.35 : 1 }} className={cx("grid grid-cols-1 gap-2 sm:grid-cols-2", system && "pointer-events-none")}>
            {rows.length === 0 && <p className="col-span-full py-8 text-center text-sm text-muted">Aucune application ne joue de son pour l'instant.</p>}
            <AnimatePresence initial={false}>
              {rows.map((a, i) => {
                const fav = settings.favorite_apps.includes(a.exe);
                const on = picked.has(a.exe) && a.running;
                return (
                  <motion.div
                    key={a.exe}
                    layout
                    initial={{ opacity: 0, y: 8 }}
                    animate={{ opacity: a.running ? 1 : 0.45, y: 0 }}
                    exit={{ opacity: 0, scale: 0.9 }}
                    transition={{ ...spring, delay: Math.min(i, 8) * 0.025 }}
                    whileHover={a.running ? { y: -2 } : undefined}
                    whileTap={a.running ? { scale: 0.98 } : undefined}
                    onClick={() => a.running && togglePick(a.exe)}
                    onContextMenu={(e) =>
                      menu(e, [
                        { label: on ? "Ne pas enregistrer" : "Enregistrer cette application", icon: <Check size={14} />, disabled: !a.running, onSelect: () => togglePick(a.exe) },
                        { label: fav ? "Retirer des favoris" : "Ajouter aux favoris", icon: <Star size={14} />, onSelect: () => toggleFav(a.exe) },
                        "separator",
                        { label: "Rafraîchir la liste", icon: <RefreshCw size={14} />, onSelect: refresh },
                      ])
                    }
                    className={cx(
                      "group relative flex cursor-pointer items-center gap-3 rounded-xl border px-3 py-2.5 transition-colors",
                      on ? "border-accent/60 bg-accent/10" : "border-line bg-bg hover:border-zinc-600",
                      !a.running && "cursor-default",
                    )}
                  >
                    <div className={cx("relative grid h-9 w-9 shrink-0 place-items-center rounded-lg text-sm font-bold transition-colors", on ? "bg-gradient-to-br from-accent to-accent-2 text-white" : "bg-panel-2 text-zinc-300")}>
                      {a.name.charAt(0).toUpperCase()}
                      {a.active && <span className="live-dot absolute -right-0.5 -top-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg bg-emerald-400" title="Son actif" />}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-medium">{a.name}</div>
                      <div className="truncate text-[11px] text-muted">{a.running ? (a.active ? "joue du son" : a.exe) : "non détectée"}</div>
                    </div>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        toggleFav(a.exe);
                      }}
                      title={fav ? "Retirer des favoris" : "Ajouter aux favoris (cochée par défaut)"}
                      className={cx("rounded-lg p-1.5 transition hover:bg-panel-2", fav ? "text-amber-300" : "text-zinc-600 opacity-0 group-hover:opacity-100")}
                    >
                      <Star size={15} fill={fav ? "currentColor" : "none"} />
                    </button>
                    <span className={cx("grid h-5 w-5 shrink-0 place-items-center rounded-md border transition", on ? "border-transparent bg-accent text-white" : "border-zinc-600")}>
                      <AnimatePresence>
                        {on && (
                          <motion.span initial={{ scale: 0 }} animate={{ scale: 1 }} exit={{ scale: 0 }} transition={spring}>
                            <Check size={13} strokeWidth={3} />
                          </motion.span>
                        )}
                      </AnimatePresence>
                    </span>
                  </motion.div>
                );
              })}
            </AnimatePresence>
          </motion.div>

          <div className="mt-3 flex items-center gap-3 rounded-xl border border-dashed border-line px-3 py-3">
            <Monitor size={18} className="text-muted" />
            <div className="flex-1">
              <div className="text-sm font-medium">Tout le son du système</div>
              <div className="text-[11px] text-muted">Solution de secours : remplace la sélection d'applications.</div>
            </div>
            <Toggle checked={system} onChange={setSystem} />
          </div>
        </Panel>
      </div>
    </motion.div>
  );
}

function Panel({ children, delay = 0 }: { children: ReactNode; delay?: number }) {
  return (
    <motion.section
      initial={{ opacity: 0, y: 14 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.35, delay, ease: [0.22, 1, 0.36, 1] }}
      className="rounded-2xl border border-line bg-panel/80 p-4 backdrop-blur sm:p-5"
    >
      {children}
    </motion.section>
  );
}

function IconTile({ on, tone, children }: { on: boolean; tone: "violet" | "pink"; children: ReactNode }) {
  return (
    <div
      className={cx(
        "grid h-10 w-10 place-items-center rounded-xl transition-colors duration-300",
        on ? (tone === "violet" ? "bg-violet-500/20 text-violet-300" : "bg-pink-500/20 text-pink-300") : "bg-panel-2 text-zinc-500",
      )}
    >
      {children}
    </div>
  );
}

/* ───────────────────────── Enregistrement ───────────────────────── */

function Recording({ status, setStatus, toast, onStopped, busy, setBusy }: Props & { status: RecordStatus; busy: boolean; setBusy: (b: boolean) => void }) {
  const stop = async () => {
    setBusy(true);
    try {
      const meta = await api.stopRecording();
      setStatus(null);
      onStopped(meta.id);
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  const peak = Math.max(0, ...status.tracks.map((t) => level01(t.level)));

  return (
    <motion.div
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0, scale: 0.97 }}
      transition={{ duration: 0.35 }}
      className="relative mx-auto flex min-h-full max-w-3xl flex-col items-center px-4 py-8 sm:px-8 sm:py-12"
    >
      <motion.div initial={{ opacity: 0, y: -10 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.15 }}>
        <Badge tone="red">
          <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-red-400" /> ENREGISTREMENT EN COURS
        </Badge>
      </motion.div>
      <motion.h1 initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ delay: 0.2 }} className="mt-4 text-center text-lg font-medium text-zinc-300">
        {status.title}
      </motion.h1>

      <Timer seconds={status.elapsed} />

      <div className="mt-8 w-full space-y-3 sm:mt-10">
        {status.tracks.map((t, i) => (
          <motion.div
            key={t.id}
            initial={{ opacity: 0, y: 20 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ ...spring, delay: 0.25 + i * 0.07 }}
            className="rounded-2xl border border-line bg-panel/70 px-5 py-4 backdrop-blur"
          >
            <div className="mb-3 flex flex-wrap items-center gap-2 text-sm">
              {t.kind === "mic" ? <Mic size={16} className="text-violet-300" /> : t.kind === "system" ? <Monitor size={16} className="text-pink-300" /> : <AppWindow size={16} className="text-pink-300" />}
              <span className="font-medium">{t.label}</span>
              {t.error && (
                <span className="flex items-center gap-1 text-xs text-amber-300 sm:ml-auto">
                  <TriangleAlert size={14} /> {t.error}
                </span>
              )}
            </div>
            <Waveform track={t} />
          </motion.div>
        ))}
      </div>

      <div className="relative mt-10 grid place-items-center sm:mt-12">
        {/* Halo qui réagit au volume. */}
        <motion.span
          className="absolute h-24 w-24 rounded-full bg-red-500/30 blur-md"
          animate={{ scale: 1 + peak * 0.9, opacity: 0.35 + peak * 0.6 }}
          transition={{ type: "spring", stiffness: 300, damping: 20 }}
        />
        <span className="recording-pulse absolute h-24 w-24 rounded-full" />
        <motion.button
          layoutId="rec-button"
          transition={spring}
          onClick={stop}
          disabled={busy}
          whileHover={{ scale: 1.06 }}
          whileTap={{ scale: 0.92 }}
          className="relative grid h-24 w-24 place-items-center rounded-full bg-gradient-to-br from-red-500 to-pink-600 text-white shadow-2xl shadow-red-500/40 disabled:opacity-50"
          title="Arrêter l'enregistrement"
        >
          {busy ? <Loader2 className="animate-spin" size={34} /> : <motion.span layoutId="rec-icon" className="h-8 w-8 rounded-[7px] bg-white" />}
        </motion.button>
      </div>
      <p className="mt-4 flex items-center gap-1.5 text-sm text-muted">
        <Square size={12} fill="currentColor" /> Arrêter et enregistrer
      </p>
      <p className="mt-8 max-w-md text-center text-xs text-muted">
        L'audio est écrit sur disque en continu : en cas de plantage, l'enregistrement pourra être récupéré au prochain lancement.
      </p>
    </motion.div>
  );
}

/** Niveau 0..1 sur une échelle perceptive (−60 dB → 0). */
function level01(level: number) {
  const db = level > 0 ? 20 * Math.log10(level) : -60;
  return Math.max(0, Math.min(1, (db + 60) / 60));
}

/** Chronomètre dont les chiffres défilent. */
function Timer({ seconds }: { seconds: number }) {
  const text = fmtDuration(seconds);
  return (
    <motion.div
      initial={{ opacity: 0, scale: 0.8 }}
      animate={{ opacity: 1, scale: 1 }}
      transition={{ ...spring, delay: 0.1 }}
      className="mt-5 flex font-mono text-6xl font-light tabular-nums tracking-tight sm:text-8xl"
    >
      {text.split("").map((c, i) => (
        <span key={i} className="relative inline-block overflow-hidden" style={{ width: c === ":" ? "0.45em" : "0.6em" }}>
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.span
              key={c}
              initial={{ y: "-100%", opacity: 0 }}
              animate={{ y: 0, opacity: 1 }}
              exit={{ y: "100%", opacity: 0 }}
              transition={{ duration: 0.25, ease: [0.22, 1, 0.36, 1] }}
              className="inline-block w-full text-center"
            >
              {c}
            </motion.span>
          </AnimatePresence>
        </span>
      ))}
    </motion.div>
  );
}

const BARS = 64;

/** Forme d'onde défilante construite à partir des niveaux successifs de la piste. */
function Waveform({ track }: { track: TrackStatus }) {
  const hist = useRef<number[]>(Array(BARS).fill(0));
  const [, tick] = useState(0);
  useEffect(() => {
    hist.current = [...hist.current.slice(1), level01(track.level)];
    tick((n) => n + 1);
  }, [track.level]);
  const mic = track.kind === "mic";
  return (
    <div className="flex h-10 items-center gap-[2px]">
      {hist.current.map((v, i) => (
        <span
          key={i}
          className={cx("flex-1 rounded-full transition-[height] duration-100", mic ? "bg-violet-400" : "bg-pink-400")}
          style={{ height: `${Math.max(6, v * 100)}%`, opacity: 0.25 + (i / BARS) * 0.75 }}
        />
      ))}
    </div>
  );
}
