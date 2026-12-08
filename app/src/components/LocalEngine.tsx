import { ReactNode, useEffect, useState } from "react";
import { confirm } from "./Confirm";
import { Check, Cpu, MemoryStick, Download, Gauge, HardDrive, Loader2, Sparkles, Trash2, X, Zap } from "lucide-react";
import { api, DownloadProgress, EngineInfo, errMsg, fmtSize, LocalModel, Settings } from "../api";
import type { LocalEngine } from "../localEngine";
import { Badge, Button, Card, cx, ProgressBar, Toggle } from "./ui";
import { Info } from "./Tooltip";
import { locale, useT } from "../i18n";
import { BenchButton, BenchCompare, ModelStatsLine, StatsState, useModelStats } from "./ModelStats";

function Progress({ p, onCancel, compact }: { p: DownloadProgress; onCancel: () => void; compact?: boolean }) {
  const t = useT();
  const pct = p.total > 1 ? p.received / p.total : 0;
  return (
    <div className={cx("flex items-center gap-3", compact ? "w-full" : "w-full sm:w-64")}>
      <div className="min-w-0 flex-1">
        <ProgressBar value={pct} />
        <div className="mt-1 text-[11px] tabular-nums text-muted">
          {p.total > 1 ? `${fmtSize(p.received / 1048576)} / ${fmtSize(p.total / 1048576)} · ${new Intl.NumberFormat(locale(), { style: "percent" }).format(pct)}` : t("engines.starting")}
        </div>
      </div>
      <button onClick={onCancel} title={t("engines.cancel")} className="grid h-7 w-7 shrink-0 place-items-center rounded-lg text-muted hover:bg-panel-2 hover:text-fg">
        <X size={14} />
      </button>
    </div>
  );
}

/** Résumé du matériel détecté et de ce qu'il permet. */
function HardwareLine({ engine }: { engine: LocalEngine }) {
  const t = useT();
  const hw = engine.status?.hardware;
  if (!hw) return null;
  const gpu = [...hw.gpus].sort((a, b) => Number(a.integrated) - Number(b.integrated) || b.vram_mb - a.vram_mb)[0];
  const gpuOn = hw.gpu_build && !!gpu;
  return (
    <div className="flex flex-wrap items-center gap-2 text-xs">
      <span className={cx("inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1", gpuOn ? "bg-emerald-500/10 text-emerald-300" : "bg-zinc-800 text-zinc-300")}>
        {gpuOn ? <Zap size={13} /> : <Cpu size={13} />}
        {gpu ? `${gpu.name}${gpu.integrated ? "" : ` · ${fmtSize(gpu.vram_mb)}`}` : t("engines.noGpu")}
      </span>
      <span className="inline-flex items-center gap-1.5 rounded-lg bg-zinc-800 px-2.5 py-1 text-zinc-300">
        <Gauge size={13} /> {t("engines.cores", { n: hw.threads, ram: fmtSize(hw.ram_mb) })}
      </span>
      {!!gpu && !hw.gpu_build && <span title={t("engines.cpuOnlyHint")}><Badge tone="amber">{t("engines.cpuOnly")}</Badge></span>}
    </div>
  );
}

function ModelRow({ m, engine, selected, onSelect, st, gpu }: { m: LocalModel; engine: LocalEngine; selected: boolean; onSelect: () => void; st: StatsState; gpu: boolean }) {
  const t = useT();
  const dl = engine.progress?.id === m.id ? engine.progress : null;
  const busy = !!engine.progress;
  const remove = async () => {
    if (await confirm({ title: t("engines.deleteTitle", { name: m.label }), message: t("engines.deleteMessage", { size: fmtSize(m.size_mb) }), confirm: t("engines.delete"), danger: true })) {
      await engine.remove(m.id);
    }
  };
  return (
    <div
      className={cx(
        "flex flex-wrap items-center gap-3 rounded-xl border px-3 py-2.5 transition sm:flex-nowrap",
        selected ? "border-accent/60 bg-accent/5" : "border-line bg-bg hover:border-zinc-600",
      )}
    >
      <button onClick={onSelect} className="flex min-w-0 flex-1 items-center gap-3 text-left">
        <span className={cx("grid h-4 w-4 shrink-0 place-items-center rounded-full border", selected ? "border-accent bg-accent" : "border-zinc-600")}>
          {selected && <span className="h-1.5 w-1.5 rounded-full bg-white" />}
        </span>
        <span className="min-w-0">
          <span className="flex flex-wrap items-center gap-1.5 text-sm font-medium">
            {m.label}
            {m.recommended && <Badge tone="violet">{t("engines.recommended")}</Badge>}
            {m.installed && <Badge tone="green"><Check size={11} /> {t("engines.installed")}</Badge>}
          </span>
          <span className="block text-xs text-muted">
            {m.description} · {fmtSize(m.size_mb)}
          </span>
          {m.installed && <ModelStatsLine st={st} model={m.id} gpu={gpu} />}
        </span>
      </button>
      {dl ? (
        <Progress p={dl} onCancel={engine.cancel} />
      ) : m.installed ? (
        <div className="flex items-center gap-1">
          <BenchButton st={st} model={m.id} />
          <Button variant="ghost" onClick={remove} title={t("engines.deleteModel")} className="px-2.5" disabled={st.running === m.id}>
            <Trash2 size={15} />
          </Button>
        </div>
      ) : (
        <Button variant="subtle" onClick={() => engine.download(m.id)} disabled={busy}>
          <Download size={15} /> {t("engines.download")}
        </Button>
      )}
    </div>
  );
}

