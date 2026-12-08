// Synthesized UI sounds (no audio files shipped), kept quiet on purpose.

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
    /* no audio output */
  }
};

export const sfx = {
  start: () => play(() => (note(523.25, 0), note(783.99, 0.09, 0.3))),
  stop: () => play(() => (note(783.99, 0), note(523.25, 0.09, 0.32))),
  done: () => play(() => (note(659.25, 0, 0.16, 0.05), note(783.99, 0.07, 0.16, 0.05), note(1046.5, 0.14, 0.28, 0.05))),
  error: () => play(() => note(220, 0, 0.25, 0.06)),
};

/** Lets the start sound play before capture opens the mic. */
export const afterStartSound = () => new Promise((r) => setTimeout(r, enabled ? 260 : 0));
