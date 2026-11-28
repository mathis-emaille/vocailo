// Petits sons d'interface, synthétisés (aucun fichier audio livré).
// Volume volontairement bas : une confirmation, pas une alerte.

let ctx: AudioContext | null = null;
let enabled = true;

export function setSoundsEnabled(on: boolean) {
  enabled = on;
}

function audio() {
  ctx ??= new AudioContext();
  if (ctx.state === "suspended") ctx.resume();
  return ctx;
}

/** Note douce : sinus + légère harmonique, attaque rapide, extinction exponentielle. */
function note(freq: number, at: number, dur = 0.22, gain = 0.07) {
  const a = audio();
  const t = a.currentTime + at;
  const out = a.createGain();
  out.gain.setValueAtTime(0.0001, t);
  out.gain.exponentialRampToValueAtTime(gain, t + 0.012);
  out.gain.exponentialRampToValueAtTime(0.0001, t + dur);
  out.connect(a.destination);
  for (const [mult, g] of [
    [1, 1],
    [2, 0.18],
  ] as const) {
    const o = a.createOscillator();
    const og = a.createGain();
    o.type = "sine";
    o.frequency.setValueAtTime(freq * mult, t);
    og.gain.value = g;
    o.connect(og).connect(out);
    o.start(t);
    o.stop(t + dur + 0.02);
  }
}

const play = (fn: () => void) => {
  if (!enabled) return;
  try {
    fn();
  } catch {
    /* pas de sortie audio : silencieux */
  }
};

export const sfx = {
  /** Démarrage : deux notes montantes (do, sol). */
  start: () => play(() => (note(523.25, 0), note(783.99, 0.09, 0.3))),
  /** Arrêt : deux notes descendantes (sol, do). */
  stop: () => play(() => (note(783.99, 0), note(523.25, 0.09, 0.32))),
  /** Action terminée (transcription prête) : trois notes brèves. */
  done: () => play(() => (note(659.25, 0, 0.16, 0.05), note(783.99, 0.07, 0.16, 0.05), note(1046.5, 0.14, 0.28, 0.05))),
  /** Erreur : note grave et courte. */
  error: () => play(() => note(220, 0, 0.25, 0.06)),
};

/** Laisse le son de démarrage se jouer avant que la capture n'ouvre le micro. */
export const afterStartSound = () => new Promise((r) => setTimeout(r, enabled ? 260 : 0));
