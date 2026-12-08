import { useEffect, useState } from "react";
import { Select } from "../components/Select";
import { Info } from "../components/Tooltip";
import { setSoundsEnabled, sfx } from "../sfx";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, Palette, SlidersHorizontal, Save } from "lucide-react";
import { motion } from "motion/react";
import { LANGS, useT } from "../i18n";
import { isBlur, THEMES, type Theme } from "../theme";
import { api, fmtSize, Settings } from "../api";
import { ExternalEngines } from "../components/ExternalEngines";
import { ClaudeCard } from "../components/ClaudeCard";
import { Button, Card, Field, Input, Toggle } from "../components/ui";
import { LocalEngineCard } from "../components/LocalEngine";
import type { LocalEngine } from "../localEngine";

const EXTERNAL_FIELDS = [
  "remote_url", "remote_token",
  "deepgram_key", "deepgram_model", "deepgram_price",
  "elevenlabs_key", "elevenlabs_model", "elevenlabs_price",
  "openai_key", "openai_model", "openai_price",
] as const satisfies readonly (keyof Settings)[];

const pick = (s: Settings, keys: readonly (keyof Settings)[]): Partial<Settings> => Object.fromEntries(keys.map((k) => [k, s[k]]));

/** Couleurs fixes des aperçus : chaque tuile montre son thème, quel que soit le thème courant. */
const PREVIEW: Record<Theme, { bg: string; panel: string; line: string; fg: string }> = {
  dark: { bg: "#0b0b10", panel: "#1a1a24", line: "#262633", fg: "#e8e8f0" },
  light: { bg: "#f5f5f8", panel: "#ffffff", line: "#dedee7", fg: "#17171f" },
  "blur-dark": { bg: "rgba(10, 10, 15, 0.55)", panel: "rgba(40, 40, 54, 0.6)", line: "rgba(255, 255, 255, 0.12)", fg: "#e8e8f0" },
  "blur-light": { bg: "rgba(245, 245, 248, 0.55)", panel: "rgba(255, 255, 255, 0.7)", line: "rgba(0, 0, 0, 0.1)", fg: "#17171f" },
};

/** Mini maquette d'un thème : fond, panneau, ligne d'accent. Les thèmes flous laissent voir un fond coloré. */
function ThemePreview({ theme }: { theme: Theme }) {
  const c = PREVIEW[theme];
  return (
    <div className="relative h-14 w-full overflow-hidden rounded-lg" style={{ boxShadow: `inset 0 0 0 1px ${c.line}` }}>
      {isBlur(theme) && <div className="absolute inset-0" style={{ background: "linear-gradient(135deg, #38bdf8, #a855f7 50%, #f97316)" }} />}
      <div className="absolute inset-0 flex gap-1 p-1.5" style={{ background: c.bg, backdropFilter: isBlur(theme) ? "blur(6px)" : undefined }}>
        <div className="w-3 rounded-sm" style={{ background: c.panel }} />
        <div className="flex flex-1 flex-col gap-1 rounded-sm p-1" style={{ background: c.panel }}>
          <div className="h-1 w-3/5 rounded-full" style={{ background: c.fg, opacity: 0.7 }} />
          <div className="h-1 w-2/5 rounded-full bg-gradient-to-r from-accent to-accent-2" />
          <div className="h-1 w-4/5 rounded-full" style={{ background: c.fg, opacity: 0.25 }} />
        </div>
      </div>
    </div>
  );
}

interface Props {
  settings: Settings;
  updateSettings: (s: Settings) => Promise<boolean>;
  toast: (t: string, kind?: "error" | "info") => void;
  engine: LocalEngine;
}

