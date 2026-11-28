import { ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask } from "@tauri-apps/plugin-dialog";
import TitleBar from "./components/TitleBar";
import PipView from "./views/PipView";
import { enterPip, exitPip } from "./windowing";
import { AudioLines, Library, Settings as SettingsIcon, LifeBuoy, X, CircleAlert, CircleCheck } from "lucide-react";
import { api, errMsg, RecordStatus, SessionMeta, Settings } from "./api";
import { Button, cx } from "./components/ui";
import RecordView from "./views/RecordView";
import SessionsView from "./views/SessionsView";
import SettingsView from "./views/SettingsView";
import { useLocalEngine } from "./localEngine";
import { LocalSetupPrompt } from "./components/LocalEngine";
import { hideSplash } from "./splash";
import { UpdateBanner, useUpdater, VersionLine } from "./updater";

type View = "record" | "sessions" | "settings";

export interface Toast {
  id: number;
  kind: "error" | "info";
  text: string;
}

export interface Jobs {
  finalize: Record<string, number>;
  transcribe: Record<string, { progress: number; stage: string }>;
}

export default function App() {
  const [view, setView] = useState<View>("record");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [sessions, setSessions] = useState<SessionMeta[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [status, setStatus] = useState<RecordStatus | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [jobs, setJobs] = useState<Jobs>({ finalize: {}, transcribe: {} });
  const [transcriptRev, setTranscriptRev] = useState(0);
  const toastId = useRef(0);

  const toast = useCallback((text: string, kind: Toast["kind"] = "error") => {
    const id = ++toastId.current;
    setToasts((t) => [...t, { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "error" ? 9000 : 4000);
  }, []);

  const local = useLocalEngine(toast);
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
      .then(setSettings)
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
        toast("Transcription terminée", "info");
      }),
      listen<{ id: string; error: string }>("transcribe-error", (e) => {
        setJobs((j) => {
          const t = { ...j.transcribe };
          delete t[e.payload.id];
          return { ...j, transcribe: t };
        });
        toast(`Transcription échouée : ${e.payload.error}`);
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
      const ok = await ask("Un enregistrement est en cours. L'arrêter, l'enregistrer et quitter ?", { title: "Quitter", kind: "warning" });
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

  const updateSettings = async (s: Settings) => {
    setSettings(s);
    try {
      await api.saveSettings(s);
    } catch (e) {
      toast(errMsg(e));
    }
  };

  const interrupted = sessions.filter((s) => s.interrupted);

  const nav: { id: View; label: string; icon: ReactNode }[] = [
    { id: "record", label: "Enregistrer", icon: <AudioLines size={18} /> },
    { id: "sessions", label: "Sessions", icon: <Library size={18} /> },
    { id: "settings", label: "Réglages", icon: <SettingsIcon size={18} /> },
  ];

  const toastStack = (
    <div className={cx("pointer-events-none fixed z-50 flex flex-col gap-2", pip ? "inset-x-2 top-2" : "bottom-4 right-4 w-[min(24rem,calc(100vw-2rem))]")}>
      {toasts.map((t) => (
        <div
          key={t.id}
          className={cx(
            "pointer-events-auto flex items-start gap-3 rounded-xl border px-4 py-3 text-sm shadow-2xl backdrop-blur",
            pip && "px-3 py-1.5 text-xs",
            t.kind === "error" ? "border-red-500/30 bg-red-950/90 text-red-100" : "border-emerald-500/30 bg-emerald-950/90 text-emerald-100",
          )}
        >
          {!pip && (t.kind === "error" ? <CircleAlert size={18} className="mt-0.5 shrink-0" /> : <CircleCheck size={18} className="mt-0.5 shrink-0" />)}
          <span className={cx("selectable flex-1 whitespace-pre-wrap", pip && "line-clamp-2")}>{t.text}</span>
          <button onClick={() => setToasts((x) => x.filter((y) => y.id !== t.id))} className="opacity-60 hover:opacity-100">
            <X size={pip ? 13 : 16} />
          </button>
        </div>
      ))}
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
    <div className="flex h-full flex-col">
      <TitleBar status={status} onPip={() => togglePip(true)} onClose={closeApp} />
      <div className="flex min-h-0 flex-1">
      <aside className="flex w-16 shrink-0 flex-col border-r border-line bg-panel/60 p-2 lg:w-56 lg:p-3">
        <nav className="mt-2 flex flex-col gap-1">
          {nav.map((n) => (
            <button
              key={n.id}
              onClick={() => setView(n.id)}
              title={n.label}
              className={cx(
                "relative flex items-center justify-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition lg:justify-start",
                view === n.id ? "bg-panel-2 text-white shadow-inner" : "text-muted hover:bg-panel-2/60 hover:text-zinc-200",
              )}
            >
              {n.icon}
              <span className="hidden lg:inline">{n.label}</span>
              {n.id === "record" && status && <span className="absolute right-2 top-2 h-2 w-2 animate-pulse rounded-full bg-red-500 lg:static lg:ml-auto" />}
              {n.id === "sessions" && interrupted.length > 0 && <span className="absolute right-2 top-2 h-2 w-2 rounded-full bg-amber-400 lg:static lg:ml-auto" />}
            </button>
          ))}
        </nav>
        <div className="mt-auto hidden space-y-2 px-2 pb-1 text-[11px] leading-relaxed text-muted lg:block">
          <div>Pensez à prévenir vos interlocuteurs avant d'enregistrer.</div>
          <VersionLine u={updater} />
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col">
        <UpdateBanner u={updater} recording={!!status} />
        {interrupted.length > 0 && (
          <div className="flex flex-wrap items-center gap-3 border-b border-amber-500/20 bg-amber-500/10 px-4 py-3 text-sm text-amber-200 sm:px-6">
            <LifeBuoy size={18} />
            <span className="flex-1">
              {interrupted.length === 1 ? "Un enregistrement a été interrompu" : `${interrupted.length} enregistrements ont été interrompus`}{" "}
              (fermeture inattendue). L'audio déjà capturé peut être récupéré.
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
              Récupérer
            </Button>
          </div>
        )}
        <div className="min-h-0 flex-1 overflow-y-auto">
          {settings && view === "record" && (
            <RecordView
              settings={settings}
              updateSettings={updateSettings}
              status={status}
              setStatus={setStatus}
              toast={toast}
              onStarted={() => settings.pip_on_record && togglePip(true)}
              banner={<LocalSetupPrompt engine={local} />}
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
          {settings && view === "settings" && <SettingsView settings={settings} updateSettings={updateSettings} toast={toast} engine={local} />}
        </div>
      </main>

      </div>
      {toastStack}
    </div>
  );
}
