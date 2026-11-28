import { ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, LayoutGroup, motion } from "motion/react";
import { AppIcon, TrackIcon } from "../components/Icons";
import { Mic, AppWindow, ChevronRight, RefreshCw, Star, Monitor, Loader2, TriangleAlert, Check } from "lucide-react";
import { api, AudioApp, errMsg, fmtDuration, InputDevice, RecordStatus, SessionMeta, Settings, SourceSpec, TrackStatus } from "../api";
import { afterStartSound, sfx } from "../sfx";
import { Badge, Button, cx, HERO, Input, PAGE, Panel, Toggle } from "../components/ui";
import { Select } from "../components/Select";
import { Info } from "../components/Tooltip";
import { useContextMenu } from "../components/ContextMenu";
import { locale, useT } from "../i18n";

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
  sessions: SessionMeta[];
  onOpenSession: (id: string) => void;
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

function Setup({ settings, updateSettings, setStatus, toast, onStarted, banner, sessions, onOpenSession, busy, setBusy }: Props & { busy: boolean; setBusy: (b: boolean) => void }) {
  const [apps, setApps] = useState<AudioApp[]>([]);
  const [devices, setDevices] = useState<InputDevice[]>([]);
  const [picked, setPicked] = useState<Set<string>>(new Set(settings.favorite_apps));
  const [system, setSystem] = useState(false);
  const [title, setTitle] = useState("");
  const [loadingApps, setLoadingApps] = useState(false);
  const menu = useContextMenu();
  const t = useT();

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
    const iv = setInterval(() => api.listAudioApps().then(setApps).catch(() => {}), 4000);
    return () => clearInterval(iv);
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
      sfx.start();
      await afterStartSound();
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
      className={PAGE}
    >
      {banner}

      {/* Héros : bouton d'enregistrement et pistes sélectionnées. */}
      <section className={HERO}>
        <div className="relative flex items-center gap-5 sm:gap-6">
          <div className="relative grid shrink-0 place-items-center" title={busy ? undefined : ready ? t("record.start") : t("record.needSource")}>
            {ready && <span className="idle-halo absolute inset-0 rounded-full" />}
            <motion.button
              layoutId="rec-button"
              transition={spring}
              onClick={start}
              disabled={busy || !ready}
              whileHover={ready ? { scale: 1.06 } : undefined}
              whileTap={ready ? { scale: 0.94 } : undefined}
              className="relative grid h-[72px] w-[72px] place-items-center rounded-full bg-gradient-to-br from-red-500 to-pink-600 shadow-2xl shadow-red-500/30 disabled:cursor-not-allowed disabled:opacity-30"
            >
              {busy ? <Loader2 className="animate-spin text-white" size={24} /> : <motion.span layoutId="rec-icon" className="h-6 w-6 rounded-full bg-white" />}
            </motion.button>
          </div>

          <div className="w-full min-w-0 flex-1">
            <h1 className="text-xl font-semibold tracking-tight text-fg">{t("nav.record")}</h1>
            <div className="mb-3 mt-1 flex items-center gap-2 text-xs text-muted" title={ready ? undefined : t("record.needSource")}>
              <span className={cx("h-2 w-2 shrink-0 rounded-full", ready ? "bg-emerald-400" : "bg-zinc-500")} />
              <span className="truncate">{ready ? t("dict.ready") : t("record.noSource")}</span>
            </div>
            <Input className="py-2" placeholder={t("record.titlePlaceholder")} title={t("record.titleHint")} value={title} onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => e.key === "Enter" && ready && start()} />
            <div className="mt-2.5 flex flex-wrap gap-2 empty:hidden">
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
                      className="inline-flex items-center gap-1.5 rounded-full border border-line bg-panel-2/80 px-3 py-1 text-xs text-fg"
                    >
                      <TrackIcon kind={s.kind} exe={s.kind === "app" ? s.exe : null} size={13} />
                      {s.kind === "mic" ? t("record.micChip", { name: settings.user_name }) : s.kind === "system" ? t("record.systemSound") : s.name}
                    </motion.span>
                  );
                })}
              </AnimatePresence>
            </div>
          </div>
        </div>
      </section>

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-[320px_minmax(0,1fr)]">
        {/* Micro */}
        <Panel delay={0.05} icon={<Mic size={18} />} tone="violet" on={settings.mic_enabled} title={t("record.mic")} hint={t("record.micInfo")} actions={<Toggle checked={settings.mic_enabled} onChange={(v) => updateSettings({ ...settings, mic_enabled: v })} />}>
          <motion.div animate={{ opacity: settings.mic_enabled ? 1 : 0.4 }}>
            <Select
              className="w-full"
              disabled={!settings.mic_enabled}
              value={settings.mic_device_id ?? ""}
              onChange={(v) => updateSettings({ ...settings, mic_device_id: v || null })}
              options={[
                { value: "", label: t("record.defaultMic"), hint: defaultMic?.name },
                ...devices.map((d) => ({ value: d.id, label: d.name.replace(/\s*\(.*\)$/, ""), hint: d.name.match(/\((.*)\)$/)?.[1] })),
              ]}
            />
            {settings.mic_device_id && !micDevice && devices.length > 0 && (
              <p className="mt-2 flex items-center gap-1.5 text-xs text-amber-300">
                <TriangleAlert size={13} /> {t("record.unplugged")}
              </p>
            )}
          </motion.div>
        </Panel>

        {/* Applications */}
        <Panel
          delay={0.1}
          icon={<AppWindow size={18} />}
          tone="pink"
          on={sources.some((s) => s.kind !== "mic")}
          title={t("record.apps")}
          hint={t("record.appsInfo")}
          actions={
            <Button variant="ghost" onClick={refresh} title={t("record.refresh")}>
              <RefreshCw size={15} className={cx(loadingApps && "animate-spin")} />
            </Button>
          }
        >
          <motion.div animate={{ opacity: system ? 0.35 : 1 }} className={cx("grid grid-cols-1 gap-2 sm:grid-cols-2", system && "pointer-events-none")}>
            {rows.length === 0 && <p className="col-span-full py-8 text-center text-sm text-muted" title={t("record.noAppsHint")}>{t("record.noApps")}</p>}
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
                        { label: on ? t("record.dontRecord") : t("record.recordApp"), icon: <Check size={14} />, disabled: !a.running, onSelect: () => togglePick(a.exe) },
                        { label: fav ? t("record.unfav") : t("record.fav"), icon: <Star size={14} />, onSelect: () => toggleFav(a.exe) },
                        "separator",
                        { label: t("record.refreshList"), icon: <RefreshCw size={14} />, onSelect: refresh },
                      ])
                    }
                    className={cx(
                      "group relative flex cursor-pointer items-center gap-3 rounded-xl border px-3 py-2.5 transition-colors",
                      on ? "border-accent/60 bg-accent/10" : "border-line bg-bg hover:border-zinc-600",
                      !a.running && "cursor-default",
                    )}
                  >
                    <div className={cx("relative grid h-9 w-9 shrink-0 place-items-center rounded-lg text-sm font-bold transition-colors", on ? "bg-gradient-to-br from-accent/30 to-accent-2/30 text-fg ring-1 ring-accent/60" : "bg-panel-2 text-zinc-300")}>
                      <AppIcon exe={a.exe} size={24} fallback={a.name.charAt(0).toUpperCase()} className={cx(!a.running && "grayscale")} />
                      {a.active && <span className="live-dot absolute -right-0.5 -top-0.5 h-2.5 w-2.5 rounded-full border-2 border-bg bg-emerald-400" title={t("record.activeSound")} />}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-medium">{a.name}</div>
                      <div className="truncate text-[11px] text-muted">{a.running ? a.exe : t("record.closed")}</div>
                    </div>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        toggleFav(a.exe);
                      }}
                      title={fav ? t("record.unfav") : t("record.favHint")}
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
              <div className="flex items-center gap-1.5 text-sm font-medium">
                {t("record.allSound")} <Info>{t("record.allSoundInfo")}</Info>
              </div>
            </div>
            <Toggle checked={system} onChange={setSystem} />
          </div>
        </Panel>
      </div>

      <RecentSessions sessions={sessions} onOpen={onOpenSession} />
    </motion.div>
  );
}

