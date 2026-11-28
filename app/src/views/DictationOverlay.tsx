import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "motion/react";
import { Check, CircleAlert, Loader2, Lock, MicOff, X } from "lucide-react";
import { api, DictationEvent, fmtDuration } from "../api";
import { isLang, setLang, useT } from "../i18n";
import { isTheme } from "../theme";
import { setSoundsEnabled, sfx } from "../sfx";
import { cx } from "../components/ui";

const BARS = 22;
const EASE = [0.22, 1, 0.36, 1] as const;

type Phase = DictationEvent["phase"];

/** Réglages lus à chaque dictée : thème, langue et sons suivent l'app sans redémarrage. */
async function syncSettings() {
  try {
    const s = await api.getSettings();
    // Pas d'effet de fenêtre ici (pas d'acrylique) : seul l'attribut compte pour les couleurs.
    if (isTheme(s.theme)) document.documentElement.dataset.theme = s.theme;
    if (isLang(s.language)) setLang(s.language);
    setSoundsEnabled(s.sounds);
  } catch {
    // Réglages illisibles : on garde l'apparence par défaut.
  }
}

/**
 * Pilule flottante de la dictée, seule chose dessinée dans la fenêtre `dictation` (transparente,
 * sans focus, traversée par les clics). L'état vient de l'événement `dictation` du backend.
 */
export default function DictationOverlay() {
  const t = useT();
  const [phase, setPhase] = useState<Phase>("hidden");
  const [mode, setMode] = useState<"hold" | "toggle">("hold");
  const [elapsed, setElapsed] = useState(0);
  const [levels, setLevels] = useState<number[]>(() => Array(BARS).fill(0));
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const prev = useRef<Phase>("hidden");

  useEffect(() => {
    syncSettings();
    const un = listen<DictationEvent>("dictation", ({ payload: e }) => {
      if (e.mode) setMode(e.mode);
      const before = prev.current;
      prev.current = e.phase;
      if (e.phase === "starting") {
        syncSettings();
        setLevels(Array(BARS).fill(0));
        setElapsed(0);
        setText("");
        setError(null);
      }
      if (e.phase === "listening") {
        if (e.mode === "") {
          // Mise à jour de niveau : échelle perceptive, la voix normale remplit la moitié.
          const v = Math.min(1, Math.sqrt(e.level) * 1.6);
          setLevels((l) => [...l.slice(1), v]);
          setElapsed(e.elapsed);
        } else if (before === "starting") {
          sfx.start();
        }
      }
      if (e.phase === "transcribing" && before === "listening") sfx.stop();
      if (e.phase === "done") sfx.done();
      if (e.phase === "error") sfx.error();
      if (e.phase === "done" || e.phase === "error") setText(e.text);
      if (e.phase === "error") setError(e.error);
      setPhase(e.phase);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  const listening = phase === "starting" || phase === "listening";
  // Après coup : une simple pastille ronde (coche, micro barré, croix), sans texte.
  const compact = phase === "done" || phase === "empty" || phase === "cancelled";
  const peak = Math.max(...levels.slice(-4));

  return (
    <div className="flex h-full w-full justify-center pt-1.5">
      <AnimatePresence>
        {phase !== "hidden" && (
          <motion.div
            key="pill"
            layout
            initial={{ opacity: 0, y: -8, scale: 0.9 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, scale: 0.85, transition: { duration: 0.18, ease: EASE } }}
            transition={{ type: "spring", stiffness: 520, damping: 38, mass: 0.7 }}
            style={{ borderRadius: 999 }}
            className={cx("dict-pill flex h-9 items-center overflow-hidden text-fg", compact ? "w-9 justify-center" : "max-w-[340px] gap-2.5 pl-3 pr-3")}
          >
            <AnimatePresence mode="popLayout" initial={false}>
              {listening ? (
                <motion.div key="listen" layout initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }} className="flex items-center gap-2.5">
                  <RecDot peak={peak} active={phase === "listening"} />
                  <Wave levels={levels} active={phase === "listening"} />
                  <span className="font-mono text-[11.5px] tabular-nums text-fg/85">{fmtDuration(elapsed)}</span>
                  <span className="h-4 w-px bg-fg/10" />
                  {mode === "toggle" && <Lock size={11} strokeWidth={2.5} className="text-fg/60" aria-label={t("ov.locked")} />}
                  <kbd className="rounded-[5px] border border-fg/15 px-1 font-sans text-[9.5px] leading-[15px] text-fg/55">Esc</kbd>
                </motion.div>
              ) : compact ? (
                <motion.span
                  key={phase}
                  initial={{ scale: 0.4, opacity: 0 }}
                  animate={{ scale: 1, opacity: 1 }}
                  exit={{ scale: 0.4, opacity: 0 }}
                  transition={{ type: "spring", stiffness: 600, damping: 24 }}
                  className={cx("grid place-items-center", phase === "done" ? "text-emerald-400" : "text-muted")}
                >
                  {phase === "done" ? <Check size={17} strokeWidth={3} /> : phase === "empty" ? <MicOff size={15} strokeWidth={2.3} /> : <X size={16} strokeWidth={2.5} />}
                </motion.span>
              ) : (
                <motion.div key={phase} layout initial={{ opacity: 0, x: 6 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -6 }} transition={{ duration: 0.18, ease: EASE }} className="flex min-w-0 items-center gap-2">
                  <Status phase={phase} text={text} error={error} />
                </motion.div>
              )}
            </AnimatePresence>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

/** Point rouge d'enregistrement, qui grossit avec la voix. */
function RecDot({ peak, active }: { peak: number; active: boolean }) {
  return (
    <span className="relative grid h-3 w-3 shrink-0 place-items-center">
      {active && <motion.span className="absolute inset-0 rounded-full bg-red-500/40" animate={{ scale: 1 + peak * 1.4 }} transition={{ type: "spring", stiffness: 380, damping: 18 }} />}
      <span className={cx("relative h-2 w-2 rounded-full", active ? "bg-red-500" : "bg-fg/30")} />
    </span>
  );
}

/** Forme d'onde défilante : les barres récentes à droite, symétriques autour du centre. */
function Wave({ levels, active }: { levels: number[]; active: boolean }) {
  return (
    <div className="flex h-5 items-center gap-[2px]">
      {levels.map((v, i) => {
        const fade = 0.3 + (0.7 * i) / (levels.length - 1);
        const h = active ? 2 + v * 18 : 2;
        return <span key={i} className="w-[2px] rounded-full bg-fg transition-[height] duration-75 ease-out" style={{ height: h, opacity: fade * 0.85 }} />;
      })}
    </div>
  );
}

function Status({ phase, text, error }: { phase: Phase; text: string; error: string | null }) {
  const t = useT();
  if (phase === "transcribing") {
    return (
      <>
        <Loader2 size={13} className="shrink-0 animate-spin text-fg/60" />
        <span className="dict-shimmer text-[12.5px] font-medium">{t("ov.transcribing")}</span>
      </>
    );
  }
  return (
    <>
      <CircleAlert size={14} strokeWidth={2.5} className="shrink-0 text-red-400" />
      <span className="min-w-0 truncate text-[12.5px]">
        <span className="font-medium">{text ? t("ov.copied") : t("ov.error")}</span>
        {error && <span className="text-muted"> · {error}</span>}
      </span>
    </>
  );
}
