import { invoke } from "@tauri-apps/api/core";
import { getLang, locale, t } from "./i18n";

export type EngineId = "local" | "remote" | "deepgram" | "elevenlabs" | "openai";

const ENGINE_IDS: EngineId[] = ["local", "remote", "deepgram", "elevenlabs", "openai"];

export function engineLabel(id: EngineId): string {
  return id === "local" ? t("engines.local") : id === "remote" ? t("engines.remote") : { deepgram: "Deepgram", elevenlabs: "ElevenLabs", openai: "OpenAI" }[id];
}

export function engineHint(id: EngineId): string {
  return id === "local" ? t("engines.localHint") : id === "remote" ? t("engines.remoteHint") : t("engines.cloud");
}

/** `label` and `hint` are getters, translated when read. */
export const ENGINES: { readonly id: EngineId; readonly label: string; readonly hint: string }[] = ENGINE_IDS.map((id) => ({
  id,
  get label() {
    return engineLabel(id);
  },
  get hint() {
    return engineHint(id);
  },
}));

export interface Settings {
  recordings_dir: string;
  user_name: string;
  favorite_apps: string[];
  mic_enabled: boolean;
  mic_device_id: string | null;
  keep_wav: boolean;
  mix_bitrate: number;
  pip_on_record: boolean;
  sounds: boolean;
  theme: string;
  language: string;
  dictation_enabled: boolean;
  dictation_hold: string;
  dictation_toggle: string;
  dictation_hold_on: boolean;
  dictation_toggle_on: boolean;
  dictation_retention_min: number;
  dictation_restore_clipboard: boolean;
  dictation_duck: boolean;
  dictation_duck_level: number;
  dictation_mute_keys: string;
  /** Exe of the voice app; empty: the shortcut is always pressed. */
  dictation_mute_app: string;
  /** Empty: the recording mic. "default": the system default. Otherwise a device id. */
  dictation_mic: string;
  dictation_engine: string;
  dictation_local_model: string;
  local_model: string;
  local_use_gpu: boolean;
  remote_url: string;
  remote_token: string;
  deepgram_key: string;
  deepgram_model: string;
  elevenlabs_key: string;
  elevenlabs_model: string;
  openai_key: string;
  openai_model: string;
  deepgram_price: number | null;
  elevenlabs_price: number | null;
  openai_price: number | null;
  autostart: boolean;
  /** Vocailo's MCP server declared in Claude Desktop. */
  claude_desktop_access: boolean;
  /** Empty: same as `language`. */
  ai_language: string;
  telemetry: boolean;
  install_id: string;
}

export type CloudEngine = "deepgram" | "elevenlabs" | "openai";
export const isCloud = (e: EngineId): e is CloudEngine => e === "deepgram" || e === "elevenlabs" || e === "openai";

/** Connected once credentials are filled in (they are checked when connecting). */
export const isConnected = (s: Settings, e: EngineId): boolean =>
  e === "local" || (e === "remote" ? !!s.remote_url.trim() : !!s[`${e}_key`].trim());

export const availableEngines = (s: Settings) => ENGINES.filter((e) => isConnected(s, e.id));

export interface Cost {
  usd: number;
  billed_minutes: number;
  basis: string;
}

export interface Estimate {
  usd: number;
  rate_per_min: number;
  minutes: number;
  tracks: number;
  model: string;
}

export interface Gpu {
  name: string;
  vendor: string;
  vram_mb: number;
  integrated: boolean;
}

export interface Hardware {
  gpus: Gpu[];
  threads: number;
  ram_mb: number;
  gpu_build: boolean;
}

export interface LocalModel {
  id: string;
  label: string;
  description: string;
  file: string;
  size_mb: number;
  vram_mb: number;
  installed: boolean;
  recommended: boolean;
}

export interface EngineInfo {
  model: string | null;
  gpu: boolean;
  model_mb: number;
  in_use: boolean;
  /** Seconds before automatic unload. */
  expires_in: number | null;
  vram: { gpu: string; total_mb: number; app_mb: number; budget_mb: number } | null;
}

export interface LocalStatus {
  hardware: Hardware;
  recommended: string;
  reason: string;
  active: string;
  models: LocalModel[];
  downloading: string | null;
  models_dir: string;
}

