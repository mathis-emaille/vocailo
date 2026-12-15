import { useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { AnimatePresence, motion } from "motion/react";
import { confirm } from "../components/Confirm";
import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { FolderSearch, Play, ChevronLeft, CircleDollarSign, FolderOpen, Trash2, FileText, Copy, Sparkles, Loader2, Pencil, Check, LifeBuoy, Clock, Users, Library, Cpu, AlignLeft, RotateCcw, FileUp, TriangleAlert } from "lucide-react";
import { api, availableEngines, CloudEngine, EngineId, errMsg, ClaudeStatus, Estimate, fmtDate, fmtDuration, fmtSize, fmtUsd, isCloud, SessionMeta, Settings, Transcript } from "../api";
import { Badge, Button, Card, cx, Input, ProgressBar } from "../components/ui";
import { Select } from "../components/Select";
import AudioPlayer, { PlayerHandle } from "../components/AudioPlayer";
import { useContextMenu } from "../components/ContextMenu";
import { LocalSetupPrompt } from "../components/LocalEngine";
import { RunStatsLine } from "../components/ModelStats";
import { ClaudeLogo, EngineLogo, TrackIcon } from "../components/Icons";
import { Markdown } from "../components/Markdown";
import { ClaudePanel } from "../components/ClaudePanel";
import { SpeakerStepper } from "../components/SpeakerStepper";
import type { LocalEngine } from "../localEngine";
import type { Jobs } from "../App";
import { locale, t, useT } from "../i18n";

const SPEAKER_ENGINES: EngineId[] = ["local", "remote", "elevenlabs"];

interface Props {
  settings: Settings;
  updateSettings: (s: Settings) => Promise<boolean>;
  sessions: SessionMeta[];
  selected: string | null;
  setSelected: (id: string | null) => void;
  refresh: () => void;
  jobs: Jobs;
  transcriptRev: number;
  toast: (t: string, kind?: "error" | "info") => void;
  local: LocalEngine;
}

const IMPORT_EXTS = ["mp3", "wav", "m4a", "aac", "mp4", "m4v", "mov", "flac", "ogg", "oga", "mkv", "mka", "aif", "aiff", "caf", "alac"];

const join = (dir: string, f: string) => (dir.includes("\\") ? `${dir}\\${f}` : `${dir}/${f}`);

function statusBadge(s: SessionMeta, jobs: Jobs) {
  if (s.interrupted) return <Badge tone="amber">{t("sessions.status.interrupted")}</Badge>;
  if (s.status === "recording") return <Badge tone="red">{t("sessions.status.recording")}</Badge>;
  if (s.status === "finalizing") return <Badge tone="violet">{t("sessions.status.finalizing")}</Badge>;
  if (s.status === "failed") return <Badge tone="red">{t("sessions.status.failed")}</Badge>;
  if (jobs.transcribe[s.id]) return <Badge tone="violet">{t("sessions.status.transcribing")}</Badge>;
  if (s.transcript) return <Badge tone="green">{t("sessions.status.transcribed")}</Badge>;
  return <Badge>{t("sessions.status.audio")}</Badge>;
}

export default function SessionsView(props: Props) {
  const { sessions, selected, setSelected, jobs } = props;
  const current = sessions.find((s) => s.id === selected) ?? sessions[0];
  // Narrow windows show the list or the detail, with a back button.
  const [showDetail, setShowDetail] = useState(selected !== null);
  // Context menu actions, run by the session detail.
  const [request, setRequest] = useState<Request | null>(null);
  const menu = useContextMenu();
  useT();
  const { refresh, toast } = props;

  const importFiles = async (paths: string[]) => {
    let last: string | null = null;
    for (const p of paths) {
      try {
        last = (await api.importAudio(p)).id;
      } catch (e) {
        toast(`${p.split(/[\\/]/).pop()}: ${errMsg(e)}`);
      }
    }
    if (last) {
      refresh();
      setSelected(last);
      setShowDetail(true);
    }
  };
  const pickFiles = async () => {
    const p = await open({ multiple: true, filters: [{ name: t("sessions.importFilter"), extensions: IMPORT_EXTS }] });
    if (p) importFiles(Array.isArray(p) ? p : [p]);
  };
  const [dragging, setDragging] = useState(false);
  const importRef = useRef(importFiles);
  importRef.current = importFiles;
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") setDragging(true);
      else if (p.type === "leave") setDragging(false);
      else if (p.type === "drop") {
        setDragging(false);
        if (p.paths.length) importRef.current(p.paths);
      }
    });
    return () => void un.then((f) => f());
  }, []);

  const openMenu = (e: React.MouseEvent, s: SessionMeta) => {
    const go = (kind: Request["kind"]) => {
      setSelected(s.id);
      setShowDetail(true);
      setRequest({ id: s.id, kind, n: Date.now() });
    };
    const busy = s.status !== "ready" || !!jobs.transcribe[s.id];
    menu(e, [
      { label: t("sessions.menu.open"), icon: <Library size={14} />, onSelect: () => go("open") },
      { label: t("sessions.menu.rename"), icon: <Pencil size={14} />, shortcut: "F2", onSelect: () => go("rename") },
      "separator",
      { label: s.transcript ? t("sessions.menu.retranscribe") : t("sessions.menu.transcribe"), icon: <Sparkles size={14} />, disabled: busy, onSelect: () => go("transcribe") },
      { label: t("sessions.menu.playAudio"), icon: <Play size={14} />, disabled: !s.mix, onSelect: () => openPath(join(s.dir, s.mix!)).catch((e) => toast(errMsg(e))) },
      { label: t("sessions.menu.openTranscript"), icon: <FileText size={14} />, disabled: !s.transcript, onSelect: () => openPath(join(s.dir, "transcript.md")).catch((e) => toast(errMsg(e))) },
      {
        label: t("sessions.menu.copyTranscript"),
        icon: <Copy size={14} />,
        disabled: !s.transcript,
        onSelect: () =>
          api.getMarkdown(s.id).then((md) => navigator.clipboard.writeText(md)).then(() => toast(t("sessions.toast.transcriptCopied"), "info")).catch((e) => toast(errMsg(e))),
      },
      { label: t("sessions.menu.reveal"), icon: <FolderSearch size={14} />, onSelect: () => revealItemInDir(s.mix ? join(s.dir, s.mix) : s.dir).catch((e) => toast(errMsg(e))) },
      ...(s.interrupted ? [{ label: t("sessions.menu.recover"), icon: <LifeBuoy size={14} />, onSelect: () => api.recoverSession(s.id).then(refresh).catch((e) => toast(errMsg(e))) }] : []),
      "separator",
      {
        label: t("sessions.menu.delete"),
        icon: <Trash2 size={14} />,
        shortcut: t("sessions.key.delete"),
        danger: true,
        disabled: s.status === "recording" && !s.interrupted,
        onSelect: async () => {
          if (!(await confirm({ title: t("sessions.delete.title"), message: t("sessions.delete.message", { title: s.title }), confirm: t("sessions.delete.confirm"), danger: true }))) return;
          try {
            await api.deleteSession(s.id);
            if (current?.id === s.id) setSelected(null);
            refresh();
          } catch (e) {
            toast(errMsg(e));
          }
        },
      },
    ]);
  };

  return (
    <div className="relative flex h-full">
      <AnimatePresence>
        {dragging && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.15 }}
            className="pointer-events-none absolute inset-3 z-20 flex flex-col items-center justify-center gap-3 rounded-2xl border-2 border-dashed border-accent/60 bg-bg/80 text-sm font-medium text-accent backdrop-blur"
          >
            <FileUp size={32} />
            {t("sessions.drop")}
          </motion.div>
        )}
      </AnimatePresence>
      <div className={cx("w-full shrink-0 overflow-y-auto border-line p-3 md:block md:w-72 md:border-r lg:w-80", showDetail && current ? "hidden" : "block")}>
        <div className="flex items-center gap-2 px-2 pb-3 pt-2">
          <span className="flex-1 text-xs font-semibold uppercase tracking-wider text-muted">{t("sessions.count", { n: sessions.length })}</span>
          <Button variant="subtle" onClick={pickFiles} title={t("sessions.importHint")}>
            <FileUp size={14} />
            {t("sessions.import")}
          </Button>
        </div>
        {sessions.length === 0 && (
          <div className="px-4 py-16 text-center text-sm text-muted">
            <Library className="mx-auto mb-3 opacity-40" size={32} />
            {t("sessions.empty")}
          </div>
        )}
        <AnimatePresence initial={false}>
        {sessions.map((s, i) => (
          <motion.button
            key={s.id}
            layout
            initial={{ opacity: 0, x: -12 }}
            animate={{ opacity: 1, x: 0, transition: { delay: Math.min(i, 10) * 0.03 } }}
            exit={{ opacity: 0, height: 0, marginBottom: 0 }}
            onClick={() => {
              setSelected(s.id);
              setShowDetail(true);
            }}
            onContextMenu={(e) => openMenu(e, s)}
            onKeyDown={(e) => {
              if (e.key === "F2") setRequest({ id: s.id, kind: "rename", n: Date.now() });
              if (e.key === "ContextMenu") {
                const r = e.currentTarget.getBoundingClientRect();
                openMenu({ clientX: r.left + 24, clientY: r.bottom - 4, preventDefault: () => e.preventDefault(), stopPropagation: () => {} } as unknown as React.MouseEvent, s);
              }
            }}
            className={cx(
              "relative isolate mb-1 w-full rounded-xl px-3 py-3 text-left transition-colors",
              current?.id !== s.id && "hover:bg-panel-2/60",
            )}
          >
            {current?.id === s.id && (
              <motion.span layoutId="session-active" transition={{ type: "spring", stiffness: 500, damping: 40 }} className="absolute inset-0 -z-10 rounded-xl bg-panel-2 ring-1 ring-accent/40" />
            )}
            <div className="truncate text-sm font-medium">{s.title}</div>
            <div className="mt-1.5 flex items-center gap-2 text-[11px] text-muted">
              <span>{fmtDate(s.created_at)}</span>
              <span>·</span>
              <span>{fmtDuration(s.duration_s)}</span>
              <span className="ml-auto">{statusBadge(s, jobs)}</span>
            </div>
          </motion.button>
        ))}
        </AnimatePresence>
      </div>
      <div className={cx("min-w-0 flex-1 overflow-y-auto md:block", showDetail ? "block" : "hidden")}>
        <AnimatePresence mode="wait" initial={false}>
          {current ? (
            <motion.div key={current.id} initial={{ opacity: 0, x: 16 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -8 }} transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}>
              <Detail s={current} {...props} request={request} onBack={() => setShowDetail(false)} />
            </motion.div>
          ) : null}
        </AnimatePresence>
      </div>
    </div>
  );
}

