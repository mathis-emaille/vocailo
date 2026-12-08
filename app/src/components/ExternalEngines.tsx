import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Check, ChevronDown, ExternalLink, Loader2, Plug, PlugZap, Unplug } from "lucide-react";
import { EngineLogo } from "./Icons";
import { api, CloudEngine, EngineId, engineLabel, errMsg, isConnected, Settings } from "../api";
import { t, useT } from "../i18n";
import { useContextMenu } from "./ContextMenu";
import { Select } from "./Select";
import { Info } from "./Tooltip";
import { Badge, Button, Card, cx, Field, Input } from "./ui";

type External = Exclude<EngineId, "local">;

interface Provider {
  id: External;
  /** Point fort, affiché tant que le moteur n'est pas connecté (traduit à la lecture). */
  readonly pitch: string;
  /** Page où créer une clé API. */
  keyUrl?: string;
  defaultPrice?: string;
}

const PROVIDERS: Provider[] = [
  { id: "remote", get pitch() { return t("engines.api.pitchRemote"); } },
  { id: "deepgram", get pitch() { return t("engines.api.pitchDeepgram"); }, keyUrl: "https://console.deepgram.com/", defaultPrice: "0.0052" },
  { id: "elevenlabs", get pitch() { return t("engines.api.pitchElevenlabs"); }, keyUrl: "https://elevenlabs.io/app/settings/api-keys", defaultPrice: "0.0037" },
  { id: "openai", pitch: "gpt-4o-transcribe", keyUrl: "https://platform.openai.com/api-keys", defaultPrice: "auto" },
];

/** Champs à vider pour déconnecter un moteur. */
const clear = (s: Settings, id: External): Settings => (id === "remote" ? { ...s, remote_url: "", remote_token: "" } : { ...s, [`${id}_key`]: "" });

const ease = [0.22, 1, 0.36, 1] as const;

/**
 * Moteurs de transcription hors de ce PC. Facultatifs : chaque moteur se connecte (identifiants
 * vérifiés auprès du service) et n'apparaît dans la liste de transcription qu'une fois connecté.
 * Les changements sont enregistrés tout de suite, sans passer par la barre des Réglages.
 */