export interface DownloadProgress {
  id: string;
  received: number;
  total: number;
}

export function fmtSize(mb: number): string {
  const fr = getLang() === "fr";
  if (mb >= 1000) {
    const n = new Intl.NumberFormat(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(mb / 1024);
    return `${n} ${fr ? "Go" : "GB"}`;
  }
  return `${new Intl.NumberFormat(locale()).format(Math.round(mb))} ${fr ? "Mo" : "MB"}`;
}

export function fmtUsd(v: number): string {
  return v < 0.01 && v > 0 ? `${v.toFixed(4)} $` : `${v.toFixed(v < 1 ? 3 : 2)} $`;
}

export interface AudioApp {
  exe: string;
  name: string;
  active: boolean;
  running: boolean;
}

export interface InputDevice {
  id: string;
  name: string;
  is_default: boolean;
}

export type SourceSpec =
  | { kind: "mic"; device_id: string | null }
  | { kind: "app"; exe: string; name: string }
  | { kind: "system" };

export interface TrackStatus {
  id: string;
  kind: string;
  label: string;
  exe: string | null;
  level: number;
  error: string | null;
  /** Plays according to Windows but nothing is captured, even after a restart. */
  silent: boolean;
}

export interface RecordStatus {
  id: string;
  title: string;
  elapsed: number;
  tracks: TrackStatus[];
}

export interface TrackMeta {
  id: string;
  kind: string;
  label: string;
  exe?: string;
  wav: string;
  mp3: string | null;
  error: string | null;
  /** Timestamped capture problems met while recording. */
  issues?: string[];
}

/** `cli` is the Claude Code CLI path. */
export interface ClaudeStatus {
  cli: string | null;
  desktop: boolean;
}

export interface SessionMeta {
  id: string;
  title: string;
  created_at: string;
  status: "recording" | "finalizing" | "ready" | "failed";
  duration_s: number;
  tracks: TrackMeta[];
  mix: string | null;
  transcript: { engine: string; created_at: string } | null;
  error: string | null;
  dir: string;
  interrupted: boolean;
}

export interface Speaker {
  id: string;
  name: string;
  track: string;
}

export interface Segment {
  start: number;
  end: number;
  speaker: string;
  text: string;
  lang: string | null;
}

export interface Transcript {
  engine: string;
  created_at: string;
  speakers: Speaker[];
  segments: Segment[];
  cost: Cost | null;
  stats: RunStats | null;
}

/** Local transcription stage times, model already loaded. */
export interface Stages {
  decode_ms: number;
  regions_ms: number;
  whisper_ms: number;
}

export interface RunStats {
  elapsed_ms: number;
  audio_s: number;
  gpu: boolean | null;
  load_ms: number | null;
  stages: Stages | null;
  words: number;
}

export interface StatsAgg {
  runs: number;
  audio_s: number;
  words: number;
  stages: Stages;
  /** Seconds of audio per second of compute. */
  speed: number;
  words_per_s: number;
  latency_ms: number | null;
}

export interface Bench {
  at: string;
  model: string;
  gpu: boolean;
  /** "sample", "session:<id>" or "dictation:<id>". */
  source: string;
  source_label: string;
  load_ms: number;
  /** Warmup pass before the measure, not counted. */
  warmup_ms: number;
  audio_s: number;
  words: number;
  stages: Stages;
  text: string;
}

export interface ModelStats {
  model: string;
  gpu: boolean;
  loads: number;
  load_ms: number | null;
  session: StatsAgg | null;
  dictation: StatsAgg | null;
  benches: Bench[];
}

export const stagesTotal = (s: Stages) => s.decode_ms + s.regions_ms + s.whisper_ms;

export interface DictationEntry {
  id: string;
  created_at: string;
  duration_s: number;
  status: "recording" | "transcribing" | "done" | "failed";
  text: string;
  error: string | null;
  mode: "hold" | "toggle";
  interrupted: boolean;
}

/** Payload of the `dictation` event. */
export interface DictationEvent {
  phase: "starting" | "listening" | "transcribing" | "done" | "empty" | "cancelled" | "error" | "hidden";
  /** Empty on level updates: keep the previous mode. */
  mode: "" | "hold" | "toggle";
  elapsed: number;
  level: number;
  text: string;
  error: string | null;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  recordingsDir: () => invoke<string>("recordings_dir"),
  appIcon: (exe: string) => invoke<string | null>("app_icon", { exe }),
  listAudioApps: () => invoke<AudioApp[]>("list_audio_apps"),
  listInputDevices: () => invoke<InputDevice[]>("list_input_devices"),
  startRecording: (sources: SourceSpec[], title: string) =>
    invoke<{ id: string; warnings: string[] }>("start_recording", { sources, title }),
  recordStatus: () => invoke<RecordStatus | null>("record_status"),
  stopRecording: () => invoke<SessionMeta>("stop_recording"),
  listSessions: () => invoke<SessionMeta[]>("list_sessions"),
  recoverSession: (id: string) => invoke<void>("recover_session", { id }),
  importAudio: (path: string) => invoke<SessionMeta>("import_audio", { path }),
  renameSession: (id: string, title: string) => invoke<SessionMeta>("rename_session", { id, title }),
  deleteSession: (id: string) => invoke<void>("delete_session", { id }),
  checkEngine: (engine: EngineId, draft?: Settings) => invoke<string>("check_engine", { engine, draft }),
  listModels: (engine: EngineId, draft?: Settings) => invoke<string[]>("list_models", { engine, draft }),
  estimateCost: (id: string, engine: EngineId) => invoke<Estimate | null>("estimate_cost", { id, engine }),
  transcribe: (id: string, engine: EngineId, speakers: number | null) => invoke<void>("transcribe_session", { id, engine, speakers }),
  getTranscript: (id: string) => invoke<Transcript | null>("get_transcript", { id }),
  renameSpeaker: (id: string, speaker: string, name: string) =>
    invoke<Transcript>("rename_speaker", { id, speaker, name }),
  getMarkdown: (id: string) => invoke<string>("get_markdown", { id }),
  claudeStatus: () => invoke<ClaudeStatus>("claude_status"),
  getSummary: (id: string) => invoke<string | null>("get_summary", { id }),
  summarize: (id: string) => invoke<void>("summarize_session", { id }),
  openClaudeChat: (id: string) => invoke<void>("open_claude_chat", { id }),
  summarizeInDesktop: (id: string) => invoke<void>("summarize_in_desktop", { id }),
  waveform: (path: string, bins: number) => invoke<number[]>("waveform", { path, bins }),
  localStatus: () => invoke<LocalStatus>("local_status"),
  downloadModel: (id: string) => invoke<void>("download_model", { id }),
  cancelDownload: () => invoke<void>("cancel_download"),
  deleteModel: (id: string) => invoke<void>("delete_model", { id }),
  engineInfo: () => invoke<EngineInfo>("engine_info"),
  unloadModel: () => invoke<void>("unload_model"),
  modelStats: () => invoke<ModelStats[]>("model_stats"),
  clearStats: () => invoke<void>("clear_stats"),
  benchmarkModel: (id: string, source: string) => {
    const [kind, sid] = source.split(":");
    return invoke<Bench>("benchmark_model", { id, source: sid ? { kind, id: sid } : { kind: "sample" } });
  },
  dictationList: () => invoke<DictationEntry[]>("dictation_list"),
  dictationDelete: (id: string) => invoke<void>("dictation_delete", { id }),
  dictationClear: () => invoke<void>("dictation_clear"),
  dictationRetry: (id: string) => invoke<DictationEntry>("dictation_retry", { id }),
  dictationToggle: () => invoke<void>("dictation_toggle"),
  detectMuteKeys: (exe: string) => invoke<string | null>("detect_mute_keys", { exe }),
  dictationShortcutConflicts: () => invoke<("hold" | "toggle")[]>("dictation_shortcut_conflicts"),
  dictationCancel: () => invoke<void>("dictation_cancel"),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
};

export function fmtDuration(s: number): string {
  const t = Math.max(0, Math.floor(s));
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const sec = t % 60;
  const pad = (n: number) => n.toString().padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(sec)}` : `${pad(m)}:${pad(sec)}`;
}

export function fmtDate(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" });
}

export function errMsg(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
