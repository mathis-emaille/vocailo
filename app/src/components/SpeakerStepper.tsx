import { useEffect, useState } from "react";
import { Minus, Plus, Users } from "lucide-react";
import { cx } from "./ui";
import { useT } from "../i18n";

/** Nombre de locuteurs : 0 = auto. Boutons -/+, ou saisie directe d'un nombre quelconque. */
export function SpeakerStepper({ value, onChange, disabled, className }: {
  value: number;
  onChange: (n: number) => void;
  disabled?: boolean;
  className?: string;
}) {
  const t = useT();
  const [text, setText] = useState(value ? String(value) : "");
  useEffect(() => setText(value ? String(value) : ""), [value]);

  const commit = (v: string) => {
    const n = parseInt(v, 10);
    onChange(Number.isFinite(n) && n > 0 ? Math.min(n, 99) : 0);
  };
  const step = "grid h-full w-7 place-items-center text-muted transition hover:text-fg disabled:opacity-30 disabled:hover:text-muted";

  return (
    <div
      title={t("sessions.speakersHint")}
      className={cx("flex h-[38px] items-center rounded-xl border border-line bg-bg pl-2.5 pr-1 focus-within:border-accent", disabled && "opacity-50", className)}
    >
      <Users size={15} className="shrink-0 text-muted" />
      <button type="button" className={step} disabled={disabled || value === 0} onClick={() => onChange(value - 1)} aria-label="-">
        <Minus size={14} />
      </button>
      <input
        value={text}
        disabled={disabled}
        inputMode="numeric"
        placeholder={t("sessions.speakersAuto")}
        onChange={(e) => setText(e.target.value.replace(/\D/g, ""))}
        onBlur={(e) => commit(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit(text);
          else if (e.key === "ArrowUp") { e.preventDefault(); onChange(Math.min(value + 1, 99)); }
          else if (e.key === "ArrowDown") { e.preventDefault(); onChange(Math.max(value - 1, 0)); }
        }}
        className="w-9 bg-transparent text-center text-sm tabular-nums text-fg outline-none placeholder:text-muted"
      />
      <button type="button" className={step} disabled={disabled || value >= 99} onClick={() => onChange(value + 1)} aria-label="+">
        <Plus size={14} />
      </button>
    </div>
  );
}
