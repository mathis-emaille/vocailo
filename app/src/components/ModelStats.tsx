import { useCallback, useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Gauge, Loader2, Timer, Trash2, Zap, Cpu, ChevronDown } from "lucide-react";
import { api, Bench, DictationEntry, errMsg, fmtDate, fmtDuration, LocalModel, ModelStats, RunStats, SessionMeta, Stages, stagesTotal } from "../api";
import { Badge, Button, cx } from "./ui";
import { Info } from "./Tooltip";
import { Select } from "./Select";
import { confirm } from "./Confirm";
import { locale, t, useT } from "../i18n";

/** Sessions et dictées récentes proposées comme source. */
const RECENT = 8;
const num = (n: number, digits = 1) => n.toLocaleString(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits });
/** Durée lisible : "850 ms", "2,4 s", "1 min 12 s". */
export function fmtMs(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  const s = ms / 1000;
  if (s < 60) return `${num(s, s < 10 ? 1 : 0)} s`;
  return `${Math.floor(s / 60)} min ${Math.round(s % 60)} s`;
}
const speedOf = (audio_s: number, st: Stages) => audio_s / Math.max(0.001, stagesTotal(st) / 1000);
const pct = (part: number, st: Stages) => Math.round((part / Math.max(1, stagesTotal(st))) * 100);

/** Statistiques et benchmark partagés par la carte du moteur local. */
export interface StatsState {
  stats: ModelStats[];
  /** Modèle dont le benchmark tourne. */
  running: string | null;
  error: string;
  /** `source` : "sample", "session:<id>" ou "dictation:<id>". */
  bench: (id: string, source: string) => Promise<void>;
  refresh: () => void;
}

export function useModelStats(onDone?: () => void): StatsState {
  const [stats, setStats] = useState<ModelStats[]>([]);
  const [running, setRunning] = useState<string | null>(null);
  const [error, setError] = useState("");
  const refresh = useCallback(() => void api.modelStats().then(setStats).catch(() => {}), []);
  useEffect(refresh, [refresh]);
  const bench = async (id: string, source: string) => {
    setError("");
    setRunning(id);
    try {
      await api.benchmarkModel(id, source);
    } catch (e) {
      setError(errMsg(e));
      throw e;
    } finally {
      setRunning(null);
      refresh();
      onDone?.();
    }
  };
  return { stats, running, error, bench, refresh };
}

/** Stats du modèle dans le mode courant (GPU ou CPU), sinon dans l'autre. */
function pick(stats: ModelStats[], model: string, gpu: boolean) {
  return stats.find((s) => s.model === model && s.gpu === gpu) ?? stats.find((s) => s.model === model);
}

/** Pastilles sous un modèle : chargement moyen, vitesse, mots/s. Détail au survol. */
export function ModelStatsLine({ st, model, gpu }: { st: StatsState; model: string; gpu: boolean }) {
  const t = useT();
  const s = pick(st.stats, model, gpu);
  if (!s) return null;
  const use = s.session ?? s.dictation;
  const bench = s.benches.find((b) => b.source === "sample") ?? s.benches[0];
  const speed = use ? use.speed : bench ? speedOf(bench.audio_s, bench.stages) : null;
  const wps = use ? use.words_per_s : bench ? bench.words / Math.max(0.001, stagesTotal(bench.stages) / 1000) : null;
  const detail = [
    s.load_ms != null && t("stats.load", { s: fmtMs(s.load_ms), n: s.loads }),
    s.session && t("stats.sessions", { n: s.session.runs, min: Math.round(s.session.audio_s / 60), x: num(s.session.speed), w: num(s.session.words_per_s) }),
    s.dictation && t("stats.dictation", { n: s.dictation.runs, x: num(s.dictation.speed), s: fmtMs(s.dictation.latency_ms ?? 0) }),
    use && t("stats.stages", { d: pct(use.stages.decode_ms, use.stages), r: pct(use.stages.regions_ms, use.stages), w: pct(use.stages.whisper_ms, use.stages) }),
    t("stats.excluded"),
  ]
    .filter(Boolean)
    .join("\n");
  return (
    <span className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] tabular-nums text-muted" title={detail}>
      <Badge tone={s.gpu ? "green" : "zinc"}>{s.gpu ? <Zap size={10} /> : <Cpu size={10} />}{s.gpu ? "GPU" : "CPU"}</Badge>
      {s.load_ms != null && <span className="inline-flex items-center gap-1"><Timer size={11} />{fmtMs(s.load_ms)}</span>}
      {speed != null && <span className="inline-flex items-center gap-1"><Gauge size={11} />{t("stats.speed", { x: num(speed) })}</span>}
      {wps != null && <span>{t("stats.wps", { n: num(wps) })}</span>}
    </span>
  );
}