/** Carte des Réglages : matériel, choix du modèle, téléchargements. */
export function LocalEngineCard({ engine, settings, updateSettings, children }: {
  engine: LocalEngine;
  settings: Settings;
  updateSettings: (s: Settings) => Promise<unknown> | void;
  children?: ReactNode;
}) {
  const t = useT();
  const st = engine.status;
  const rec = st?.models.find((m) => m.id === st.recommended);
  const auto = !st?.models.some((m) => m.id === settings.local_model);
  const hw = st?.hardware;
  const canGpu = !!hw && hw.gpu_build && hw.gpus.length > 0;
  const stats = useModelStats();
  const gpu = canGpu && settings.local_use_gpu;

  return (
    <Card
      title={
        <>
          {t("engines.localTitle")}
          <Info>{t("engines.localInfo")}</Info>
        </>
      }
      icon={<Sparkles size={16} className="text-violet-300" />}
      actions={<Badge tone={engine.ready ? "green" : "amber"}>{engine.ready ? t("engines.ready") : t("engines.needsModel")}</Badge>}
    >
      <HardwareLine engine={engine} />

      {!st ? (
        <div className="mt-4 flex items-center gap-2 text-sm text-muted">
          <Loader2 size={15} className="animate-spin" /> {t("engines.analyzing")}
        </div>
      ) : (
        <div className="mt-4 space-y-2">
          <button
            onClick={() => updateSettings({ ...settings, local_model: "auto" })}
            className={cx(
              "flex w-full items-center gap-3 rounded-xl border px-3 py-2.5 text-left transition",
              auto ? "border-accent/60 bg-accent/5" : "border-line bg-bg hover:border-zinc-600",
            )}
          >
            <span className={cx("grid h-4 w-4 shrink-0 place-items-center rounded-full border", auto ? "border-accent bg-accent" : "border-zinc-600")}>
              {auto && <span className="h-1.5 w-1.5 rounded-full bg-white" />}
            </span>
            <span className="min-w-0">
              <span className="block text-sm font-medium">{t("engines.auto")}</span>
              <span className="block text-xs text-muted" title={st.reason}>
                {rec?.label}
              </span>
            </span>
          </button>
          {st.models.map((m) => (
            <ModelRow key={m.id} m={m} engine={engine} selected={!auto && settings.local_model === m.id} onSelect={() => updateSettings({ ...settings, local_model: m.id })} st={stats} gpu={gpu} />
          ))}
          <div className="flex items-center gap-1.5 pt-1 text-[11px] text-muted">
            <HardDrive size={12} /> <span className="selectable truncate">{st.models_dir}</span>
          </div>
        </div>
      )}

      {canGpu && (
        <div className="mt-4 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div>
            <div className="flex items-center gap-1.5 text-sm font-medium">
              {t("engines.useGpu")} <Info>{t("engines.useGpuHint")}</Info>
            </div>
          </div>
          <Toggle checked={settings.local_use_gpu} onChange={(v) => updateSettings({ ...settings, local_use_gpu: v })} />
        </div>
      )}
      <ModelMemory />
      {st && <BenchCompare st={stats} models={st.models} gpu={gpu} />}
      {children}
    </Card>
  );
}