interface Request {
  id: string;
  kind: "open" | "rename" | "transcribe";
  n: number;
}

function Detail({ s, settings, updateSettings, refresh, jobs, transcriptRev, toast, setSelected, onBack, local, request }: Props & { s: SessionMeta; onBack: () => void; request: Request | null }) {
  useT();
  const [editing, setEditing] = useState(false);
  const [title, setTitle] = useState(s.title);
  const [transcript, setTranscript] = useState<Transcript | null>(null);
  const [summary, setSummary] = useState<string | null>(null);
  const [claude, setClaude] = useState<ClaudeStatus | null>(null);
  const [view, setView] = useState<"text" | "summary">("text");
  const [engine, setEngine] = useState<EngineId>("local");
  const [speakers, setSpeakers] = useState(0);
  // Transcription requested during the model download, started once it is ready.
  const [queued, setQueued] = useState(false);
  const hadProgress = useRef(false);
  const player = useRef<PlayerHandle>(null);
  const [playTime, setPlayTime] = useState(-1);
  const [estimate, setEstimate] = useState<Estimate | null>(null);
  const modelKey = isCloud(engine) ? (`${engine}_model` as `${CloudEngine}_model`) : null;
  const model = modelKey ? settings[modelKey] : "";

  const engines = availableEngines(settings);
  useEffect(() => {
    if (!engines.some((e) => e.id === engine)) setEngine("local");
  }, [engines.length]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (s.status !== "ready") return;
    api.estimateCost(s.id, engine).then(setEstimate).catch(() => setEstimate(null));
  }, [s.id, s.status, engine, model, settings.openai_price, settings.deepgram_price, settings.elevenlabs_price]);

  const finalizing = s.status === "finalizing" && !s.interrupted;
  const tjob = jobs.transcribe[s.id];
  const sjob = !!jobs.summary[s.id];

  useEffect(() => {
    if (s.transcript) api.getTranscript(s.id).then(setTranscript).catch(() => setTranscript(null));
    else setTranscript(null);
    api.getSummary(s.id).then(setSummary).catch(() => setSummary(null));
  }, [s.id, s.transcript?.created_at, transcriptRev]);

  useEffect(() => {
    api.claudeStatus().then(setClaude).catch(() => setClaude(null));
  }, [s.id]);

  useEffect(() => {
    api.getSummary(s.id).then((sum) => setView(sum ? "summary" : "text")).catch(() => {});
  }, [s.id]);

  // Without the CLI, Claude Desktop writes the summary through the MCP server: reload it when the user comes back.
  const summarize = () => {
    if (!claude?.cli) return void api.summarizeInDesktop(s.id).catch((e) => toast(errMsg(e)));
    setView("summary");
    api.summarize(s.id).catch((e) => toast(errMsg(e)));
  };
  useEffect(() => {
    const reload = () =>
      api.getSummary(s.id).then((sum) => {
        setSummary((old) => {
          if (sum && sum !== old) setView("summary");
          return sum;
        });
      });
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, [s.id]);
  const openChat = () => api.openClaudeChat(s.id).catch((e) => toast(errMsg(e)));
  const showSummary = view === "summary" && (!!summary || sjob);
  const [redo, setRedo] = useState(false);
  useEffect(() => setRedo(false), [transcript?.created_at]);

  const saveTitle = async () => {
    setEditing(false);
    if (title.trim() && title !== s.title) {
      await api.renameSession(s.id, title).catch((e) => toast(errMsg(e)));
      refresh();
    }
  };

  const remove = async () => {
    if (!(await confirm({ title: t("sessions.delete.title"), message: t("sessions.delete.message", { title: s.title }), confirm: t("sessions.delete.confirm"), danger: true }))) return;
    try {
      await api.deleteSession(s.id);
      setSelected(null);
      refresh();
    } catch (e) {
      toast(errMsg(e));
    }
  };

  const run = async () => {
    try {
      await api.transcribe(s.id, engine, speakers || null);
      refresh();
    } catch (e) {
      toast(errMsg(e));
    }
  };

  const needsModel = engine === "local" && !local.ready;
  const showControls = !transcript || redo || !!tjob || queued;
  const localHint = local.active
    ? `${local.active.label}${local.status ? ` · ${local.status.hardware.gpu_build && settings.local_use_gpu && local.status.hardware.gpus.length ? "GPU" : t("sessions.cpu")}` : ""}`
    : "";
  const transcribe = () => {
    if (needsModel && local.active) {
      setQueued(true);
      if (!local.progress) local.download(local.active.id);
    } else run();
  };

  const handled = useRef(0);
  useEffect(() => {
    if (!request || request.id !== s.id || request.n === handled.current) return;
    handled.current = request.n;
    if (request.kind === "rename") {
      setTitle(s.title);
      setEditing(true);
    } else if (request.kind === "transcribe" && s.status === "ready" && !tjob) transcribe();
  }, [request]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (queued && local.ready && engine === "local") {
      setQueued(false);
      run();
    }
  }, [queued, local.ready]); // eslint-disable-line react-hooks/exhaustive-deps

  // Download cancelled or failed: drop the queued transcription.
  useEffect(() => {
    if (local.progress) hadProgress.current = true;
    else if (hadProgress.current) {
      hadProgress.current = false;
      if (!local.ready) setQueued(false);
    }
  }, [local.progress, local.ready]);

  const copyMd = async () => {
    try {
      await navigator.clipboard.writeText(showSummary && summary ? summary : await api.getMarkdown(s.id));
      toast(t("sessions.toast.markdownCopied"), "info");
    } catch (e) {
      toast(errMsg(e));
    }
  };

  const seek = (at: number) => player.current?.seek(at);
  const regions = useMemo(() => {
    if (!transcript) return [];
    const idx = Object.fromEntries(transcript.speakers.map((sp, i) => [sp.id, i]));
    const name = Object.fromEntries(transcript.speakers.map((sp) => [sp.id, sp.name]));
    return transcript.segments.map((g) => ({ start: g.start, end: g.end, color: speakerColor(idx[g.speaker] ?? 0), label: name[g.speaker] ?? "?" }));
  }, [transcript]);

  return (
    <div className="mx-auto max-w-4xl px-4 py-6 sm:px-8 sm:py-8">
      <button onClick={onBack} className="mb-4 flex items-center gap-1 text-sm text-muted hover:text-fg md:hidden">
        <ChevronLeft size={16} /> {t("sessions.back")}
      </button>
      <div className="flex items-start gap-2 sm:gap-4">
        <div className="min-w-0 flex-1">
          {editing ? (
            <div className="flex gap-2">
              <Input autoFocus value={title} onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => e.key === "Enter" && saveTitle()} onBlur={saveTitle} className="text-lg" />
              <Button onClick={saveTitle}>
                <Check size={16} />
              </Button>
            </div>
          ) : (
            <h1 className="group flex items-center gap-2 text-xl font-bold sm:text-2xl">
              <span className="truncate">{s.title}</span>
              <button onClick={() => setEditing(true)} className="text-muted opacity-0 transition group-hover:opacity-100 hover:text-fg">
                <Pencil size={16} />
              </button>
            </h1>
          )}
          <div className="mt-2 flex flex-wrap items-center gap-4 text-sm text-muted">
            <span className="flex items-center gap-1.5"><Clock size={14} /> {fmtDate(s.created_at)} · {fmtDuration(s.duration_s)}</span>
            <span className="flex flex-wrap items-center gap-1.5">
              {s.tracks.map((tr) => (
                <span key={tr.id} title={tr.issues?.length ? `${t("sessions.captureIssues")}\n${tr.issues.join("\n")}` : undefined} className="flex items-center gap-1 rounded-md bg-panel-2 px-2 py-0.5 text-xs text-zinc-300">
                  <TrackIcon kind={tr.kind} exe={tr.exe} size={13} /> {tr.label}
                  {!!tr.issues?.length && <TriangleAlert size={12} className="text-amber-400" />}
                </span>
              ))}
            </span>
          </div>
        </div>
        <Button variant="ghost" onClick={() => revealItemInDir(s.mix ? join(s.dir, s.mix) : s.dir).catch((e) => toast(errMsg(e)))} title={t("sessions.openFolder")}>
          <FolderOpen size={17} />
        </Button>
        <Button variant="ghost" onClick={remove} title={t("sessions.delete")}>
          <Trash2 size={17} />
        </Button>
      </div>

      {s.interrupted && (
        <Card className="mt-6 border-amber-500/30">
          <div className="flex items-center gap-3 text-sm text-amber-200">
            <LifeBuoy size={18} />
            <span className="flex-1" title={t("sessions.interruptedHint")}>{t("sessions.interrupted")}</span>
            <Button onClick={() => api.recoverSession(s.id).then(refresh).catch((e) => toast(errMsg(e)))}>{t("sessions.recover")}</Button>
          </div>
        </Card>
      )}

      {finalizing && (
        <Card className="mt-6">
          <div className="mb-3 flex items-center gap-2 text-sm">
            <Loader2 size={16} className="animate-spin text-violet-300" /> {t("sessions.encoding", { pct: Math.round((jobs.finalize[s.id] ?? 0) * 100) })}
          </div>
          <ProgressBar value={jobs.finalize[s.id] ?? 0} />
        </Card>
      )}

      {s.status === "failed" && (
        <Card className="mt-6 border-red-500/30">
          <p className="selectable text-sm text-red-300">{s.error ?? t("sessions.unknownError")}</p>
          <Button className="mt-3" onClick={() => api.recoverSession(s.id).then(refresh).catch((e) => toast(errMsg(e)))}>{t("sessions.retryEncoding")}</Button>
        </Card>
      )}

      {s.status === "ready" && s.mix && (
        <>
          <Card className="mt-6">
            <AudioPlayer
              ref={player}
              src={convertFileSrc(join(s.dir, s.mix))}
              path={join(s.dir, s.mix)}
              regions={regions}
              onTime={(t) => setPlayTime(Math.floor(t * 4) / 4)}
              onReveal={() => revealItemInDir(join(s.dir, s.mix!)).catch((e) => toast(errMsg(e)))}
            />
          </Card>

          {transcript && claude && (claude.cli || claude.desktop) && (
            <ClaudePanel
              claude={claude}
              settings={settings}
              updateSettings={updateSettings}
              toast={toast}
              hasSummary={!!summary}
              summarizing={sjob}
              onSummarize={summarize}
              onDiscuss={openChat}
            />
          )}

          <Card
            className="mt-5"
            title={
              summary || sjob ? (
                <Tabs
                  value={showSummary ? "summary" : "text"}
                  onChange={setView}
                  options={[
                    { value: "summary", label: t("sessions.view.summary"), icon: <ClaudeLogo size={14} /> },
                    { value: "text", label: t("sessions.view.text"), icon: <AlignLeft size={14} /> },
                  ]}
                />
              ) : (
                t("sessions.transcription")
              )
            }
            icon={summary || sjob ? undefined : <Sparkles size={16} className="text-violet-300" />}
            actions={
              transcript && (
                <>
                  <Button variant="ghost" className="px-2.5" onClick={copyMd} title={t("sessions.copy")}><Copy size={16} /></Button>
                  <Button variant="ghost" className="px-2.5" onClick={() => openPath(join(s.dir, showSummary && summary ? "summary.md" : "transcript.md")).catch((e) => toast(errMsg(e)))} title=".md"><FileText size={16} /></Button>
                  {!showControls && (
                    <Button variant="ghost" className="px-2.5" onClick={() => setRedo(true)} title={t("sessions.retranscribe")}><RotateCcw size={16} /></Button>
                  )}
                </>
              )
            }
          >
            {showControls && (
            <div className="flex flex-wrap items-center gap-2">
              {engines.length > 1 && (
                <Select
                  value={engine}
                  onChange={(v) => setEngine(v)}
                  disabled={!!tjob}
                  className="min-w-0 flex-1 sm:max-w-64"
                  options={engines.map((e) => ({ value: e.id, label: e.label, icon: e.id === "local" ? <Cpu size={16} className="text-violet-300" /> : <EngineLogo engine={e.id} />, hint: isCloud(e.id) ? `${settings[`${e.id}_model`]} · ${e.hint}` : e.id === "local" && localHint ? localHint : e.hint }))}
                />
              )}
              {engines.length <= 1 && localHint && <span className="text-xs text-muted">{localHint}</span>}
              {SPEAKER_ENGINES.includes(engine) && <SpeakerStepper value={speakers} onChange={setSpeakers} disabled={!!tjob} />}
              <Button
                variant="primary"
                onClick={transcribe}
                disabled={!!tjob || queued}
                className="ml-auto"
                title={needsModel && local.active ? t("sessions.downloadFirst", { model: local.active.label, size: fmtSize(local.active.size_mb) }) : t("sessions.transcribeHint")}
              >
                {tjob || queued ? <Loader2 size={15} className="animate-spin" /> : <Sparkles size={15} />}
                {queued
                  ? t("sessions.waitingModel")
                  : needsModel && local.active
                    ? <>{t("sessions.transcribe")} <span className="rounded bg-white/15 px-1.5 text-[11px]">+{fmtSize(local.active.size_mb)}</span></>
                    : transcript
                      ? t("sessions.retranscribe")
                      : t("sessions.transcribe")}
              </Button>
            </div>
            )}

            {engine === "local" && local.progress && <LocalSetupPrompt engine={local} className="mt-3" />}

            {estimate && isCloud(engine) && !tjob && (
              <div className="mt-3 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted">
                <CircleDollarSign size={14} className="text-amber-300" />
                <span className="font-semibold text-fg">~{fmtUsd(estimate.usd)}</span>
                <span>
                  {t("sessions.estimate", { n: estimate.tracks, min: estimate.minutes / Math.max(1, estimate.tracks) < 1 ? "<1" : Math.round(estimate.minutes / estimate.tracks), rate: estimate.rate_per_min.toLocaleString(locale(), { minimumFractionDigits: 4, maximumFractionDigits: 4 }) })}
                </span>
              </div>
            )}
            {transcript?.cost && (
              <div className="mt-2 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted">
                <CircleDollarSign size={14} className="text-emerald-300" />
                {t("sessions.actualCost")} <span className="font-semibold text-emerald-300">{fmtUsd(transcript.cost.usd)}</span>
                <span>({transcript.cost.billed_minutes.toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 })} min, {transcript.cost.basis}, {transcript.engine})</span>
              </div>
            )}

            {transcript?.stats && showControls && !tjob && <RunStatsLine s={transcript.stats} />}

            {tjob && (
              <div className="mt-4">
                <div className="mb-2 flex justify-between text-xs text-muted">
                  <span>{tjob.stage}</span>
                  <span>{t("sessions.percent", { pct: Math.round(tjob.progress * 100) })}</span>
                </div>
                <ProgressBar value={tjob.progress} />
              </div>
            )}

            <AnimatePresence mode="wait" initial={false}>
              {transcript && showSummary ? (
                <motion.div key="summary" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -4 }} transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }} className="mt-5">
                  {sjob && !summary ? (
                    <div className="space-y-3 py-2" title={t("claude.summarizing")}>
                      {[92, 100, 76, 0, 40, 88, 70].map((w, i) =>
                        w ? <div key={i} className="h-3 animate-pulse rounded-full bg-claude/15" style={{ width: `${w}%`, animationDelay: `${i * 90}ms` }} /> : <div key={i} className="h-2" />,
                      )}
                    </div>
                  ) : (
                    <Markdown text={summary ?? ""} className={cx("selectable", sjob && "opacity-50")} />
                  )}
                </motion.div>
              ) : transcript ? (
                <motion.div key="text" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -4 }} transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}>
                  <TranscriptView id={s.id} transcript={transcript} setTranscript={setTranscript} onSeek={seek} toast={toast} time={playTime} />
                </motion.div>
              ) : null}
            </AnimatePresence>

          </Card>
        </>
      )}
    </div>
  );
}