export default function SettingsView({ settings, updateSettings, toast, engine }: Props) {
  const t = useT();
  const [d, setD] = useState<Settings>(settings);
  const [recDir, setRecDir] = useState("");
  const dirty = JSON.stringify(d) !== JSON.stringify(settings);

  useEffect(() => {
    api.recordingsDir().then(setRecDir);
  }, [settings.recordings_dir]);

  // Le thème peut aussi changer depuis la barre de titre : le brouillon suit.
  useEffect(() => {
    setD((x) => ({ ...x, theme: settings.theme, language: settings.language }));
  }, [settings.theme, settings.language]);

  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => setD((x) => ({ ...x, [k]: v }));

  const save = async () => {
    await updateSettings(d);
    toast(t("engines.settings.saved"), "info");
  };

  // Thème et langue : enregistrés tout de suite (App.tsx les applique), sans passer par la barre.
  const saveNow = <K extends "theme" | "language">(k: K, v: Settings[K]) => {
    setD((x) => ({ ...x, [k]: v }));
    return updateSettings({ ...settings, [k]: v });
  };

  return (
    <div className="mx-auto max-w-3xl px-4 py-6 pb-28 sm:px-8 sm:py-8">
      <h1 className="text-2xl font-bold">{t("engines.settings.title")}</h1>

      <Card className="mt-6" title={t("appearance.title")} icon={<Palette size={16} className="text-violet-300" />}>
        <Field label={t("appearance.theme")}>
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            {THEMES.map((th) => {
              const active = settings.theme === th;
              return (
                <button
                  key={th}
                  onClick={() => saveNow("theme", th)}
                  title={isBlur(th) ? t("theme.blurHint") : undefined}
                  aria-pressed={active}
                  className="group relative rounded-xl p-1.5 text-left"
                >
                  {active && (
                    <motion.span
                      layoutId="theme-ring"
                      className="absolute inset-0 rounded-xl ring-2 ring-accent"
                      transition={{ type: "spring", stiffness: 500, damping: 35 }}
                    />
                  )}
                  <span className="block transition group-hover:scale-[1.03]">
                    <ThemePreview theme={th} />
                  </span>
                  <span className={`mt-1.5 flex items-center justify-center gap-1 text-xs ${active ? "font-medium text-fg" : "text-muted"}`}>
                    {t(`theme.${th}`)}
                    {th === "blur-light" && <Info>{t("theme.blurHint")}</Info>}
                  </span>
                </button>
              );
            })}
          </div>
        </Field>
        <div className="mt-4 sm:max-w-xs">
          <Field label={t("appearance.language")}>
            <Select className="w-full" value={settings.language} onChange={(v) => saveNow("language", v)} options={LANGS.map((l) => ({ value: l.id as string, label: l.label }))} />
          </Field>
        </div>
      </Card>

      <Card className="mt-5" title={t("engines.settings.general")} icon={<SlidersHorizontal size={16} className="text-violet-300" />}>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <Field label={t("engines.settings.userName")} hint={t("engines.settings.userNameHint")}>
            <Input value={d.user_name} onChange={(e) => set("user_name", e.target.value)} />
          </Field>
          <Field label={t("engines.settings.mp3Quality")}>
            <Select
              className="w-full"
              value={d.mix_bitrate}
              onChange={(v) => set("mix_bitrate", v)}
              options={[
                { value: 96, label: "96 kb/s", hint: t("engines.settings.compact") },
                { value: 128, label: "128 kb/s", hint: t("engines.settings.recommended") },
                { value: 192, label: "192 kb/s", hint: t("engines.settings.highQuality") },
              ]}
            />
          </Field>
        </div>
        <div className="mt-4">
          <Field label={t("engines.settings.recDir")}>
            <div className="flex gap-2">
              <Input value={d.recordings_dir} placeholder={recDir} onChange={(e) => set("recordings_dir", e.target.value)} />
              <Button
                title={t("engines.settings.browse")}
                onClick={async () => {
                  const p = await open({ directory: true, defaultPath: recDir });
                  if (typeof p === "string") set("recordings_dir", p);
                }}
              >
                <FolderOpen size={16} />
              </Button>
            </div>
          </Field>
        </div>
        <div className="mt-4 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div className="flex items-center gap-1.5 text-sm font-medium">
            {t("engines.settings.autostart")} <Info>{t("engines.settings.autostartHint")}</Info>
          </div>
          <Toggle checked={d.autostart} onChange={(v) => set("autostart", v)} />
        </div>
        <div className="mt-3 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div>
            <div className="flex items-center gap-1.5 text-sm font-medium">
              {t("engines.settings.pip")} <Info>{t("engines.settings.pipHint")}</Info>
            </div>
          </div>
          <Toggle checked={d.pip_on_record} onChange={(v) => set("pip_on_record", v)} />
        </div>
        <div className="mt-3 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div className="flex items-center gap-1.5 text-sm font-medium">
            {t("engines.settings.sounds")} <Info>{t("engines.settings.soundsHint")}</Info>
          </div>
          <Toggle
            checked={d.sounds}
            onChange={(v) => {
              set("sounds", v);
              setSoundsEnabled(v);
              if (v) sfx.start();
            }}
          />
        </div>
        <div className="mt-3 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div>
            <div className="flex items-center gap-1.5 text-sm font-medium">
              {t("engines.settings.keepWav")} <Info>{t("engines.settings.keepWavHint", { size: fmtSize(350) })}</Info>
            </div>
          </div>
          <Toggle checked={d.keep_wav} onChange={(v) => set("keep_wav", v)} />
        </div>
        <div className="mt-3 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div className="flex items-center gap-1.5 text-sm font-medium">
            {t("engines.settings.telemetry")} <Info>{t("engines.settings.telemetryHint")}</Info>
          </div>
          <Toggle checked={d.telemetry} onChange={(v) => set("telemetry", v)} />
        </div>
      </Card>

      <div className="mt-5">
        <LocalEngineCard
          engine={engine}
          settings={settings}
          // Choix du modèle / GPU : appliqué tout de suite, sans passer par la barre d'enregistrement.
          updateSettings={(n) => {
            setD((x) => ({ ...x, local_model: n.local_model, local_use_gpu: n.local_use_gpu }));
            return updateSettings({ ...settings, local_model: n.local_model, local_use_gpu: n.local_use_gpu });
          }}
        />
      </div>

      <div className="mt-5">
        <ExternalEngines
          settings={settings}
          toast={toast}
          // Enregistré tout de suite : on ne touche qu'aux champs des moteurs externes du brouillon.
          updateSettings={(n) => {
            const patch = pick(n, EXTERNAL_FIELDS);
            setD((x) => ({ ...x, ...patch }));
            return updateSettings({ ...settings, ...patch });
          }}
        />
      </div>

      <div className="mt-5">
        <ClaudeCard
          settings={settings}
          toast={toast}
          // Applied right away, like the engine cards.
          updateSettings={(n) => {
            setD((x) => ({ ...x, claude_desktop_access: n.claude_desktop_access }));
            return updateSettings({ ...settings, claude_desktop_access: n.claude_desktop_access });
          }}
        />
      </div>

      {dirty && (
        <div className="fixed bottom-4 left-1/2 z-40 flex w-max max-w-[calc(100vw-2rem)] -translate-x-1/2 flex-wrap items-center justify-center gap-3 rounded-2xl border border-line bg-panel-2/95 px-4 py-3 shadow-2xl backdrop-blur">
          <span className="text-sm text-zinc-300">{t("engines.settings.unsaved")}</span>
          <Button variant="ghost" onClick={() => setD(settings)}>{t("engines.settings.cancel")}</Button>
          <Button variant="primary" onClick={save}>
            <Save size={15} /> {t("engines.settings.save")}
          </Button>
        </div>
      )}
    </div>
  );
}