/** Modèle en mémoire, VRAM occupée par l'app, libération manuelle. */
function ModelMemory() {
  const t = useT();
  const [info, setInfo] = useState<EngineInfo | null>(null);
  const [error, setError] = useState("");
  const refresh = () => api.engineInfo().then(setInfo).catch(() => {});
  useEffect(() => {
    refresh();
    const id = setInterval(refresh, 2000);
    return () => clearInterval(id);
  }, []);
  if (!info) return null;

  const unload = async () => {
    setError("");
    try {
      await api.unloadModel();
    } catch (e) {
      setError(errMsg(e));
    }
    refresh();
  };
  const v = info.vram;
  const min = info.expires_in != null ? Math.max(1, Math.ceil(info.expires_in / 60)) : null;
  const state = !info.model ? (
    <Badge>{t("engines.mem.empty")}</Badge>
  ) : info.in_use ? (
    <Badge tone="violet">{t("engines.mem.inUse")}</Badge>
  ) : (
    <Badge tone="green">{min != null ? t("engines.mem.expires", { n: min }) : t("engines.mem.loaded")}</Badge>
  );
  const blocked = !info.model ? t("engines.mem.nothing") : info.in_use ? t("engines.mem.busy") : "";

  return (
    <div className="mt-2 rounded-xl border border-line bg-bg px-4 py-3">
      <div className="flex items-center justify-between gap-4">
        <div className="flex min-w-0 flex-wrap items-center gap-2 text-sm font-medium">
          <MemoryStick size={15} className="text-muted" />
          {t("engines.mem.title")} <Info>{t("engines.mem.hint")}</Info>
          {state}
        </div>
        <span title={blocked}>
          <Button variant="ghost" className="px-2.5 py-1 text-xs" disabled={!!blocked} onClick={unload} title={blocked ? undefined : t("engines.mem.unloadHint")}>
            {t("engines.mem.unload")}
          </Button>
        </span>
      </div>
      {info.model && (
        <div className="mt-2 flex flex-wrap items-center gap-2 text-xs text-muted">
          <span className="text-zinc-200">{info.model}</span>
          <Badge tone={info.gpu ? "green" : "zinc"}>{info.gpu ? "GPU" : "CPU"}</Badge>
          <span title={t("engines.mem.weightsHint")}>{t("engines.mem.weights", { size: fmtSize(info.model_mb) })}</span>
        </div>
      )}
      {v && v.total_mb > 0 && (
        <div className="mt-2.5" title={v.gpu}>
          <div className="relative h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
            <div className="h-full rounded-full bg-gradient-to-r from-accent to-accent-2 transition-all" style={{ width: `${Math.min(100, (v.app_mb / v.total_mb) * 100)}%` }} />
          </div>
          <div className="mt-1 flex justify-between text-[11px] tabular-nums text-muted">
            <span>{t("engines.mem.app", { size: fmtSize(v.app_mb) })}</span>
            <span>{t("engines.mem.total", { size: fmtSize(v.total_mb) })}</span>
          </div>
        </div>
      )}
      {error && <div className="mt-2 text-xs text-red-300">{error}</div>}
    </div>
  );
}

/** Invitation compacte à télécharger le modèle (premier lancement). */
export function LocalSetupPrompt({ engine, action, className }: { engine: LocalEngine; action?: string; className?: string }) {
  const t = useT();
  const m = engine.active;
  if (!engine.status || !m || engine.ready) return null;
  const dl = engine.progress?.id === m.id ? engine.progress : null;
  return (
    <div className={cx("flex flex-wrap items-center gap-3 rounded-xl border border-violet-500/25 bg-violet-500/10 px-4 py-3", className)}>
      <Download size={18} className="shrink-0 text-violet-300" />
      <div className="min-w-0 flex-1 text-sm">
        <div className="flex items-center gap-1.5 font-medium text-fg">
          {t("engines.setupTitle")}
          <Info>{t("engines.setupInfo", { reason: engine.status.reason })}</Info>
        </div>
        <div className="text-xs text-muted">
          {m.label} · {fmtSize(m.size_mb)}
        </div>
      </div>
      {dl ? (
        <Progress p={dl} onCancel={engine.cancel} compact />
      ) : (
        <Button variant="primary" onClick={() => engine.download(m.id)} disabled={!!engine.progress}>
          <Download size={15} /> {action ?? t("engines.download")}
        </Button>
      )}
    </div>
  );
}