function Tabs<T extends string>({ value, onChange, options }: { value: T; onChange: (v: T) => void; options: { value: T; label: string; icon: React.ReactNode }[] }) {
  return (
    <div className="flex rounded-xl border border-line bg-bg p-0.5">
      {options.map((o) => (
        <button key={o.value} onClick={() => onChange(o.value)} className={cx("relative isolate flex items-center gap-1.5 rounded-[10px] px-3 py-1.5 text-sm font-medium transition-colors", value === o.value ? "text-fg" : "text-muted hover:text-fg")}>
          {value === o.value && <motion.span layoutId="transcript-tab" transition={{ type: "spring", stiffness: 500, damping: 40 }} className="absolute inset-0 -z-10 rounded-[10px] bg-panel-2 ring-1 ring-accent/40" />}
          {o.icon} {o.label}
        </button>
      ))}
    </div>
  );
}

// Same hues as PALETTE, from the --spk-* variables in styles.css (darker in light themes).
const speakerColor = (i: number) => `var(--spk-${i % 8})`;
const PALETTE = ["text-violet-300", "text-pink-300", "text-sky-300", "text-emerald-300", "text-amber-300", "text-orange-300", "text-teal-300", "text-fuchsia-300"];

function TranscriptView({ id, transcript, setTranscript, onSeek, toast, time = -1 }: {
  /** Playback position in seconds: the current turn is highlighted. */
  time?: number;
  id: string;
  transcript: Transcript;
  setTranscript: (t: Transcript) => void;
  onSeek: (t: number) => void;
  toast: (t: string) => void;
}) {
  useT();
  const color = useMemo(() => Object.fromEntries(transcript.speakers.map((sp, i) => [sp.id, PALETTE[i % PALETTE.length]])), [transcript.speakers]);
  const names = useMemo(() => Object.fromEntries(transcript.speakers.map((sp) => [sp.id, sp.name])), [transcript.speakers]);

  // Merges consecutive same-speaker segments (gap < 2 s), like the Markdown export.
  const turns = useMemo(() => {
    const out: { start: number; end: number; speaker: string; text: string; langs: Set<string> }[] = [];
    for (const seg of transcript.segments) {
      const prev = out[out.length - 1];
      if (prev && prev.speaker === seg.speaker && seg.start - prev.end <= 2) {
        prev.text += " " + seg.text.trim();
        prev.end = Math.max(prev.end, seg.end);
        if (seg.lang) prev.langs.add(seg.lang);
      } else {
        out.push({ start: seg.start, end: seg.end, speaker: seg.speaker, text: seg.text.trim(), langs: new Set(seg.lang ? [seg.lang] : []) });
      }
    }
    return out;
  }, [transcript.segments]);

  const rename = async (speaker: string, name: string) => {
    if (!name.trim()) return;
    try {
      setTranscript(await api.renameSpeaker(id, speaker, name));
    } catch (e) {
      toast(errMsg(e));
    }
  };

  return (
    <div className="mt-5">
      <div className="mb-4 rounded-xl border border-line bg-bg p-3">
        <div className="mb-2 flex items-center gap-2 text-xs font-medium text-muted">
          <Users size={14} /> {t("sessions.speakers")}
        </div>
        <div className="flex flex-wrap gap-2">
          {transcript.speakers.map((sp) => (
            <SpeakerChip key={sp.id} name={sp.name} color={color[sp.id]} onRename={(n) => rename(sp.id, n)} />
          ))}
        </div>
      </div>
      <div className="selectable space-y-3.5">
        {turns.length === 0 && <p className="text-sm text-muted">{t("sessions.noSpeech")}</p>}
        {turns.map((turn, i) => (
          <div
            key={i}
            className={cx(
              "-mx-2 grid grid-cols-[52px_1fr] gap-2 rounded-lg px-2 py-0.5 text-[14.5px] leading-relaxed transition-colors duration-300 sm:grid-cols-[64px_1fr] sm:gap-3",
              time >= turn.start && time < (turns[i + 1]?.start ?? turn.end + 1) && "bg-accent/10",
            )}
          >
            <button onClick={() => onSeek(turn.start)} className="h-fit pt-0.5 text-left font-mono text-xs text-muted hover:text-violet-300" title={t("sessions.listenFrom")}>
              {fmtDuration(turn.start)}
            </button>
            <div>
              <span className={cx("mr-2 font-semibold", color[turn.speaker])}>{names[turn.speaker] ?? "?"}</span>
              {[...turn.langs].filter((l) => l && l !== "fr").map((l) => (
                <span key={l} className="mr-2 rounded bg-zinc-800 px-1 py-px align-middle text-[10px] uppercase text-zinc-400">{l}</span>
              ))}
              <span className="text-fg/90">{turn.text}</span>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

function SpeakerChip({ name, color, onRename }: { name: string; color: string; onRename: (n: string) => void }) {
  useT();
  const [edit, setEdit] = useState(false);
  const [v, setV] = useState(name);
  useEffect(() => setV(name), [name]);
  const commit = () => {
    setEdit(false);
    if (v.trim() && v !== name) onRename(v);
  };
  return edit ? (
    <input
      autoFocus
      value={v}
      onChange={(e) => setV(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") {
          setV(name);
          setEdit(false);
        }
      }}
      className="w-40 rounded-lg border border-accent bg-panel px-2.5 py-1 text-sm outline-none"
    />
  ) : (
    <button onClick={() => setEdit(true)} title={t("sessions.renameSpeaker")} className={cx("flex items-center gap-1.5 rounded-lg bg-panel-2 px-2.5 py-1 text-sm font-medium hover:ring-1 hover:ring-zinc-600", color)}>
      {name} <Pencil size={12} className="opacity-50" />
    </button>
  );
}
