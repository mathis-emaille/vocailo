import { ReactNode } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Check, Cpu, Download, Gauge, HardDrive, Loader2, Sparkles, Trash2, X, Zap } from "lucide-react";
import { DownloadProgress, fmtSize, LocalModel, Settings } from "../api";
import type { LocalEngine } from "../localEngine";
import { Badge, Button, Card, cx, ProgressBar, Toggle } from "./ui";
import { Info } from "./Tooltip";

function Progress({ p, onCancel, compact }: { p: DownloadProgress; onCancel: () => void; compact?: boolean }) {
  const pct = p.total > 1 ? p.received / p.total : 0;
  return (
    <div className={cx("flex items-center gap-3", compact ? "w-full" : "w-full sm:w-64")}>
      <div className="min-w-0 flex-1">
        <ProgressBar value={pct} />
        <div className="mt-1 text-[11px] tabular-nums text-muted">
          {p.total > 1 ? `${fmtSize(p.received / 1048576)} / ${fmtSize(p.total / 1048576)} · ${Math.round(pct * 100)} %` : "Démarrage..."}
        </div>
      </div>
      <button onClick={onCancel} title="Annuler" className="grid h-7 w-7 shrink-0 place-items-center rounded-lg text-muted hover:bg-panel-2 hover:text-zinc-100">
        <X size={14} />
      </button>
    </div>
  );
}

/** Résumé du matériel détecté et de ce qu'il permet. */
function HardwareLine({ engine }: { engine: LocalEngine }) {
  const hw = engine.status?.hardware;
  if (!hw) return null;
  const gpu = [...hw.gpus].sort((a, b) => Number(a.integrated) - Number(b.integrated) || b.vram_mb - a.vram_mb)[0];
  const gpuOn = hw.gpu_build && !!gpu;
  return (
    <div className="flex flex-wrap items-center gap-2 text-xs">
      <span className={cx("inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1", gpuOn ? "bg-emerald-500/10 text-emerald-300" : "bg-zinc-800 text-zinc-300")}>
        {gpuOn ? <Zap size={13} /> : <Cpu size={13} />}
        {gpu ? `${gpu.name}${gpu.integrated ? "" : ` · ${Math.round(gpu.vram_mb / 1024)} Go`}` : "Pas de GPU détecté"}
      </span>
      <span className="inline-flex items-center gap-1.5 rounded-lg bg-zinc-800 px-2.5 py-1 text-zinc-300">
        <Gauge size={13} /> {hw.threads} cœurs · {Math.round(hw.ram_mb / 1024)} Go RAM
      </span>
      {!!gpu && !hw.gpu_build && <span title="Cette version n'inclut pas l'accélération GPU : calcul sur le processeur"><Badge tone="amber">CPU uniquement</Badge></span>}
    </div>
  );
}

function ModelRow({ m, engine, selected, onSelect }: { m: LocalModel; engine: LocalEngine; selected: boolean; onSelect: () => void }) {
  const dl = engine.progress?.id === m.id ? engine.progress : null;
  const busy = !!engine.progress;
  const remove = async () => {
    if (await ask(`Supprimer le modèle « ${m.label} » (${fmtSize(m.size_mb)}) ? Il faudra le retélécharger pour l'utiliser.`, { title: "Supprimer", kind: "warning" })) {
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
            {m.recommended && <Badge tone="violet">recommandé</Badge>}
            {m.installed && <Badge tone="green"><Check size={11} /> installé</Badge>}
          </span>
          <span className="block text-xs text-muted">
            {m.description} · {fmtSize(m.size_mb)}
          </span>
        </span>
      </button>
      {dl ? (
        <Progress p={dl} onCancel={engine.cancel} />
      ) : m.installed ? (
        <Button variant="ghost" onClick={remove} title="Supprimer le modèle" className="px-2.5">
          <Trash2 size={15} />
        </Button>
      ) : (
        <Button variant="subtle" onClick={() => engine.download(m.id)} disabled={busy}>
          <Download size={15} /> Télécharger
        </Button>
      )}
    </div>
  );
}

/** Carte des Réglages : matériel, choix du modèle, téléchargements. */
export function LocalEngineCard({ engine, settings, updateSettings, children }: {
  engine: LocalEngine;
  settings: Settings;
  updateSettings: (s: Settings) => Promise<void> | void;
  children?: ReactNode;
}) {
  const st = engine.status;
  const rec = st?.models.find((m) => m.id === st.recommended);
  const auto = !st?.models.some((m) => m.id === settings.local_model);
  const hw = st?.hardware;
  const canGpu = !!hw && hw.gpu_build && hw.gpus.length > 0;

  return (
    <Card
      title={
        <>
          Transcription sur ce PC
          <Info>{"Privée, gratuite et hors ligne : l'audio ne quitte jamais votre ordinateur.\nLe modèle est choisi selon votre matériel et téléchargé une seule fois."}</Info>
        </>
      }
      icon={<Sparkles size={16} className="text-violet-300" />}
      actions={<Badge tone={engine.ready ? "green" : "amber"}>{engine.ready ? "prête" : "modèle à télécharger"}</Badge>}
    >
      <HardwareLine engine={engine} />

      {!st ? (
        <div className="mt-4 flex items-center gap-2 text-sm text-muted">
          <Loader2 size={15} className="animate-spin" /> Analyse du matériel...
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
              <span className="block text-sm font-medium">Automatique</span>
              <span className="block text-xs text-muted" title={st.reason}>
                {rec?.label}
              </span>
            </span>
          </button>
          {st.models.map((m) => (
            <ModelRow key={m.id} m={m} engine={engine} selected={!auto && settings.local_model === m.id} onSelect={() => updateSettings({ ...settings, local_model: m.id })} />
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
              Utiliser le GPU <Info>Bien plus rapide. À désactiver seulement en cas de problème de pilote.</Info>
            </div>
          </div>
          <Toggle checked={settings.local_use_gpu} onChange={(v) => updateSettings({ ...settings, local_use_gpu: v })} />
        </div>
      )}
      {children}
    </Card>
  );
}

/** Invitation compacte à télécharger le modèle (premier lancement). */
export function LocalSetupPrompt({ engine, action = "Télécharger", className }: { engine: LocalEngine; action?: string; className?: string }) {
  const m = engine.active;
  if (!engine.status || !m || engine.ready) return null;
  const dl = engine.progress?.id === m.id ? engine.progress : null;
  return (
    <div className={cx("flex flex-wrap items-center gap-3 rounded-xl border border-violet-500/25 bg-violet-500/10 px-4 py-3", className)}>
      <Download size={18} className="shrink-0 text-violet-300" />
      <div className="min-w-0 flex-1 text-sm">
        <div className="flex items-center gap-1.5 font-medium text-zinc-100">
          Modèle de transcription
          <Info>{`Téléchargement unique, ensuite tout fonctionne hors ligne.\nChoisi pour votre matériel : ${engine.status.reason}.`}</Info>
        </div>
        <div className="text-xs text-muted">
          {m.label} · {fmtSize(m.size_mb)}
        </div>
      </div>
      {dl ? (
        <Progress p={dl} onCancel={engine.cancel} compact />
      ) : (
        <Button variant="primary" onClick={() => engine.download(m.id)} disabled={!!engine.progress}>
          <Download size={15} /> {action}
        </Button>
      )}
    </div>
  );
}
