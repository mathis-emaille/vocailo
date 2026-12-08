import { ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "motion/react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm } from "./components/Confirm";
import TitleBar from "./components/TitleBar";
import PipView from "./views/PipView";
import { enterPip, exitPip } from "./windowing";
import { AudioLines, Library, Mic, Settings as SettingsIcon, LifeBuoy, X, CircleAlert, CircleCheck } from "lucide-react";
import { api, errMsg, RecordStatus, SessionMeta, Settings } from "./api";
import { Button, cx } from "./components/ui";
import RecordView from "./views/RecordView";
import SessionsView from "./views/SessionsView";
import SettingsView from "./views/SettingsView";
import DictationView from "./views/DictationView";
import { useLocalEngine } from "./localEngine";
import { LocalSetupPrompt } from "./components/LocalEngine";
import { hideSplash } from "./splash";
import { setSoundsEnabled, sfx } from "./sfx";
import { UpdateBanner, useUpdater, VersionLine } from "./updater";
import { isLang, setLang, systemLang, t as tr, useT } from "./i18n";
import { applyTheme, isTheme } from "./theme";

type View = "record" | "dictation" | "sessions" | "settings";

export interface Toast {
  id: number;
  kind: "error" | "info";
  text: string;
}

function without<T>(o: Record<string, T>, k: string): Record<string, T> {
  const { [k]: _, ...rest } = o;
  return rest;
}

export interface Jobs {
  finalize: Record<string, number>;
  transcribe: Record<string, { progress: number; stage: string }>;
  /** Sessions being summarized by Claude Code. */
  summary: Record<string, true>;
}

export default function App() {
  const t = useT();
  const [view, setView] = useState<View>("dictation");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [sessions, setSessions] = useState<SessionMeta[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [status, setStatus] = useState<RecordStatus | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [jobs, setJobs] = useState<Jobs>({ finalize: {}, transcribe: {}, summary: {} });
  const [transcriptRev, setTranscriptRev] = useState(0);
  const toastId = useRef(0);

  const toast = useCallback((text: string, kind: Toast["kind"] = "error") => {
    const id = ++toastId.current;
    setToasts((t) => [...t, { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "error" ? 9000 : 4000);
  }, []);

  // Thème et langue suivent les réglages, appliqués dès leur changement.
  useEffect(() => {
    if (!settings) return;
    const th = isTheme(settings.theme) ? settings.theme : "dark";
    applyTheme(th);
    try {
      localStorage.setItem("theme", th);
    } catch {
      // Simple confort au démarrage : sans stockage, le thème sombre s'affiche un instant.
    }
  }, [settings?.theme]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (settings && isLang(settings.language)) setLang(settings.language);
  }, [settings?.language]); // eslint-disable-line react-hooks/exhaustive-deps

  const local = useLocalEngine(toast);
  useEffect(() => setSoundsEnabled(settings?.sounds ?? true), [settings?.sounds]);
  const updater = useUpdater(toast);
  const refreshLocal = local.refresh;
  useEffect(() => {
    if (settings) refreshLocal();
  }, [settings?.local_model, settings?.local_use_gpu]); // eslint-disable-line react-hooks/exhaustive-deps

  const refreshSessions = useCallback(() => {
    api.listSessions().then(setSessions).catch((e) => toast(errMsg(e)));
  }, [toast]);

  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        // Premier lancement : la langue du système devient le réglage.
        if (!isLang(s.language)) {
          s = { ...s, language: systemLang() };
          api.saveSettings(s).catch(() => {});
        }
        setSettings(s);
      })
      .catch((e) => toast(errMsg(e)))
      .finally(hideSplash);
    api.recordStatus().then(setStatus);
    refreshSessions();
  }, [refreshSessions, toast]);

  // Événements du backend.
  useEffect(() => {
    const subs = [
      listen("sessions-changed", () => refreshSessions()),
      listen<{ id: string; progress: number }>("finalize-progress", (e) =>
        setJobs((j) => ({ ...j, finalize: { ...j.finalize, [e.payload.id]: e.payload.progress } })),
      ),
      listen<{ id: string; progress: number; stage: string }>("transcribe-progress", (e) =>
        setJobs((j) => ({ ...j, transcribe: { ...j.transcribe, [e.payload.id]: { progress: e.payload.progress, stage: e.payload.stage } } })),
      ),
      listen<{ id: string }>("transcribe-done", (e) => {
        setJobs((j) => {
          const t = { ...j.transcribe };
          delete t[e.payload.id];
          return { ...j, transcribe: t };
        });
        setTranscriptRev((r) => r + 1);
        sfx.done();
        toast(tr("toast.transcribeDone"), "info");
      }),
      listen<{ id: string; error: string }>("transcribe-error", (e) => {
        setJobs((j) => {
          const t = { ...j.transcribe };
          delete t[e.payload.id];
          return { ...j, transcribe: t };
        });
        sfx.error();
        toast(tr("toast.transcribeFailed", { error: e.payload.error }));
      }),
      listen<{ id: string }>("summary-start", (e) => setJobs((j) => ({ ...j, summary: { ...j.summary, [e.payload.id]: true } }))),
      listen<{ id: string }>("summary-done", (e) => {
        setJobs((j) => ({ ...j, summary: without(j.summary, e.payload.id) }));
        setTranscriptRev((r) => r + 1);
        sfx.done();
        toast(tr("toast.summaryDone"), "info");
      }),
      listen<{ id: string; error: string }>("summary-error", (e) => {
        setJobs((j) => ({ ...j, summary: without(j.summary, e.payload.id) }));
        sfx.error();
        toast(tr("toast.summaryFailed", { error: e.payload.error }));
      }),
      listen<{ id: string; error: string }>("app-error", (e) => toast(e.payload.error)),
    ];
    return () => subs.forEach((p) => p.then((un) => un()));
  }, [refreshSessions, toast]);

  // Sondage du statut d'enregistrement (VU-mètres, chrono).
  useEffect(() => {
    if (!status) return;
    const t = setInterval(() => api.recordStatus().then(setStatus), 120);
    return () => clearInterval(t);
  }, [status !== null]); // eslint-disable-line react-hooks/exhaustive-deps

  const [pip, setPip] = useState(false);
  const togglePip = async (on: boolean) => {
    try {
      if (on) await enterPip();
      else await exitPip();
      setPip(on);
    } catch (e) {
      toast(errMsg(e));
    }
  };

  // Fermeture : si un enregistrement est en cours, on propose de l'arrêter proprement d'abord.
  const closeApp = async () => {
    if (status) {
      const ok = await confirm({ title: t("quit.title"), message: t("quit.message"), confirm: t("quit.confirm") });
      if (!ok) return;
      try {
        await api.stopRecording();
      } catch (e) {
        toast(errMsg(e));
        return;
      }
    }
    await getCurrentWindow().close();
  };

  /** Applies and saves. Refused by the backend: the previous settings come back. */
  const updateSettings = async (s: Settings) => {
    const prev = settings;
    setSettings(s);
    try {
      await api.saveSettings(s);
      return true;
    } catch (e) {
      if (prev) setSettings(prev);
      toast(errMsg(e));
      return false;
    }
  };

  const interrupted = sessions.filter((s) => s.interrupted);

  const nav: { id: View; label: string; icon: ReactNode }[] = [
    { id: "dictation", label: t("nav.dictation"), icon: <Mic size={18} /> },
    { id: "record", label: t("nav.record"), icon: <AudioLines size={18} /> },
    { id: "sessions", label: t("nav.sessions"), icon: <Library size={18} /> },
    { id: "settings", label: t("nav.settings"), icon: <SettingsIcon size={18} /> },
  ];

  const toastStack = (
    <div className={cx("pointer-events-none fixed z-50 flex flex-col gap-2", pip ? "inset-x-1.5 top-1.5" : "bottom-4 right-4 w-[min(24rem,calc(100vw-2rem))]")}>
      <AnimatePresence initial={false}>
      {toasts.map((t) => (
        <motion.div
          key={t.id}
          layout
          initial={{ opacity: 0, y: 24, scale: 0.95 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, x: 60, transition: { duration: 0.2 } }}
          transition={{ type: "spring", stiffness: 420, damping: 32 }}
          className={cx(
            "pointer-events-auto flex items-start gap-3 rounded-xl border px-4 py-3 text-sm shadow-2xl backdrop-blur",
            pip && "px-3 py-1.5 text-xs",
            t.kind === "error" ? "border-red-500/30 bg-red-950/90 text-red-100" : "border-emerald-500/30 bg-emerald-950/90 text-emerald-100",
          )}
        >
          {!pip && (t.kind === "error" ? <CircleAlert size={18} className="mt-0.5 shrink-0" /> : <CircleCheck size={18} className="mt-0.5 shrink-0" />)}
          <span className={cx("selectable flex-1 whitespace-pre-wrap", pip && "line-clamp-1")}>{t.text}</span>
          <button onClick={() => setToasts((x) => x.filter((y) => y.id !== t.id))} className="opacity-60 hover:opacity-100">
            <X size={pip ? 13 : 16} />
          </button>
        </motion.div>
      ))}
      </AnimatePresence>
    </div>
  );

  if (pip && settings) {
    return (
      <div className="h-full">
        <PipView
          settings={settings}
          status={status}
          setStatus={setStatus}
          jobs={jobs}
          toast={toast}
          onExit={() => togglePip(false)}
          onStopped={(id) => {
            setSelected(id);
            setView("sessions");
            refreshSessions();
          }}
        />
        {toastStack}
      </div>
    );
  }

  return (
    <div className={cx("relative flex h-full flex-col", status && "is-recording")}>
      <div className="ambient pointer-events-none absolute inset-0 -z-0" />
      <TitleBar status={status} theme={settings?.theme ?? "dark"} onTheme={(th) => settings && updateSettings({ ...settings, theme: th })} onPip={() => togglePip(true)} onClose={closeApp} />
      <div className="relative flex min-h-0 flex-1">
      <aside className="flex w-16 shrink-0 flex-col border-r border-line bg-panel/40 p-2 backdrop-blur-xl lg:w-56 lg:p-3">
        <nav className="mt-2 flex flex-col gap-1">
          {nav.map((n) => (
            <button
              key={n.id}
              onClick={() => setView(n.id)}
              title={n.label}
              className={cx(
                "relative isolate flex items-center justify-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition lg:justify-start",
                view === n.id ? "text-fg" : "text-muted hover:bg-panel-2/60 hover:text-zinc-200",
              )}
            >
              {view === n.id && (
                <motion.span
                  layoutId="nav-active"
                  transition={{ type: "spring", stiffness: 500, damping: 38 }}
                  className="absolute inset-0 -z-10 rounded-xl border border-line bg-panel-2"
                >
                  <span className="absolute left-0 top-1/2 h-5 w-[3px] -translate-y-1/2 rounded-full bg-gradient-to-b from-accent to-accent-2" />
                </motion.span>
              )}
              {n.icon}
              <span className="hidden lg:inline">{n.label}</span>
              {n.id === "record" && status && <span className="absolute right-2 top-2 h-2 w-2 animate-pulse rounded-full bg-red-500 lg:static lg:ml-auto" />}
              {n.id === "sessions" && interrupted.length > 0 && <span className="absolute right-2 top-2 h-2 w-2 rounded-full bg-amber-400 lg:static lg:ml-auto" />}
            </button>
          ))}
        </nav>
        <div className="mt-auto hidden space-y-2 px-2 pb-1 text-[11px] leading-relaxed text-muted lg:block">
          <VersionLine u={updater} />
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col">
        <UpdateBanner u={updater} recording={!!status} />
        <AnimatePresence>
        {interrupted.length > 0 && (
          <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} className="overflow-hidden">
          <div className="flex flex-wrap items-center gap-3 border-b border-amber-500/20 bg-amber-500/10 px-4 py-3 text-sm text-amber-200 sm:px-6">
            <LifeBuoy size={18} />
            <span className="flex-1" title={t("interrupted.hint")}>
              {t("interrupted.count", { n: interrupted.length })}
            </span>
            <Button
              variant="subtle"
              onClick={async () => {
                for (const s of interrupted) await api.recoverSession(s.id).catch((e) => toast(errMsg(e)));
                refreshSessions();
                setSelected(interrupted[0].id);
                setView("sessions");
              }}
            >
              {t("interrupted.recover")}
            </Button>
          </div>
          </motion.div>
        )}
        </AnimatePresence>
        <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={view}
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -6 }}
          transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
          className="min-h-0 flex-1 overflow-y-auto"
        >
          {settings && view === "record" && (
            <RecordView
              settings={settings}
              updateSettings={updateSettings}
              status={status}
              setStatus={setStatus}
              toast={toast}
              onStarted={() => settings.pip_on_record && togglePip(true)}
              banner={<LocalSetupPrompt engine={local} />}
              sessions={sessions}
              onOpenSession={(id) => {
                setSelected(id);
                setView("sessions");
              }}
              onStopped={(id) => {
                setSelected(id);
                setView("sessions");
                refreshSessions();
              }}
            />
          )}
          {settings && view === "sessions" && (
            <SessionsView
              settings={settings}
              updateSettings={updateSettings}
              sessions={sessions}
              selected={selected}
              setSelected={setSelected}
              refresh={refreshSessions}
              jobs={jobs}
              transcriptRev={transcriptRev}
              toast={toast}
              local={local}
            />
          )}
          {settings && view === "dictation" && <DictationView settings={settings} updateSettings={updateSettings} toast={toast} local={local} />}
          {settings && view === "settings" && <SettingsView settings={settings} updateSettings={updateSettings} toast={toast} engine={local} />}
        </motion.div>
        </AnimatePresence>
      </main>

      </div>
      {toastStack}
    </div>
  );
}