/** Bouton de benchmark d'un modèle installé (extrait de référence). */
export function BenchButton({ st, model }: { st: StatsState; model: string }) {
  const t = useT();
  const busy = !!st.running;
  const mine = st.running === model;
  return (
    <span title={busy && !mine ? t("stats.benchBusy") : undefined}>
      <Button variant="ghost" className="px-2.5" disabled={busy} onClick={() => st.bench(model, "sample").catch(() => {})} title={busy ? undefined : t("stats.benchHint")}>
        {mine ? <Loader2 size={15} className="animate-spin" /> : <Gauge size={15} />}
      </Button>
    </span>
  );
}

const STAGES = [
  { k: "decode_ms", c: "bg-sky-400", l: "stats.stageDecode", h: "stats.stageDecodeHint" },
  { k: "regions_ms", c: "bg-amber-400", l: "stats.stageRegions", h: "stats.stageRegionsHint" },
  { k: "whisper_ms", c: "bg-accent", l: "stats.stageWhisper", h: "stats.stageWhisperHint" },
] as const;

/** Légende des couleurs de `StageBar`. */
function StageLegend() {
  const t = useT();
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 px-2 text-[11px] text-muted">
      {STAGES.map((p) => (
        <span key={p.k} className="inline-flex items-center gap-1.5" title={t(p.h)}>
          <span className={cx("h-2 w-2 rounded-full", p.c)} />
          {t(p.l)}
        </span>
      ))}
    </div>
  );
}

/** Barre empilée du temps par étape. */
function StageBar({ s }: { s: Stages }) {
  const parts = STAGES.map((p) => ({ v: s[p.k], c: p.c, l: t(p.l) }));
  const total = Math.max(1, stagesTotal(s));
  return (
    <div className="flex h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
      {parts.map((p) => p.v > 0 && <div key={p.l} className={p.c} style={{ width: `${(p.v / total) * 100}%` }} title={`${p.l} · ${fmtMs(p.v)}`} />)}
    </div>
  );
}

