import { useEffect, useState } from "react";
import { Select } from "../components/Select";
import { Info } from "../components/Tooltip";
import { setSoundsEnabled, sfx } from "../sfx";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, SlidersHorizontal, Save, Users } from "lucide-react";
import { api, Settings } from "../api";
import { ExternalEngines } from "../components/ExternalEngines";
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

interface Props {
  settings: Settings;
  updateSettings: (s: Settings) => Promise<void> | void;
  toast: (t: string, kind?: "error" | "info") => void;
  engine: LocalEngine;
}

export default function SettingsView({ settings, updateSettings, toast, engine }: Props) {
  const [d, setD] = useState<Settings>(settings);
  const [recDir, setRecDir] = useState("");
  const dirty = JSON.stringify(d) !== JSON.stringify(settings);

  useEffect(() => {
    api.recordingsDir().then(setRecDir);
  }, [settings.recordings_dir]);

  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => setD((x) => ({ ...x, [k]: v }));
  const num = (v: string) => (v.trim() === "" ? null : Math.max(1, parseInt(v, 10) || 1));

  const save = async () => {
    await updateSettings(d);
    toast("Réglages enregistrés", "info");
  };

  return (
    <div className="mx-auto max-w-3xl px-4 py-6 pb-28 sm:px-8 sm:py-8">
      <h1 className="text-2xl font-bold">Réglages</h1>

      <Card className="mt-6" title="Général" icon={<SlidersHorizontal size={16} className="text-violet-300" />}>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <Field label="Votre nom" hint="Nom de la piste micro dans les transcriptions">
            <Input value={d.user_name} onChange={(e) => set("user_name", e.target.value)} />
          </Field>
          <Field label="Qualité du MP3 final">
            <Select
              className="w-full"
              value={d.mix_bitrate}
              onChange={(v) => set("mix_bitrate", v)}
              options={[
                { value: 96, label: "96 kb/s", hint: "compact" },
                { value: 128, label: "128 kb/s", hint: "recommandé" },
                { value: 192, label: "192 kb/s", hint: "haute qualité" },
              ]}
            />
          </Field>
        </div>
        <div className="mt-4">
          <Field label="Dossier des enregistrements">
            <div className="flex gap-2">
              <Input value={d.recordings_dir} placeholder={recDir} onChange={(e) => set("recordings_dir", e.target.value)} />
              <Button
                title="Parcourir"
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
          <div>
            <div className="flex items-center gap-1.5 text-sm font-medium">
              Mini-fenêtre pendant l'enregistrement <Info>La fenêtre se réduit en mini-lecteur flottant, toujours au premier plan, au-dessus des autres fenêtres.</Info>
            </div>
          </div>
          <Toggle checked={d.pip_on_record} onChange={(v) => set("pip_on_record", v)} />
        </div>
        <div className="mt-3 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div className="flex items-center gap-1.5 text-sm font-medium">
            Sons <Info>Petits sons au démarrage et à l'arrêt d'un enregistrement, et quand une transcription est prête.</Info>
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
              Conserver les WAV <Info>Audio sans perte, mais volumineux (~350 Mo par heure et par piste). Sinon, seuls les MP3 sont gardés.</Info>
            </div>
          </div>
          <Toggle checked={d.keep_wav} onChange={(v) => set("keep_wav", v)} />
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
        >
          <div className="mt-4 rounded-xl border border-line bg-bg px-4 py-3">
            <div className="flex items-center gap-2 text-sm font-medium">
              <Users size={15} className="text-muted" /> Interlocuteurs
              <Info>{"Facultatif : aide à séparer plusieurs voix sur une même application.\nVous n'êtes pas compté (votre micro est une piste à part). Laissez vide si vous ne savez pas."}</Info>
            </div>
            <div className="mt-3 grid grid-cols-2 gap-3 sm:max-w-sm">
              <Field label="Min.">
                <Input type="number" min={1} placeholder="auto" value={d.min_speakers ?? ""} onChange={(e) => set("min_speakers", num(e.target.value))} />
              </Field>
              <Field label="Max.">
                <Input type="number" min={1} placeholder="auto" value={d.max_speakers ?? ""} onChange={(e) => set("max_speakers", num(e.target.value))} />
              </Field>
            </div>
          </div>
        </LocalEngineCard>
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

      {dirty && (
        <div className="fixed bottom-4 left-1/2 z-40 flex w-max max-w-[calc(100vw-2rem)] -translate-x-1/2 flex-wrap items-center justify-center gap-3 rounded-2xl border border-line bg-panel-2/95 px-4 py-3 shadow-2xl backdrop-blur">
          <span className="text-sm text-zinc-300">Modifications non enregistrées</span>
          <Button variant="ghost" onClick={() => setD(settings)}>Annuler</Button>
          <Button variant="primary" onClick={save}>
            <Save size={15} /> Enregistrer
          </Button>
        </div>
      )}
    </div>
  );
}