/** Jour d'une session, en clair (« Aujourd'hui », « Hier », sinon la date). */
function dayLabel(iso: string, t: ReturnType<typeof useT>): string {
  const d = new Date(iso);
  const today = new Date();
  const yesterday = new Date();
  yesterday.setDate(today.getDate() - 1);
  if (d.toDateString() === today.toDateString()) return t("dict.today");
  if (d.toDateString() === yesterday.toDateString()) return t("dict.yesterday");
  return d.toLocaleDateString(locale(), { weekday: "long", day: "numeric", month: "long" });
}

/** Les dernières sessions, au format de l'historique de la Dictée. Un clic ouvre la session dans l'onglet Sessions. */
function RecentSessions({ sessions, onOpen }: { sessions: SessionMeta[]; onOpen: (id: string) => void }) {
  const t = useT();
  const groups = useMemo(() => {
    const recent = [...sessions].sort((a, b) => b.created_at.localeCompare(a.created_at)).slice(0, 5);
    const out: { day: string; items: SessionMeta[] }[] = [];
    for (const s of recent) {
      const day = dayLabel(s.created_at, t);
      if (out[out.length - 1]?.day !== day) out.push({ day, items: [] });
      out[out.length - 1].items.push(s);
    }
    return out;
  }, [sessions, t]);
  if (groups.length === 0) return null;
  return (
    <section>
      <header className="mb-3 flex flex-wrap items-center gap-2">
        <h2 className="mr-auto flex items-center gap-2 text-sm font-semibold text-fg">
          {t("record.recent")}
          <span className="rounded-full bg-fg/[0.07] px-2 py-0.5 text-[11px] font-medium tabular-nums text-muted">{sessions.length}</span>
        </h2>
        <Button variant="ghost" onClick={() => onOpen(groups[0].items[0].id)}>
          {t("record.seeAll")} <ChevronRight size={15} />
        </Button>
      </header>
      <div className="flex flex-col gap-5">
        {groups.map((g) => (
          <section key={g.day}>
            <h3 className="mb-2 px-1 text-[11px] font-semibold uppercase tracking-wider text-muted">{g.day}</h3>
            <ul className="flex flex-col gap-1.5">
              {g.items.map((s) => (
                <li key={s.id}>
                  <button
                    onClick={() => onOpen(s.id)}
                    className="group flex w-full items-center gap-4 rounded-2xl border border-line/60 bg-panel px-4 py-3 text-left outline-none transition hover:border-line hover:bg-panel-2 focus-visible:border-accent/60"
                  >
                    <div className="w-16 shrink-0 whitespace-nowrap text-[11px] leading-5 text-muted">
                      <div className="font-medium tabular-nums text-fg/80">{new Date(s.created_at).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" })}</div>
                      <div className="tabular-nums">{fmtDuration(s.duration_s)}</div>
                    </div>
                    <span className="min-w-0 flex-1 truncate text-sm font-medium text-fg">{s.title}</span>
                    <Badge tone={s.transcript ? "violet" : "zinc"}>{s.transcript ? t("sessions.status.transcribed") : t("sessions.status.audio")}</Badge>
                    <ChevronRight size={15} className="shrink-0 text-muted opacity-0 transition group-hover:opacity-100" />
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </section>
  );
}

/* ───────────────────────── Enregistrement ───────────────────────── */

function Recording({ status, setStatus, toast, onStopped, busy, setBusy }: Props & { status: RecordStatus; busy: boolean; setBusy: (b: boolean) => void }) {
  const t = useT();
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

  const peak = Math.max(0, ...status.tracks.map((tr) => level01(tr.level)));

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
          <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-red-400" /> REC
        </Badge>
      </motion.div>
      <motion.h1 initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ delay: 0.2 }} className="mt-4 text-center text-lg font-medium text-zinc-300">
        {status.title}
      </motion.h1>

      <Timer seconds={status.elapsed} />

      <div className="mt-8 w-full space-y-3 sm:mt-10">
        {status.tracks.map((tr, i) => (
          <motion.div
            key={tr.id}
            initial={{ opacity: 0, y: 20 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ ...spring, delay: 0.25 + i * 0.07 }}
            className="rounded-2xl border border-line bg-panel/70 px-5 py-4 backdrop-blur"
          >
            <div className="mb-3 flex flex-wrap items-center gap-2 text-sm">
              <TrackIcon kind={tr.kind} exe={tr.exe} size={18} />
              <span className="font-medium">{tr.label}</span>
              {tr.error && (
                <span className="flex items-center gap-1 text-xs text-amber-300 sm:ml-auto">
                  <TriangleAlert size={14} /> {tr.error}
                </span>
              )}
            </div>
            <Waveform track={tr} />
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
          title={t("record.stopHint")}
        >
          {busy ? <Loader2 className="animate-spin" size={34} /> : <motion.span layoutId="rec-icon" className="h-8 w-8 rounded-[7px] bg-white" />}
        </motion.button>
      </div>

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
