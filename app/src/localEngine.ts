import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, DownloadProgress, errMsg, LocalModel, LocalStatus } from "./api";
import { t } from "./i18n";

export interface LocalEngine {
  status: LocalStatus | null;
  /** Modèle effectivement utilisé (choix ou recommandation). */
  active: LocalModel | null;
  ready: boolean;
  progress: DownloadProgress | null;
  refresh: () => void;
  download: (id: string) => Promise<void>;
  cancel: () => void;
  remove: (id: string) => Promise<void>;
}

/** État du moteur de transcription embarqué, partagé par toute l'application. */
export function useLocalEngine(toast: (t: string, kind?: "error" | "info") => void): LocalEngine {
  const [status, setStatus] = useState<LocalStatus | null>(null);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);

  const refresh = useCallback(() => {
    api.localStatus().then(setStatus).catch((e) => toast(errMsg(e)));
  }, [toast]);

  useEffect(() => {
    refresh();
    const sub = listen<DownloadProgress & { done?: boolean; error?: string }>("model-download", (e) => {
      const p = e.payload;
      if (p.done || p.error) {
        setProgress(null);
        refresh();
        // Le backend signale l'annulation par le code stable "cancelled".
        const cancelled = p.error === "cancelled";
        if (p.error) toast(cancelled ? t("engines.downloadCancelled") : t("engines.downloadFailed", { error: p.error }), cancelled ? "info" : "error");
        else toast(t("engines.modelReady"), "info");
      } else {
        setProgress({ id: p.id, received: p.received, total: p.total });
      }
    });
    return () => {
      sub.then((un) => un());
    };
  }, [refresh, toast]);

  const download = useCallback(
    async (id: string) => {
      try {
        await api.downloadModel(id);
        setProgress({ id, received: 0, total: 1 });
        refresh();
      } catch (e) {
        toast(errMsg(e));
      }
    },
    [refresh, toast],
  );

  const remove = useCallback(
    async (id: string) => {
      try {
        await api.deleteModel(id);
        refresh();
      } catch (e) {
        toast(errMsg(e));
      }
    },
    [refresh, toast],
  );

  const active = status?.models.find((m) => m.id === status.active) ?? null;
  return {
    status,
    active,
    ready: !!active?.installed,
    progress: progress ?? (status?.downloading ? { id: status.downloading, received: 0, total: 1 } : null),
    refresh,
    download,
    cancel: () => api.cancelDownload(),
    remove,
  };
}
