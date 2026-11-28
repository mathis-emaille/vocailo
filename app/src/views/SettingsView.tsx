import { useEffect, useState } from "react";
import { Select } from "../components/Select";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, Server, Cloud, SlidersHorizontal, Loader2, Save, ChevronRight, Users } from "lucide-react";
import { api, EngineId, errMsg, Settings } from "../api";
import { Button, Card, Field, Input, Toggle } from "../components/ui";
import { LocalEngineCard } from "../components/LocalEngine";
import type { LocalEngine } from "../localEngine";

interface Props {
  settings: Settings;
  updateSettings: (s: Settings) => Promise<void> | void;
  toast: (t: string, kind?: "error" | "info") => void;
  engine: LocalEngine;
}

export default function SettingsView({ settings, updateSettings, toast, engine }: Props) {
  const [d, setD] = useState<Settings>(settings);
  const [recDir, setRecDir] = useState("");
  const [testing, setTesting] = useState<EngineId | null>(null);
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

  const test = async (engine: EngineId) => {
    if (dirty) await updateSettings(d);
    setTesting(engine);
    try {
      toast(await api.checkEngine(engine), "info");
    } catch (e) {
      toast(errMsg(e));
    } finally {
      setTesting(null);
    }
  };

  const TestBtn = ({ engine }: { engine: EngineId }) => (
    <Button variant="ghost" onClick={() => test(engine)} disabled={testing !== null}>
      {testing === engine ? <Loader2 size={15} className="animate-spin" /> : "Tester la connexion"}
    </Button>
  );

  return (
    <div className="mx-auto max-w-3xl px-4 py-6 pb-28 sm:px-8 sm:py-8">
      <h1 className="text-2xl font-bold">Réglages</h1>

      <Card className="mt-6" title="Général" icon={<SlidersHorizontal size={16} className="text-violet-300" />}>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <Field label="Votre nom" hint="Utilisé pour la piste micro dans les transcripts.">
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
          <Field label="Dossier des enregistrements" hint={d.recordings_dir ? undefined : `Par défaut : ${recDir}`}>
            <div className="flex gap-2">
              <Input value={d.recordings_dir} placeholder={recDir} onChange={(e) => set("recordings_dir", e.target.value)} />
              <Button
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
            <div className="text-sm font-medium">Mode PIP au démarrage d'un enregistrement</div>
            <div className="text-xs text-muted">La fenêtre se réduit en mini-lecteur flottant, toujours visible au-dessus de Discord.</div>
          </div>
          <Toggle checked={d.pip_on_record} onChange={(v) => set("pip_on_record", v)} />
        </div>
        <div className="mt-3 flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
          <div>
            <div className="text-sm font-medium">Conserver les WAV bruts</div>
            <div className="text-xs text-muted">Sans perte mais volumineux (~350 Mo/heure/piste). Sinon seuls les MP3 sont gardés.</div>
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
              <Users size={15} className="text-muted" /> Nombre d'interlocuteurs (facultatif)
            </div>
            <div className="mt-3 grid grid-cols-2 gap-3 sm:max-w-sm">
              <Field label="Min.">
                <Input type="number" min={1} placeholder="auto" value={d.min_speakers ?? ""} onChange={(e) => set("min_speakers", num(e.target.value))} />
              </Field>
              <Field label="Max.">
                <Input type="number" min={1} placeholder="auto" value={d.max_speakers ?? ""} onChange={(e) => set("max_speakers", num(e.target.value))} />
              </Field>
            </div>
            <p className="mt-2 text-xs text-muted">Aide à séparer les voix d'une même appli (vous n'êtes pas compté : votre micro est une piste à part). Laissez vide si vous ne savez pas.</p>
          </div>
        </LocalEngineCard>
      </div>

      <details className="group mt-5">
        <summary className="flex cursor-pointer list-none items-center gap-2 rounded-xl px-1 py-2 text-sm font-medium text-muted hover:text-zinc-200">
          <ChevronRight size={16} className="transition group-open:rotate-90" />
          Autres moteurs (serveur, API cloud)
        </summary>
      <Card className="mt-5" title="Serveur distant" icon={<Server size={16} className="text-sky-300" />} actions={<TestBtn engine="remote" />}>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <Field label="URL">
            <Input value={d.remote_url} onChange={(e) => set("remote_url", e.target.value)} placeholder="https://mon-serveur:8765" />
          </Field>
          <Field label="Jeton d'accès" hint="Valeur de TRANSCRIBER_TOKEN côté serveur.">
            <Input type="password" value={d.remote_token} onChange={(e) => set("remote_token", e.target.value)} />
          </Field>
        </div>
      </Card>

      <Card className="mt-5" title="API cloud" icon={<Cloud size={16} className="text-amber-300" />}>
        <div className="space-y-5">
          {(
            [
              ["deepgram", "Deepgram", "deepgram_key", "deepgram_model", "nova-3", "deepgram_price", "0.0052"],
              ["elevenlabs", "ElevenLabs", "elevenlabs_key", "elevenlabs_model", "scribe_v2", "elevenlabs_price", "0.0037"],
              ["openai", "OpenAI", "openai_key", "openai_model", "gpt-4o-transcribe-diarize", "openai_price", "auto"],
            ] as const
          ).map(([id, label, key, model, ph, price, pricePh]) => (
            <div key={id} className="grid grid-cols-1 items-end gap-3 border-b border-line pb-4 last:border-0 sm:grid-cols-2 lg:grid-cols-[1fr_190px_110px_auto] lg:border-0 lg:pb-0">
              <Field label={`Clé API ${label}`}>
                <Input type="password" value={d[key]} onChange={(e) => set(key, e.target.value)} />
              </Field>
              <Field label="Modèle">
                <Input value={d[model]} placeholder={ph} onChange={(e) => set(model, e.target.value)} />
              </Field>
              <Field label="Prix $/min">
                <Input
                  type="number"
                  step="0.0001"
                  min={0}
                  value={d[price] ?? ""}
                  placeholder={pricePh}
                  onChange={(e) => set(price, e.target.value.trim() === "" ? null : Math.max(0, parseFloat(e.target.value) || 0))}
                />
              </Field>
              <TestBtn engine={id} />
            </div>
          ))}
          <p className="text-xs text-muted">
            Prix vide = tarif par défaut (relevé en novembre 2026, à vérifier sur la page du fournisseur). Chaque piste est facturée séparément : un appel de 30 min avec micro + Discord = 60 min facturées.
          </p>
          <p className="text-xs text-muted">Les clés sont stockées en clair dans le dossier de configuration de l'application, sur ce PC uniquement.</p>
        </div>
      </Card>

      </details>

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
