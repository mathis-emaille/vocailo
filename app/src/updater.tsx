import { useCallback, useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { check, Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { ArrowUpCircle, Loader2, RefreshCw, X } from "lucide-react";
import { errMsg } from "./api";
import { Button, ProgressBar } from "./components/ui";

const EVERY = 6 * 3600 * 1000;

export interface Updater {
  version: string;
  update: Update | null;
  checking: boolean;
  /** Progression du téléchargement (0..1), null hors téléchargement. */
  progress: number | null;
  check: (manual?: boolean) => Promise<void>;
  install: () => Promise<void>;
  dismiss: () => void;
}

/** Mises à jour automatiques depuis les releases GitHub (vérification au démarrage puis toutes les 6 h). */
export function useUpdater(toast: (t: string, kind?: "error" | "info") => void): Updater {
  const [version, setVersion] = useState("");
  const [update, setUpdate] = useState<Update | null>(null);
  const [checking, setChecking] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const dismissed = useRef<string | null>(null);

  const run = useCallback(
    async (manual = false) => {
      setChecking(true);
      try {
        const u = await check();
        if (u && (manual || u.version !== dismissed.current)) setUpdate(u);
        else if (manual) toast("Vocailo est à jour", "info");
      } catch (e) {
        if (manual) toast(`Vérification des mises à jour impossible : ${errMsg(e)}`);
        else console.warn("updater", e);
      } finally {
        setChecking(false);
      }
    },
    [toast],
  );

  useEffect(() => {
    getVersion().then(setVersion);
    if (import.meta.env.DEV) return;
    const first = setTimeout(() => run(), 5000);
    const t = setInterval(() => run(), EVERY);
    return () => {
      clearTimeout(first);
      clearInterval(t);
    };
  }, [run]);

  const install = async () => {
    if (!update) return;
    let total = 0;
    let got = 0;
    setProgress(0);
    try {
      await update.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        else if (ev.event === "Progress") {
          got += ev.data.chunkLength;
          setProgress(total ? got / total : 0);
        } else setProgress(1);
      });
      await relaunch();
    } catch (e) {
      setProgress(null);
      toast(`Mise à jour échouée : ${errMsg(e)}`);
    }
  };

  return {
    version,
    update,
    checking,
    progress,
    check: run,
    install,
    dismiss: () => {
      dismissed.current = update?.version ?? null;
      setUpdate(null);
    },
  };
}

/** Bandeau affiché quand une nouvelle version est disponible. */
export function UpdateBanner({ u, recording }: { u: Updater; recording: boolean }) {
  if (!u.update) return null;
  return (
    <div className="flex flex-wrap items-center gap-3 border-b border-violet-500/20 bg-violet-500/10 px-4 py-3 text-sm text-violet-100 sm:px-6">
      <ArrowUpCircle size={18} className="shrink-0" />
      <span className="flex-1">
        <span title={u.version ? `Version actuelle : ${u.version}` : undefined}>Version {u.update.version} disponible</span>
      </span>
      {u.progress !== null ? (
        <div className="w-40">
          <ProgressBar value={u.progress} />
        </div>
      ) : (
        <>
          <span title={recording ? "Disponible après l'enregistrement" : "L'application redémarre"}>
            <Button variant="primary" onClick={u.install} disabled={recording}>
              Mettre à jour
            </Button>
          </span>
          <button onClick={u.dismiss} title="Plus tard" className="opacity-60 hover:opacity-100">
            <X size={16} />
          </button>
        </>
      )}
    </div>
  );
}

/** Version et bouton de vérification manuelle (barre latérale). */
export function VersionLine({ u }: { u: Updater }) {
  return (
    <button
      onClick={() => u.check(true)}
      disabled={u.checking}
      title="Rechercher les mises à jour"
      className="flex items-center gap-1.5 text-[11px] text-muted hover:text-zinc-200"
    >
      {u.checking ? <Loader2 size={11} className="animate-spin" /> : <RefreshCw size={11} />}
      Version {u.version}
    </button>
  );
}