/** Comparatif : benchmark de tous les modèles installés sur le même audio. */
export function BenchCompare({ st, models, gpu }: { st: StatsState; models: LocalModel[]; gpu: boolean }) {
  const t = useT();
  const [source, setSource] = useState<string>("sample");
  const [sessions, setSessions] = useState<SessionMeta[]>([]);
  const [dictations, setDictations] = useState<DictationEntry[]>([]);
  const [open, setOpen] = useState<string | null>(null);
  const [all, setAll] = useState(false);
  useEffect(() => {
    api.listSessions().then((l) => setSessions(l.filter((s) => s.status === "ready" && s.tracks.some((tr) => tr.mp3)).slice(0, RECENT))).catch(() => {});
    api.dictationList().then((l) => setDictations(l.filter((d) => d.status === "done" && d.text.trim()).slice(0, RECENT))).catch(() => {});
  }, []);
  const installed = models.filter((m) => m.installed);
  const rows: { m: LocalModel; b: Bench | undefined }[] = installed.map((m) => ({
    m,
    b: (pick(st.stats, m.id, gpu)?.benches ?? []).find((b) => b.source === source),
  }));
  const best = Math.max(0, ...rows.map((r) => (r.b ? speedOf(r.b.audio_s, r.b.stages) : 0)));

  const runAll = async () => {
    setAll(true);
    try {
      for (const m of installed) await st.bench(m.id, source);
    } catch {
      /* erreur affichée sous le tableau */
    }
    setAll(false);
  };
  const clear = async () => {
    if (await confirm({ title: t("stats.clearTitle"), message: t("stats.clearMessage"), confirm: t("stats.clearConfirm"), danger: true })) {
      await api.clearStats();
      st.refresh();
    }
  };

  return (
    <div className="mt-2 rounded-xl border border-line bg-bg px-4 py-3">
      <div className="flex flex-wrap items-center gap-2">
        <div className="flex items-center gap-1.5 text-sm font-medium">
          <Gauge size={15} className="text-muted" /> {t("stats.compare")} <Info>{t("stats.compareInfo")}</Info>
        </div>
        <div className="ml-auto flex items-center gap-2">
          <Select
            value={source}
            onChange={setSource}
            disabled={!!st.running}
            className="w-56"
            options={[
              { value: "sample", label: t("stats.sample"), hint: t("stats.sampleHint"), group: t("stats.groupSample") },
              ...sessions.map((s) => ({ value: `session:${s.id}`, label: s.title, hint: `${fmtDate(s.created_at)} · ${t("stats.sessionHint")}`, group: t("stats.groupSessions") })),
              ...dictations.map((d) => ({ value: `dictation:${d.id}`, label: d.text, hint: `${fmtDate(d.created_at)} · ${fmtDuration(d.duration_s)}`, group: t("stats.groupDictations") })),
            ]}
          />
          <span title={!installed.length ? t("stats.emptyHint") : undefined}>
            <Button variant="subtle" disabled={!!st.running || !installed.length} onClick={runAll}>
              {all ? <Loader2 size={15} className="animate-spin" /> : <Gauge size={15} />} {t("stats.compareAll")}
            </Button>
          </span>
          <Button variant="ghost" className="px-2.5" onClick={clear} title={t("stats.clear")} disabled={!!st.running}>
            <Trash2 size={15} />
          </Button>
        </div>
      </div>

      {rows.some((r) => r.b) || st.running ? (
        <div className="mt-3 space-y-1">
          <div className="grid grid-cols-[1fr_5rem_6rem_4.5rem_1.25rem] gap-2 px-2 text-[11px] text-muted">
            <span>{t("stats.model")}</span>
            <span className="text-right">{t("stats.loadCol")}</span>
            <span className="text-right">{t("stats.speedCol")}</span>
            <span className="text-right">{t("stats.wpsCol")}</span>
            <span />
          </div>
          <StageLegend />
          {rows.map(({ m, b }) => {
            const speed = b ? speedOf(b.audio_s, b.stages) : 0;
            const expanded = open === m.id && !!b;
            return (
              <motion.div layout key={m.id} className="rounded-lg border border-line/60 bg-panel/40">
                <button
                  className="grid w-full grid-cols-[1fr_5rem_6rem_4.5rem_1.25rem] items-center gap-2 px-2 py-1.5 text-left text-xs tabular-nums"
                  onClick={() => setOpen(expanded ? null : m.id)}
                  disabled={!b}
                >
                  <span className="flex min-w-0 items-center gap-1.5 truncate font-medium">
                    {st.running === m.id && <Loader2 size={12} className="shrink-0 animate-spin text-accent" />}
                    {m.label}
                    {b && <Badge tone={b.gpu ? "green" : "zinc"}>{b.gpu ? "GPU" : "CPU"}</Badge>}
                  </span>
                  <span className="text-right">{b ? fmtMs(b.load_ms) : "·"}</span>
                  <span className={cx("text-right", b && speed === best && "font-semibold text-emerald-300")}>{b ? `${num(speed)}x` : "·"}</span>
                  <span className="text-right">{b ? num(b.words / Math.max(0.001, stagesTotal(b.stages) / 1000)) : "·"}</span>
                  {b ? <ChevronDown size={13} className={cx("text-muted transition", expanded && "rotate-180")} /> : <span />}
                </button>
                {b && (
                  <div className="px-2 pb-1.5">
                    <StageBar s={b.stages} />
                  </div>
                )}
                <AnimatePresence initial={false}>
                  {expanded && b && (
                    <motion.div
                      initial={{ height: 0, opacity: 0 }}
                      animate={{ height: "auto", opacity: 1 }}
                      exit={{ height: 0, opacity: 0 }}
                      transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
                      className="overflow-hidden"
                    >
                      <div className="selectable border-t border-line/60 px-2 py-2 text-xs leading-relaxed text-zinc-300">
                        <div className="mb-1 text-[11px] text-muted">{t("stats.text")} · {fmtMs(stagesTotal(b.stages))}{b.warmup_ms > 0 && <span title={t("stats.warmupHint")}> · {t("stats.warmup", { s: fmtMs(b.warmup_ms) })}</span>}</div>
                        {b.text || "·"}
                      </div>
                    </motion.div>
                  )}
                </AnimatePresence>
              </motion.div>
            );
          })}
        </div>
      ) : (
        <div className="mt-2 text-xs text-muted" title={t("stats.emptyHint")}>{t("stats.empty")}</div>
      )}
      {st.error && <div className="mt-2 text-xs text-red-300">{st.error}</div>}
    </div>
  );
}

/** Ligne de mesures d'une transcription de session. */
export function RunStatsLine({ s }: { s: RunStats }) {
  const t = useT();
  const local = s.stages;
  return (
    <div className="mt-2 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted" title={t("stats.runHint")}>
      <Timer size={14} className="text-violet-300" />
      <span>{t("stats.run", { time: fmtMs(s.elapsed_ms), audio: fmtMs(s.audio_s * 1000) })}</span>
      {local && (
        <span title={t("stats.stages", { d: pct(local.decode_ms, local), r: pct(local.regions_ms, local), w: pct(local.whisper_ms, local) })}>
          · {t("stats.runLocal", { x: num(speedOf(s.audio_s, local)), load: s.load_ms != null ? fmtMs(s.load_ms) : "0 ms" })}
        </span>
      )}
      {s.gpu != null && <Badge tone={s.gpu ? "green" : "zinc"}>{s.gpu ? "GPU" : "CPU"}</Badge>}
    </div>
  );
}
