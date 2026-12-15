import { KeyboardEvent, ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "motion/react";
import { Check, ClipboardCheck, VolumeX, MicOff, Copy, Cpu, Layers, Hand, Keyboard, Loader2, Mic, MousePointerClick, RotateCcw, Search, SlidersHorizontal, Square, Timer, Trash2, TriangleAlert } from "lucide-react";
import { api, AudioApp, availableEngines, DictationEntry, DictationEvent, EngineId, errMsg, InputDevice, fmtDuration, fmtSize, isCloud, Settings } from "../api";
import { AppIcon, EngineLogo } from "../components/Icons";
import type { LocalEngine } from "../localEngine";
import { Badge, cx, HERO, Input, PAGE, Panel, Toggle } from "../components/ui";
import { Select } from "../components/Select";
import { Info } from "../components/Tooltip";
import { useContextMenu } from "../components/ContextMenu";
import { confirm } from "../components/Confirm";
import { locale, t as tr, useT } from "../i18n";

interface Props {
  settings: Settings;
  updateSettings: (s: Settings) => Promise<unknown> | void;
  toast: (t: string, kind?: "error" | "info") => void;
  local: LocalEngine;
}

const RETENTION: { min: number; key: "ret.15m" | "ret.1h" | "ret.1d" | "ret.3d" | "ret.7d" | "ret.30d" | "dict.never" }[] = [
  { min: 15, key: "ret.15m" },
  { min: 60, key: "ret.1h" },
  { min: 1440, key: "ret.1d" },
  { min: 4320, key: "ret.3d" },
  { min: 10080, key: "ret.7d" },
  { min: 43200, key: "ret.30d" },
  { min: 0, key: "dict.never" },
];

const MODS = ["Control", "Shift", "Alt", "Meta"];

/** `KeyboardEvent.code` to the key name the backend (`global-hotkey`) understands. */
function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (/^F\d{1,2}$/.test(code)) return code;
  if (/^Numpad\d$/.test(code)) return code;
  const ok = ["Space", "Enter", "Tab", "Backquote", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Comma", "Period", "Slash", "Insert", "Home", "End", "PageUp", "PageDown", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Pause", "ScrollLock", "CapsLock"];
  return ok.includes(code) ? code : null;
}

function prettyParts(sc: string): string[] {
  const de = locale().startsWith("de");
  const fr = locale().startsWith("fr");
  return sc
    .split("+")
    .filter(Boolean)
    .map((p) => {
      const u = p.toUpperCase();
      if (u === "CTRL" || u === "CONTROL") return de ? "Strg" : "Ctrl";
      if (u === "SHIFT") return fr ? "Maj" : de ? "Umschalt" : "Shift";
      if (u === "SUPER" || u === "META" || u === "CMD") return "Win";
      if (u === "SPACE") return fr ? "Espace" : de ? "Leertaste" : "Space";
      if (u.startsWith("ARROW")) return { ARROWUP: "↑", ARROWDOWN: "↓", ARROWLEFT: "←", ARROWRIGHT: "→" }[u] ?? p;
      return p;
    });
}

export const prettyShortcut = (sc: string) => prettyParts(sc).join(" + ");

function Keys({ value, big }: { value: string; big?: boolean }) {
  return (
    <span className="flex items-center gap-1">
      {prettyParts(value).map((k, i) => (
        <kbd key={i} className={cx("rounded-md border border-line border-b-2 bg-panel text-center font-sans font-medium text-fg", big ? "min-w-[1.9rem] px-2 py-0.5 text-[13px]" : "min-w-[1.6rem] whitespace-nowrap px-1.5 py-0.5 text-[11.5px]")}>
          {k}
        </kbd>
      ))}
    </span>
  );
}

