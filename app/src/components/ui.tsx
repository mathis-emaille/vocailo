import { ReactNode, ButtonHTMLAttributes, InputHTMLAttributes } from "react";
import { motion } from "motion/react";
import { Info } from "./Tooltip";

export function cx(...c: (string | false | null | undefined)[]) {
  return c.filter(Boolean).join(" ");
}

export function Card({ title, icon, actions, children, className }: {
  title?: ReactNode;
  icon?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={cx("rounded-2xl border border-line bg-panel p-4 sm:p-5", className)}>
      {(title || actions) && (
        <header className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <h2 className="flex items-center gap-2 text-sm font-semibold tracking-wide text-zinc-200">
            {icon}
            {title}
          </h2>
          <div className="flex items-center gap-2">{actions}</div>
        </header>
      )}
      {children}
    </section>
  );
}

type Variant = "primary" | "ghost" | "danger" | "subtle";

export function Button({ variant = "subtle", className, children, ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
  const styles: Record<Variant, string> = {
    primary: "bg-gradient-to-r from-accent to-accent-2 text-white shadow-lg shadow-accent/20 hover:brightness-110",
    subtle: "bg-panel-2 border border-line text-zinc-200 hover:border-zinc-600",
    ghost: "text-muted hover:text-zinc-100 hover:bg-panel-2",
    danger: "bg-red-500/10 border border-red-500/30 text-red-300 hover:bg-red-500/20",
  };
  return (
    <button
      className={cx(
        "inline-flex items-center justify-center gap-2 rounded-xl px-3.5 py-2 text-sm font-medium transition disabled:cursor-not-allowed disabled:opacity-40",
        styles[variant],
        className,
      )}
      {...rest}
    >
      {children}
    </button>
  );
}

export function Toggle({ checked, onChange, disabled }: { checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cx(
        "relative h-6 w-11 shrink-0 rounded-full transition disabled:opacity-40",
        checked ? "bg-gradient-to-r from-accent to-accent-2" : "bg-zinc-700 ring-1 ring-inset ring-black/5",
      )}
    >
      <span className={cx("absolute top-0.5 h-5 w-5 rounded-full bg-white shadow-sm shadow-black/40 ring-1 ring-black/10 transition-all", checked ? "left-[22px]" : "left-0.5")} />
    </button>
  );
}

export function Input(props: InputHTMLAttributes<HTMLInputElement>) {
  return (
    <input
      {...props}
      className={cx(
        "w-full rounded-xl border border-line bg-bg px-3 py-2 text-sm text-zinc-100 outline-none transition placeholder:text-zinc-600 focus:border-accent",
        props.className,
      )}
    />
  );
}

export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="block">
      <span className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-zinc-300">
        {label}
        {hint && <Info>{hint}</Info>}
      </span>
      {children}
    </label>
  );
}

/** VU-mètre horizontal (niveau 0..1, échelle perceptive). */
export function Meter({ level }: { level: number }) {
  const db = level > 0 ? 20 * Math.log10(level) : -60;
  const pct = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
  return (
    <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-800">
      <div
        className="h-full rounded-full bg-gradient-to-r from-emerald-400 via-yellow-300 to-red-500 transition-[width] duration-75"
        style={{ width: `${pct}%`, backgroundSize: "300px 100%" }}
      />
    </div>
  );
}

export function ProgressBar({ value }: { value: number }) {
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
      <div className="h-full rounded-full bg-gradient-to-r from-accent to-accent-2 transition-all" style={{ width: `${Math.round(value * 100)}%` }} />
    </div>
  );
}

export function Badge({ children, tone = "zinc" }: { children: ReactNode; tone?: "zinc" | "green" | "red" | "amber" | "violet" }) {
  const tones = {
    zinc: "bg-zinc-800 text-zinc-300",
    green: "bg-emerald-500/15 text-emerald-300",
    red: "bg-red-500/15 text-red-300",
    amber: "bg-amber-500/15 text-amber-300",
    violet: "bg-violet-500/15 text-violet-300",
  };
  return <span className={cx("inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium", tones[tone])}>{children}</span>;
}

/** Conteneur commun des pages principales (Enregistrer, Dictée) : même largeur, mêmes marges. */
export const PAGE = "mx-auto flex w-full max-w-5xl flex-col gap-5 px-4 py-6 sm:px-8 sm:py-8";

/** Carte d'en-tête de page (héros) : grand bouton d'action à gauche, contenu à droite. */
export const HERO = "hero-card relative overflow-hidden rounded-3xl border border-line px-6 py-5";

export type Tone = "violet" | "pink" | "sky" | "emerald";
const TONES: Record<Tone, string> = {
  violet: "bg-violet-500/20 text-violet-300",
  pink: "bg-pink-500/20 text-pink-300",
  sky: "bg-sky-500/20 text-sky-300",
  emerald: "bg-emerald-500/20 text-emerald-300",
};

export function IconTile({ on = true, tone, children }: { on?: boolean; tone: Tone; children: ReactNode }) {
  return (
    <div className={cx("grid h-10 w-10 shrink-0 place-items-center rounded-xl transition-colors duration-300", on ? TONES[tone] : "bg-panel-2 text-zinc-500")}>
      {children}
    </div>
  );
}

/** Panneau de page : en-tête (tuile d'icône, titre, ⓘ, action à droite) puis contenu. */
export function Panel({ icon, tone = "violet", on, title, hint, actions, delay = 0, className, children }: {
  icon?: ReactNode;
  tone?: Tone;
  on?: boolean;
  title?: ReactNode;
  hint?: string;
  actions?: ReactNode;
  delay?: number;
  className?: string;
  children: ReactNode;
}) {
  return (
    <motion.section
      initial={{ opacity: 0, y: 14 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.35, delay, ease: [0.22, 1, 0.36, 1] }}
      className={cx("flex min-w-0 flex-col rounded-2xl border border-line bg-panel/80 p-4 backdrop-blur sm:p-5", className)}
    >
      {title && (
        <header className="mb-4 flex items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-3">
            {icon && <IconTile on={on} tone={tone}>{icon}</IconTile>}
            <h2 className="flex min-w-0 items-center gap-1.5 text-sm font-semibold text-fg">
              <span className="truncate">{title}</span>
              {hint && <Info>{hint}</Info>}
            </h2>
          </div>
          {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
        </header>
      )}
      {children}
    </motion.section>
  );
}
