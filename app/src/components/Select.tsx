import { Fragment, ReactNode, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { Check, ChevronDown } from "lucide-react";
import { cx } from "./ui";
import { useT } from "../i18n";

export interface Option<T> {
  value: T;
  label: ReactNode;
  hint?: ReactNode;
  icon?: ReactNode;
  /** Titre de section : affiché au-dessus de la première option d'un nouveau groupe. */
  group?: string;
}

/** Liste déroulante au thème de l'application (remplace <select>). */
export function Select<T extends string | number>({ value, options, onChange, disabled, title, placeholder, className }: {
  value: T;
  options: Option<T>[];
  onChange: (v: T) => void;
  disabled?: boolean;
  title?: string;
  placeholder?: string;
  className?: string;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const btn = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; width: number; top?: number; bottom?: number; maxHeight: number }>({ left: 0, width: 0, maxHeight: 300 });
  const id = useId();
  const current = options.find((o) => o.value === value);

  const place = () => {
    const r = btn.current!.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 8;
    const above = r.top - 8;
    const up = below < 220 && above > below;
    setPos({
      left: r.left,
      width: Math.max(r.width, 220),
      maxHeight: Math.min(340, (up ? above : below) - 6),
      ...(up ? { bottom: window.innerHeight - r.top + 6 } : { top: r.bottom + 6 }),
    });
  };

  useLayoutEffect(() => {
    if (!open) return;
    place();
    setActive(Math.max(0, options.findIndex((o) => o.value === value)));
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!open) return;
    const close = (e: Event) => {
      if (btn.current?.contains(e.target as Node) || list.current?.contains(e.target as Node)) return;
      setOpen(false);
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("resize", () => setOpen(false), { once: true });
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("blur", close);
    };
  }, [open]);

  useEffect(() => {
    if (open) list.current?.querySelector(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [active, open]);

  const choose = (i: number) => {
    const o = options[i];
    if (o) onChange(o.value);
    setOpen(false);
    btn.current?.focus();
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (disabled) return;
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
        e.preventDefault();
        setOpen(true);
      }
      return;
    }
    if (e.key === "Escape" || e.key === "Tab") setOpen(false);
    else if (e.key === "ArrowDown") setActive((a) => Math.min(options.length - 1, a + 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(0, a - 1));
    else if (e.key === "Home") setActive(0);
    else if (e.key === "End") setActive(options.length - 1);
    else if (e.key === "Enter" || e.key === " ") choose(active);
    else return;
    e.preventDefault();
  };

  return (
    <>
      <button
        ref={btn}
        type="button"
        title={title}
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={onKey}
        className={cx(
          "flex min-w-0 items-center gap-2 rounded-xl border bg-bg px-3 py-2 text-left text-sm outline-none transition disabled:cursor-not-allowed disabled:opacity-40",
          open ? "border-accent ring-2 ring-accent/20" : "border-line hover:border-zinc-600 focus-visible:border-accent",
          className,
        )}
      >
        {current?.icon}
        <span className={cx("min-w-0 flex-1 truncate", !current && "text-zinc-500")}>{current?.label ?? placeholder ?? t("sessions.ui.choose")}</span>
        <motion.span animate={{ rotate: open ? 180 : 0 }} className="shrink-0 text-muted">
          <ChevronDown size={15} />
        </motion.span>
      </button>
      {createPortal(
        <AnimatePresence>
          {open && (
            <motion.div
              ref={list}
              id={id}
              role="listbox"
              initial={{ opacity: 0, y: pos.bottom !== undefined ? 6 : -6, scale: 0.98 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, scale: 0.98, transition: { duration: 0.1 } }}
              transition={{ type: "spring", stiffness: 600, damping: 38 }}
              style={{ left: pos.left, width: pos.width, top: pos.top, bottom: pos.bottom, maxHeight: pos.maxHeight }}
              className="fixed z-[100] overflow-y-auto rounded-xl border border-line bg-panel/95 p-1 shadow-2xl shadow-black/50 backdrop-blur-xl"
            >
              {options.map((o, i) => {
                const sel = o.value === value;
                const head = o.group && o.group !== options[i - 1]?.group;
                return (
                  <Fragment key={String(o.value)}>
                  {head && (
                    <div className={cx("px-2.5 pb-1 pt-2 text-[10px] font-semibold uppercase tracking-wider text-muted", i > 0 && "mt-1 border-t border-line")}>{o.group}</div>
                  )}
                  <button
                    data-i={i}
                    role="option"
                    aria-selected={sel}
                    onMouseEnter={() => setActive(i)}
                    onClick={() => choose(i)}
                    className={cx("flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] transition-colors", i === active ? "bg-accent/15 text-fg" : "text-zinc-300")}
                  >
                    {o.icon}
                    <span className="min-w-0 flex-1">
                      <span className="block truncate">{o.label}</span>
                      {o.hint && <span className="block truncate text-[11px] text-muted">{o.hint}</span>}
                    </span>
                    {sel && <Check size={14} className="shrink-0 text-accent" />}
                  </button>
                  </Fragment>
                );
              })}
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </>
  );
}