function ShortcutButton({ value, onChange, disabled, conflict }: { value: string; onChange: (v: string) => void; disabled?: boolean; conflict?: boolean }) {
  const t = useT();
  const [rec, setRec] = useState(false);
  const [live, setLive] = useState("");
  const [warn, setWarn] = useState(false);

  const onKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (!rec) {
      if (e.type === "keydown" && (e.key === "Enter" || e.key === " ")) return;
      if (e.type === "keydown" && (e.key === "Delete" || e.key === "Backspace") && value) onChange("");
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    if (e.type === "keyup") {
      setLive("");
      return;
    }
    if (e.code === "Escape") {
      setRec(false);
      return;
    }
    const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean) as string[];
    if (MODS.includes(e.key)) {
      setLive(mods.join("+"));
      return;
    }
    const k = keyName(e.code);
    if (!k) return;
    // Without a modifier, only function keys: any other key would be stolen system-wide.
    if (!mods.length && !/^F\d/.test(k)) {
      setWarn(true);
      setTimeout(() => setWarn(false), 1600);
      return;
    }
    onChange([...mods, k].join("+"));
    setRec(false);
    setLive("");
  };

  return (
    <button
      type="button"
      disabled={disabled}
      onClick={() => setRec((r) => !r)}
      onBlur={() => (setRec(false), setLive(""))}
      onKeyDown={onKey}
      onKeyUp={onKey}
      title={rec ? undefined : t("dict.editShortcut")}
      className={cx(
        "group flex h-11 w-full min-w-0 items-center justify-between gap-2 rounded-xl border px-3 text-left outline-none transition disabled:cursor-not-allowed disabled:opacity-40",
        rec ? "border-accent/70 bg-accent/[0.07] ring-4 ring-accent/15" : conflict ? "border-red-500/60 bg-red-500/[0.06] hover:border-red-500" : "border-line bg-bg/60 hover:border-zinc-600 focus-visible:border-accent/60",
      )}
    >
      <span className="flex min-w-0 items-center overflow-hidden">
        <AnimatePresence mode="wait" initial={false}>
          <motion.span key={rec ? `rec${live}${warn}` : value} initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -4 }} transition={{ duration: 0.14, ease: [0.22, 1, 0.36, 1] }} className="flex min-w-0 items-center">
            {rec ? (
              live ? <Keys value={live} big /> : <span className={cx("truncate text-sm", warn ? "text-amber-300" : "text-accent")}>{warn ? t("dict.needModifier") : t("dict.press")}</span>
            ) : value ? (
              <Keys value={value} big />
            ) : (
              <span className="truncate text-sm text-muted">{t("dict.none")}</span>
            )}
          </motion.span>
        </AnimatePresence>
      </span>
      {rec ? <span className="h-2 w-2 shrink-0 animate-pulse rounded-full bg-accent" /> : conflict && <TriangleAlert size={15} className="shrink-0 text-red-500" />}
    </button>
  );
}