export function ExternalEngines({ settings, updateSettings, toast }: {
  settings: Settings;
  updateSettings: (s: Settings) => Promise<unknown> | void;
  toast: (t: string, kind?: "error" | "info") => void;
}) {
  const t = useT();
  const [open, setOpen] = useState<External | null>(null);
  const menu = useContextMenu();
  const connectedCount = PROVIDERS.filter((p) => isConnected(settings, p.id)).length;

  const test = async (id: External) => {
    try {
      toast(t("engines.api.testResult", { name: engineLabel(id), msg: await api.checkEngine(id) }), "info");
    } catch (e) {
      toast(errMsg(e));
    }
  };
  const disconnect = async (id: External) => {
    await updateSettings(clear(settings, id));
    setOpen(null);
  };

  return (
    <Card
      title={
        <>
          {t("engines.api.title")}
          <Info>{t("engines.api.info")}</Info>
        </>
      }
      icon={<Plug size={16} className="text-muted" />}
      actions={connectedCount > 0 ? <Badge tone="green">{t("engines.api.connectedCount", { n: connectedCount })}</Badge> : <Badge>{t("engines.api.optional")}</Badge>}
    >
      <div className="space-y-2">
        {PROVIDERS.map((p) => {
          const on = isConnected(settings, p.id);
          const expanded = open === p.id;
          return (
            <div
              key={p.id}
              className={cx("overflow-hidden rounded-xl border transition", expanded ? "border-accent/50 bg-bg" : "border-line bg-bg hover:border-zinc-600")}
              onContextMenu={(e) =>
                menu(e, [
                  { label: on ? t("engines.api.settings") : t("engines.api.connect"), icon: <PlugZap size={14} />, onSelect: () => setOpen(p.id) },
                  { label: t("engines.api.test"), icon: <Check size={14} />, disabled: !on, onSelect: () => test(p.id) },
                  ...(p.keyUrl ? [{ label: t("engines.api.getKey"), icon: <ExternalLink size={14} />, onSelect: () => openUrl(p.keyUrl!) }] : []),
                  "separator",
                  { label: t("engines.api.disconnect"), icon: <Unplug size={14} />, danger: true, disabled: !on, onSelect: () => disconnect(p.id) },
                ])
              }
            >
              <button onClick={() => setOpen(expanded ? null : p.id)} className="flex w-full items-center gap-3 px-3 py-2.5 text-left">
                <span className="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-panel-2"><EngineLogo engine={p.id} size={18} /></span>
                <span className="min-w-0 flex-1">
                  <span className="block text-sm font-medium">{engineLabel(p.id)}</span>
                  <span className="block truncate text-xs text-muted">{on ? summary(settings, p) : p.pitch}</span>
                </span>
                {on ? (
                  <Badge tone="green">
                    <Check size={11} /> {t("engines.api.connected")}
                  </Badge>
                ) : (
                  !expanded && <span className="text-xs font-medium text-violet-300">{t("engines.api.connect")}</span>
                )}
                <ChevronDown size={16} className={cx("shrink-0 text-muted transition", expanded && "rotate-180")} />
              </button>
              <AnimatePresence initial={false}>
                {expanded && (
                  <motion.div
                    initial={{ height: 0, opacity: 0 }}
                    animate={{ height: "auto", opacity: 1 }}
                    exit={{ height: 0, opacity: 0 }}
                    transition={{ duration: 0.25, ease }}
                  >
                    <div className="border-t border-line px-3 pb-3 pt-3">
                      {on ? (
                        <Connected p={p} settings={settings} updateSettings={updateSettings} onTest={() => test(p.id)} onDisconnect={() => disconnect(p.id)} />
                      ) : (
                        <Connect
                          p={p}
                          settings={settings}
                          onConnected={async (s, msg) => {
                            await updateSettings(s);
                            toast(t("engines.api.connectedToast", { name: engineLabel(p.id), msg }), "info");
                            setOpen(null);
                          }}
                        />
                      )}
                    </div>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>
          );
        })}
      </div>
    </Card>
  );
}

function summary(s: Settings, p: Provider) {
  if (p.id === "remote") return s.remote_url.replace(/^https?:\/\//, "");
  const price = s[`${p.id}_price`];
  return `${s[`${p.id}_model`]}${price != null ? ` · ${price} $/min` : ""}`;
}

/** Formulaire de connexion : identifiants vérifiés avant d'être enregistrés. */
function Connect({ p, settings, onConnected }: { p: Provider; settings: Settings; onConnected: (s: Settings, msg: string) => Promise<void> }) {
  const t = useT();
  const [url, setUrl] = useState(settings.remote_url);
  const [token, setToken] = useState(settings.remote_token);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const draft: Settings = p.id === "remote" ? { ...settings, remote_url: url.trim(), remote_token: token.trim() } : { ...settings, [`${p.id}_key`]: key.trim() };
  const ready = p.id === "remote" ? !!url.trim() : !!key.trim();

  const connect = async () => {
    setBusy(true);
    setError("");
    try {
      const msg = await api.checkEngine(p.id, draft);
      await onConnected(draft, msg);
    } catch (e) {
      setError(errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (ready && !busy) connect();
      }}
    >
      {p.id === "remote" ? (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <Field label={t("engines.api.address")} hint={t("engines.api.addressHint")}>
            <Input autoFocus value={url} onChange={(e) => setUrl(e.target.value)} placeholder="http://192.168.1.20:8765" />
          </Field>
          <Field label={t("engines.api.token")} hint={t("engines.api.tokenHint")}>
            <Input type="password" value={token} onChange={(e) => setToken(e.target.value)} />
          </Field>
        </div>
      ) : (
        <Field label={t("engines.api.apiKey")} hint={t("engines.api.apiKeyHint")}>
          <Input autoFocus type="password" value={key} onChange={(e) => setKey(e.target.value)} placeholder={t("engines.api.keyPlaceholder")} />
        </Field>
      )}
      {error && <div className="mt-2 text-xs text-red-300">{error}</div>}
      <div className="mt-3 flex items-center gap-2">
        {p.keyUrl && (
          <Button type="button" variant="ghost" onClick={() => openUrl(p.keyUrl!)}>
            <ExternalLink size={14} /> {t("engines.api.getKey")}
          </Button>
        )}
        <Button type="submit" variant="primary" disabled={!ready || busy} className="ml-auto">
          {busy ? <Loader2 size={15} className="animate-spin" /> : <PlugZap size={15} />} {t("engines.api.connect")}
        </Button>
      </div>
    </form>
  );
}

/** Moteur connecté : modèle, tarif, test, déconnexion. */
function Connected({ p, settings, updateSettings, onTest, onDisconnect }: {
  p: Provider;
  settings: Settings;
  updateSettings: (s: Settings) => Promise<unknown> | void;
  onTest: () => Promise<void>;
  onDisconnect: () => void;
}) {
  const t = useT();
  const [testing, setTesting] = useState(false);
  const [models, setModels] = useState<string[]>([]);
  const cloud = p.id !== "remote" ? (p.id as CloudEngine) : null;
  const model = cloud ? settings[`${cloud}_model`] : "";
  const price = cloud ? settings[`${cloud}_price`] : null;
  const [priceText, setPriceText] = useState(price?.toString() ?? "");

  useEffect(() => {
    if (!cloud) return;
    let alive = true;
    api.listModels(cloud).then((m) => alive && setModels(m)).catch(() => {});
    return () => {
      alive = false;
    };
  }, [cloud]);

  const savePrice = () => {
    if (!cloud) return;
    const v = priceText.trim() === "" ? null : Math.max(0, parseFloat(priceText.replace(",", ".")) || 0);
    if (v !== price) updateSettings({ ...settings, [`${cloud}_price`]: v });
  };

  return (
    <div className="flex flex-wrap items-end gap-3">
      {cloud && (
        <>
          <Field label={t("engines.api.model")}>
            <Select
              className="w-56"
              value={model}
              onChange={(v) => updateSettings({ ...settings, [`${cloud}_model`]: v })}
              options={[...new Set([model, ...models])].filter(Boolean).map((m) => ({ value: m, label: m }))}
            />
          </Field>
          <Field label={t("engines.api.price")} hint={t("engines.api.priceHint")}>
            <Input className="w-28" inputMode="decimal" value={priceText} placeholder={p.defaultPrice} onChange={(e) => setPriceText(e.target.value)} onBlur={savePrice} />
          </Field>
        </>
      )}
      <div className="ml-auto flex items-center gap-1">
        <Button
          variant="ghost"
          disabled={testing}
          onClick={async () => {
            setTesting(true);
            await onTest();
            setTesting(false);
          }}
        >
          {testing ? <Loader2 size={15} className="animate-spin" /> : <Check size={15} />} {t("engines.api.test")}
        </Button>
        <Button variant="ghost" onClick={onDisconnect} className="hover:text-red-300">
          <Unplug size={15} /> {t("engines.api.disconnect")}
        </Button>
      </div>
    </div>
  );
}