/** Listens to the `dictation` event (levels at 25 fps) on its own so the history does not re-render. */
function DictateButton({ onPhase }: { onPhase: (p: DictationEvent["phase"], elapsed: number) => void }) {
  const t = useT();
  const [phase, setPhase] = useState<DictationEvent["phase"]>("hidden");
  const [level, setLevel] = useState(0);
  const cb = useRef(onPhase);
  cb.current = onPhase;

  useEffect(() => {
    const un = listen<DictationEvent>("dictation", ({ payload: e }) => {
      if (e.phase === "listening" && e.mode === "") {
        setLevel(Math.min(1, Math.sqrt(e.level) * 1.6));
        cb.current("listening", e.elapsed);
        return;
      }
      setPhase(e.phase);
      setLevel(0);
      cb.current(e.phase, 0);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  const listening = phase === "starting" || phase === "listening";
  const working = phase === "transcribing";
  return (
    <div className="relative grid shrink-0 place-items-center" title={listening ? t("dict.stop") : t("dict.start")}>
      {!listening && !working && <span className="idle-halo dict-halo absolute inset-0 rounded-full" />}
      {listening && (
        <motion.span
          className="absolute inset-0 rounded-full bg-gradient-to-br from-accent to-accent-2 blur-xl"
          animate={{ scale: 1.05 + level * 0.35, opacity: 0.35 + level * 0.5 }}
          transition={{ type: "spring", stiffness: 300, damping: 18 }}
        />
      )}
      {working && (
        <motion.span
          className="absolute -inset-1 rounded-full"
          style={{ background: "conic-gradient(from 0deg, transparent, var(--c-accent), var(--c-accent-2), transparent)" }}
          animate={{ rotate: 360 }}
          transition={{ repeat: Infinity, duration: 1, ease: "linear" }}
        />
      )}
      <motion.button
        onClick={() => api.dictationToggle()}
        disabled={working}
        whileHover={{ scale: 1.05 }}
        whileTap={{ scale: 0.94 }}
        className="relative grid h-[72px] w-[72px] place-items-center rounded-full bg-gradient-to-br from-accent to-accent-2 text-white shadow-2xl shadow-accent/30 disabled:cursor-wait"
      >
        <AnimatePresence mode="wait" initial={false}>
          <motion.span key={listening ? "stop" : working ? "work" : "mic"} initial={{ scale: 0.4, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} exit={{ scale: 0.4, opacity: 0 }} transition={{ type: "spring", stiffness: 500, damping: 28 }}>
            {listening ? <Square size={20} fill="currentColor" strokeWidth={0} /> : working ? <Loader2 size={24} className="animate-spin" /> : <Mic size={28} strokeWidth={2.2} />}
          </motion.span>
        </AnimatePresence>
      </motion.button>
    </div>
  );
}

function dayLabel(iso: string): string {
  const d = new Date(iso);
  const today = new Date();
  const y = new Date();
  y.setDate(today.getDate() - 1);
  if (d.toDateString() === today.toDateString()) return tr("dict.today");
  if (d.toDateString() === y.toDateString()) return tr("dict.yesterday");
  return d.toLocaleDateString(locale(), { weekday: "long", day: "numeric", month: "long" });
}

const wordCount = (s: string) => (s.trim() ? s.trim().split(/\s+/).length : 0);

function remaining(iso: string, retentionMin: number): string | null {
  if (!retentionMin) return null;
  const left = new Date(iso).getTime() + retentionMin * 60_000 - Date.now();
  const m = Math.max(0, Math.round(left / 60_000));
  const fmt = (n: number, unit: "day" | "hour" | "minute") => new Intl.NumberFormat(locale(), { style: "unit", unit, unitDisplay: "narrow" }).format(n);
  return m >= 1440 ? fmt(Math.round(m / 1440), "day") : m >= 60 ? fmt(Math.round(m / 60), "hour") : fmt(m, "minute");
}

const LabelWithHint = ({ icon, label, hint }: { icon: ReactNode; label: string; hint: string }) => (
  <span className="flex min-w-0 items-center gap-2 text-sm text-fg">
    <span className="shrink-0 text-muted">{icon}</span>
    <span className="truncate">{label}</span>
    <Info>{hint}</Info>
  </span>
);

function ShortcutRow({ icon, label, hint, on, onToggle, disabled, conflict, children }: { icon: ReactNode; label: string; hint: string; on: boolean; onToggle: (v: boolean) => void; disabled: boolean; conflict?: boolean; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-2.5 py-3.5 first:pt-0 last:pb-0">
      <div className="flex items-center justify-between gap-3">
        <LabelWithHint icon={icon} label={label} hint={hint} />
        <span className={cx(disabled && "pointer-events-none")}>
          <Toggle checked={on} onChange={onToggle} />
        </span>
      </div>
      {children}
      <AnimatePresence initial={false}>
        {conflict && (
          <motion.p
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            className="-mt-1 text-xs text-red-500"
            title={tr("dict.conflictHint")}
          >
            {tr("dict.conflict")}
          </motion.p>
        )}
      </AnimatePresence>
    </div>
  );
}

function FieldBlock({ icon, label, hint, children }: { icon: ReactNode; label: string; hint: string; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <LabelWithHint icon={icon} label={label} hint={hint} />
      {children}
    </div>
  );
}

function InlineRow({ icon, label, hint, children }: { icon: ReactNode; label: string; hint: string; children: ReactNode }) {
  return (
    <div className="flex min-h-[56px] items-center justify-between gap-3 py-2 last:pb-0">
      <LabelWithHint icon={icon} label={label} hint={hint} />
      <div className="shrink-0">{children}</div>
    </div>
  );
}

export default function DictationView({ settings, updateSettings, toast, local }: Props) {
  const t = useT();
  const menu = useContextMenu();
  const [entries, setEntries] = useState<DictationEntry[] | null>(null);
  const [devices, setDevices] = useState<InputDevice[]>([]);
  useEffect(() => {
    api.listInputDevices().then(setDevices).catch(() => setDevices([]));
    api.listAudioApps().then(setApps).catch(() => setApps([]));
  }, []);
  const [apps, setApps] = useState<AudioApp[]>([]);
  const [query, setQuery] = useState("");
  const [copied, setCopied] = useState<string | null>(null);
  const [retrying, setRetrying] = useState<Set<string>>(new Set());
  const [live, setLive] = useState<DictationEvent["phase"]>("hidden");
  const [elapsed, setElapsed] = useState(0);
  const [conflicts, setConflicts] = useState<string[]>([]);

  const refresh = useCallback(() => {
    api.dictationList().then(setEntries).catch((e) => toast(errMsg(e)));
  }, [toast]);

  useEffect(() => {
    refresh();
    const subs = [
      listen("dictation-history", refresh),
      listen<string[]>("dictation-shortcuts", (e) => setConflicts(e.payload)),
    ];
    api.dictationShortcutConflicts().then(setConflicts).catch(() => {});
    // Re-render every minute so the time left before deletion updates.
    const iv = setInterval(() => setEntries((x) => (x ? [...x] : x)), 60_000);
    return () => {
      subs.forEach((p) => p.then((un) => un()));
      clearInterval(iv);
    };
  }, [refresh]);

  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => updateSettings({ ...settings, [k]: v });

  const muteApps = useMemo(() => {
    const cur = settings.dictation_mute_app;
    const list = apps.map((a) => ({ exe: a.exe, name: a.name }));
    return cur && !list.some((a) => a.exe.toLowerCase() === cur.toLowerCase()) ? [{ exe: cur, name: cur.replace(/\.exe$/i, "") }, ...list] : list;
  }, [apps, settings.dictation_mute_app]);

  const pickMuteApp = async (exe: string) => {
    const keys = exe ? await api.detectMuteKeys(exe).catch(() => null) : null;
    updateSettings({ ...settings, dictation_mute_app: exe, dictation_mute_keys: keys ?? settings.dictation_mute_keys });
    if (keys) toast(t("dict.muteDetected"), "info");
  };

  const copy = async (e: DictationEntry) => {
    try {
      await api.copyText(e.text);
      setCopied(e.id);
      setTimeout(() => setCopied((c) => (c === e.id ? null : c)), 1400);
    } catch (err) {
      toast(errMsg(err));
    }
  };

  const remove = async (e: DictationEntry) => {
    setEntries((x) => x?.filter((y) => y.id !== e.id) ?? x);
    await api.dictationDelete(e.id).catch((err) => (toast(errMsg(err)), refresh()));
  };

  const retry = async (e: DictationEntry) => {
    setRetrying((s) => new Set(s).add(e.id));
    try {
      await api.dictationRetry(e.id);
    } catch (err) {
      toast(errMsg(err));
    } finally {
      setRetrying((s) => {
        const n = new Set(s);
        n.delete(e.id);
        return n;
      });
      refresh();
    }
  };

  const clearAll = async () => {
    if (!(await confirm({ title: t("dict.clearTitle"), message: t("dict.clearMessage"), confirm: t("dict.clear"), danger: true }))) return;
    await api.dictationClear().catch((e) => toast(errMsg(e)));
    refresh();
  };

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (entries ?? []).filter((e) => !q || e.text.toLowerCase().includes(q));
  }, [entries, query]);

  const groups = useMemo(() => {
    const out: { day: string; items: DictationEntry[] }[] = [];
    for (const e of filtered) {
      const day = dayLabel(e.created_at);
      if (out[out.length - 1]?.day !== day) out.push({ day, items: [] });
      out[out.length - 1].items.push(e);
    }
    return out;
  }, [filtered]);

  const hint = settings.dictation_hold || settings.dictation_toggle;
  const enabled = settings.dictation_enabled;
  const statusLabel =
    live === "starting" || live === "listening" ? `${t("ov.listening")} · ${fmtDuration(elapsed)}` :
    live === "transcribing" ? t("ov.transcribing") :
    !enabled ? t("dict.off") : t("dict.ready");
  const statusTone = live === "starting" || live === "listening" ? "bg-red-500" : live === "transcribing" ? "bg-violet-400" : enabled ? "bg-emerald-400" : "bg-zinc-500";
  const count = entries?.length ?? 0;
  const engineId: EngineId = availableEngines(settings).some((e) => e.id === settings.dictation_engine) ? (settings.dictation_engine as EngineId) : "local";
  const installed = local.status?.models.filter((m) => m.installed) ?? [];
  const callsModel = local.status?.models.find((m) => m.id === local.status?.active)?.label ?? "";
  const externalModel = engineId === "remote" ? settings.remote_url.replace(/^https?:\/\//, "") : isCloud(engineId) ? settings[`${engineId}_model`] : "";

  return (
    <div className={PAGE}>
      <section className={cx(HERO, "dict-hero flex items-center gap-5 sm:gap-6")}>
        <DictateButton onPhase={(p, el) => (setLive(p), setElapsed(el))} />
        <div className="flex w-full min-w-0 flex-1 items-center gap-4">
        <div className="min-w-0 flex-1">
          <h1 className="text-xl font-semibold tracking-tight text-fg">{t("dict.title")}</h1>
          <div className="mt-1 flex items-center gap-2 text-xs text-muted" title={t("dict.localOnly")}>
            <span className="relative flex h-2 w-2 shrink-0">
              {(live === "listening" || live === "transcribing") && <span className={cx("absolute inset-0 animate-ping rounded-full opacity-60", statusTone)} />}
              <span className={cx("relative h-2 w-2 rounded-full", statusTone)} />
            </span>
            <span className="truncate tabular-nums">{statusLabel}</span>
          </div>
        </div>
        <span className="shrink-0" title={t("dict.enabledHint")}>
          <Toggle checked={enabled} onChange={(v) => set("dictation_enabled", v)} />
        </span>
        </div>
      </section>

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]">
        <Panel delay={0.05} icon={<Keyboard size={18} />} tone="violet" on={enabled} title={t("dict.shortcuts")}>
          <div className={cx("flex flex-col divide-y divide-line transition", !enabled && "opacity-50")} title={!enabled ? t("dict.enabledHint") : undefined}>
            <ShortcutRow icon={<Hand size={15} />} label={t("dict.hold")} hint={t("dict.holdHint")} on={settings.dictation_hold_on} onToggle={(v) => set("dictation_hold_on", v)} disabled={!enabled} conflict={conflicts.includes("hold")}>
              <ShortcutButton value={settings.dictation_hold} disabled={!enabled || !settings.dictation_hold_on} conflict={conflicts.includes("hold")} onChange={(v) => set("dictation_hold", v)} />
            </ShortcutRow>
            <ShortcutRow icon={<MousePointerClick size={15} />} label={t("dict.toggle")} hint={t("dict.toggleHint")} on={settings.dictation_toggle_on} onToggle={(v) => set("dictation_toggle_on", v)} disabled={!enabled} conflict={conflicts.includes("toggle")}>
              <ShortcutButton value={settings.dictation_toggle} disabled={!enabled || !settings.dictation_toggle_on} conflict={conflicts.includes("toggle")} onChange={(v) => set("dictation_toggle", v)} />
            </ShortcutRow>
          </div>
        </Panel>

        <Panel delay={0.1} icon={<SlidersHorizontal size={18} />} tone="pink" title={t("dict.transcription")}>
          <div className="grid gap-4 pb-4 sm:grid-cols-2">
            <div className="sm:col-span-2">
              <FieldBlock icon={<Mic size={13} />} label={t("dict.mic")} hint={t("dict.micHint")}>
                <Select
                  className="w-full"
                  value={settings.dictation_mic === "default" || devices.some((d) => d.id === settings.dictation_mic) ? settings.dictation_mic : ""}
                  options={[
                    { value: "", label: t("dict.sameMic"), hint: devices.find((d) => (settings.mic_device_id ? d.id === settings.mic_device_id : d.is_default))?.name },
                    { value: "default", label: t("dict.defaultMic"), hint: devices.find((d) => d.is_default)?.name },
                    ...devices.map((d) => ({ value: d.id, label: d.name.replace(/\s*\(.*\)$/, ""), hint: d.name.match(/\((.*)\)$/)?.[1] })),
                  ]}
                  onChange={(v) => set("dictation_mic", v)}
                />
              </FieldBlock>
            </div>
            <FieldBlock icon={<Cpu size={13} />} label={t("dict.engine")} hint={t("dict.engineHint")}>
              <Select
                className="w-full"
                value={engineId}
                options={availableEngines(settings).map((e) => ({ value: e.id, label: e.label, hint: e.hint, icon: <EngineLogo engine={e.id} size={14} /> }))}
                onChange={(v) => set("dictation_engine", v)}
              />
            </FieldBlock>
            <FieldBlock icon={<Layers size={13} />} label={t("dict.model")} hint={engineId === "local" ? t("dict.modelHint") : t("dict.modelExternalHint")}>
              {engineId === "local" ? (
                <Select
                  className="w-full"
                  value={installed.some((m) => m.id === settings.dictation_local_model) ? settings.dictation_local_model : ""}
                  options={[
                    { value: "", label: t("dict.sameModel"), hint: callsModel },
                    ...installed.map((m) => ({ value: m.id, label: m.label, hint: fmtSize(m.size_mb) })),
                  ]}
                  onChange={(v) => set("dictation_local_model", v)}
                />
              ) : (
                <div className="flex h-10 items-center rounded-xl border border-line bg-bg/60 px-3 text-sm text-muted" title={externalModel}>
                  <span className="truncate">{externalModel}</span>
                </div>
              )}
            </FieldBlock>
          </div>
          <div className="flex flex-col divide-y divide-line border-t border-line">
            <InlineRow icon={<ClipboardCheck size={15} />} label={t("dict.restore")} hint={t("dict.restoreHint")}>
              <Toggle checked={settings.dictation_restore_clipboard} onChange={(v) => set("dictation_restore_clipboard", v)} />
            </InlineRow>
            <InlineRow icon={<VolumeX size={15} />} label={t("dict.duck")} hint={t("dict.duckHint")}>
              <div className="flex items-center gap-3">
                {settings.dictation_duck && (
                  <>
                    <input
                      type="range"
                      min={0}
                      max={90}
                      step={5}
                      value={settings.dictation_duck_level}
                      onChange={(e) => set("dictation_duck_level", +e.target.value)}
                      title={t("dict.duckLevel")}
                      className="volume w-28"
                    />
                    <span className="w-9 text-right font-mono text-xs text-muted">{settings.dictation_duck_level}%</span>
                  </>
                )}
                <Toggle checked={settings.dictation_duck} onChange={(v) => set("dictation_duck", v)} />
              </div>
            </InlineRow>
            <div className="flex flex-col gap-2.5 py-3.5">
              <LabelWithHint icon={<MicOff size={15} />} label={t("dict.mute")} hint={t("dict.muteHint")} />
              <div className="flex flex-wrap gap-2">
                <div className="min-w-[10rem] flex-1">
                  <Select
                    className="h-11 w-full"
                    value={settings.dictation_mute_app}
                    title={t("dict.muteTargetHint")}
                    options={[
                      { value: "", label: t("dict.muteAlways"), hint: t("dict.muteAlwaysHint") },
                      ...muteApps.map((a) => ({ value: a.exe, label: a.name, hint: t("dict.muteInCall"), icon: <AppIcon exe={a.exe} size={14} fallback={<MicOff size={14} />} />, group: t("dict.muteApps") })),
                    ]}
                    onChange={pickMuteApp}
                  />
                </div>
                <div className="min-w-[10rem] flex-1">
                  <ShortcutButton
                    value={settings.dictation_mute_keys}
                    conflict={!!settings.dictation_mute_keys && [settings.dictation_hold, settings.dictation_toggle].includes(settings.dictation_mute_keys)}
                    onChange={(v) => set("dictation_mute_keys", v)}
                  />
                </div>
              </div>
            </div>
            <InlineRow icon={<Timer size={15} />} label={t("dict.retention")} hint={t("dict.retentionHint")}>
              <Select
                value={RETENTION.some((r) => r.min === settings.dictation_retention_min) ? settings.dictation_retention_min : 4320}
                options={RETENTION.map((r) => ({ value: r.min, label: t(r.key) }))}
                onChange={(v) => set("dictation_retention_min", v)}
              />
            </InlineRow>
          </div>
        </Panel>
      </div>

      <section>
        <header className="mb-3 flex flex-wrap items-center gap-2">
          <h2 className="mr-auto flex items-center gap-2 text-sm font-semibold text-fg">
            {t("dict.history")}
            {count > 0 && <span className="rounded-full bg-fg/[0.07] px-2 py-0.5 text-[11px] font-medium tabular-nums text-muted">{count}</span>}
          </h2>
          {count > 0 && (
            <div className="relative w-full sm:w-52">
              <Search size={14} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted" />
              <Input value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.key === "Escape" && setQuery("")} placeholder={t("dict.search")} className="h-9 py-1.5 pl-9 text-sm" />
            </div>
          )}
          {count > 0 && (
            <button onClick={clearAll} title={t("dict.clear")} className="grid h-9 w-9 place-items-center rounded-xl border border-line text-muted transition hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-300">
              <Trash2 size={15} />
            </button>
          )}
        </header>

        {entries === null ? null : entries.length === 0 ? (
          <div className="flex flex-col items-center gap-3 rounded-2xl border border-dashed border-line px-6 py-12 text-center">
            <span className="text-sm font-medium text-fg/80">{t("dict.empty")}</span>
            {hint && enabled && (
              <span className="flex flex-wrap items-center justify-center gap-1.5 text-xs text-muted">
                {t("dict.emptyHint").split("{key}").map((part, i) => (
                  <span key={i} className="flex items-center gap-1.5">
                    {i > 0 && <Keys value={hint} />}
                    {part.trim()}
                  </span>
                ))}
              </span>
            )}
          </div>
        ) : filtered.length === 0 ? (
          <div className="rounded-2xl border border-dashed border-line py-10 text-center text-sm text-muted">{t("dict.noMatch")}</div>
        ) : (
          <div className="flex flex-col gap-5">
            {groups.map((g) => (
              <section key={g.day}>
                <h3 className="mb-2 px-1 text-[11px] font-semibold uppercase tracking-wider text-muted">{g.day}</h3>
                <motion.ul layout className="flex flex-col gap-1.5">
                  <AnimatePresence initial={false}>
                    {g.items.map((e) => {
                      const busy = e.status === "transcribing" && !e.interrupted;
                      const recovering = retrying.has(e.id);
                      const canRetry = (e.interrupted || e.status === "failed") && !recovering;
                      const left = remaining(e.created_at, settings.dictation_retention_min);
                      return (
                        <motion.li
                          key={e.id}
                          layout
                          initial={{ opacity: 0, y: 8 }}
                          animate={{ opacity: 1, y: 0 }}
                          exit={{ opacity: 0, x: -30, transition: { duration: 0.18 } }}
                          transition={{ type: "spring", stiffness: 420, damping: 34 }}
                          onContextMenu={(ev) =>
                            menu(ev, [
                              { label: t("dict.copy"), icon: <Copy size={14} />, disabled: !e.text, onSelect: () => copy(e) },
                              ...(canRetry ? [{ label: t("dict.retry"), icon: <RotateCcw size={14} />, onSelect: () => retry(e) }] : []),
                              "separator",
                              { label: t("dict.delete"), icon: <Trash2 size={14} />, danger: true, shortcut: "Suppr", onSelect: () => remove(e) },
                            ])
                          }
                          tabIndex={0}
                          onKeyDown={(ev) => {
                            if (ev.key === "Delete") remove(e);
                            if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "c" && !window.getSelection()?.toString()) copy(e);
                          }}
                          className="group flex items-start gap-4 rounded-2xl border border-line/60 bg-panel px-4 py-3 outline-none transition hover:border-line hover:bg-panel-2 focus-visible:border-accent/60"
                        >
                          <div className="w-16 shrink-0 whitespace-nowrap pt-0.5 text-[11px] leading-5 text-muted">
                            <div className="font-medium tabular-nums text-fg/80">{new Date(e.created_at).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" })}</div>
                            <div className="tabular-nums">{fmtDuration(e.duration_s)}</div>
                          </div>
                          <div className="min-w-0 flex-1">
                            {e.text ? (
                              <p className="selectable whitespace-pre-wrap break-words text-sm leading-relaxed text-fg">{e.text}</p>
                            ) : (
                              <p className="text-sm italic text-muted">...</p>
                            )}
                            <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] text-muted">
                              {e.interrupted && (
                                <span title={t("dict.interruptedHint")}>
                                  <Badge tone="amber">{t("dict.interrupted")}</Badge>
                                </span>
                              )}
                              {e.status === "failed" && !e.interrupted && (
                                <span title={e.error ?? ""}>
                                  <Badge tone="red">{t("dict.failed")}</Badge>
                                </span>
                              )}
                              {(busy || recovering) && (
                                <Badge tone="violet">
                                  <Loader2 size={10} className="animate-spin" />
                                  {t("dict.transcribing")}
                                </Badge>
                              )}
                              {e.status === "recording" && !e.interrupted && (
                                <Badge tone="red">
                                  <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-red-400" />
                                  {t("dict.listening")}
                                </Badge>
                              )}
                              {e.text && <span>{t("dict.words", { n: wordCount(e.text) })}</span>}
                              {left && <span title={t("dict.retentionHint")}>· {left}</span>}
                            </div>
                          </div>
                          <div className="flex shrink-0 items-center gap-0.5 opacity-0 transition group-focus-within:opacity-100 group-hover:opacity-100">
                            {canRetry && (
                              <button onClick={() => retry(e)} title={t("dict.retry")} className="grid h-7 w-7 place-items-center rounded-lg text-muted transition hover:bg-fg/10 hover:text-fg">
                                <RotateCcw size={14} />
                              </button>
                            )}
                            {e.text && (
                              <button onClick={() => copy(e)} title={t("dict.copy")} className="grid h-7 w-7 place-items-center rounded-lg text-muted transition hover:bg-fg/10 hover:text-fg">
                                <AnimatePresence mode="wait" initial={false}>
                                  <motion.span key={copied === e.id ? "ok" : "copy"} initial={{ scale: 0.5, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} exit={{ scale: 0.5, opacity: 0 }} transition={{ duration: 0.12 }}>
                                    {copied === e.id ? <Check size={14} className="text-emerald-400" /> : <Copy size={14} />}
                                  </motion.span>
                                </AnimatePresence>
                              </button>
                            )}
                            <button onClick={() => remove(e)} title={t("dict.delete")} className="grid h-7 w-7 place-items-center rounded-lg text-muted transition hover:bg-red-500/15 hover:text-red-300">
                              <Trash2 size={14} />
                            </button>
                          </div>
                        </motion.li>
                      );
                    })}
                  </AnimatePresence>
                </motion.ul>
              </section>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
