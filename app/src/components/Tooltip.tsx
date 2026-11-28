import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { Info as InfoIcon } from "lucide-react";
import { cx } from "./ui";

/**
 * Infobulles de toute l'application : tout élément avec un attribut `title` reçoit une bulle
 * au thème (le `title` natif est neutralisé pendant le survol).
 */
export function TooltipProvider() {
  const [tip, setTip] = useState<{ text: string; rect: DOMRect } | null>(null);

  useEffect(() => {
    let timer = 0;
    let el: HTMLElement | null = null;
    const restore = () => {
      if (el?.dataset.tip !== undefined) {
        el.setAttribute("title", el.dataset.tip);
        delete el.dataset.tip;
      }
      el = null;
    };
    const hide = () => {
      clearTimeout(timer);
      restore();
      setTip(null);
    };
    const over = (e: MouseEvent) => {
      const t = (e.target as HTMLElement).closest?.("[title]") as HTMLElement | null;
      if (t === el || !t) return;
      hide();
      const text = t.getAttribute("title");
      if (!text) return;
      el = t;
      t.dataset.tip = text;
      t.removeAttribute("title");
      timer = window.setTimeout(() => el === t && t.isConnected && setTip({ text, rect: t.getBoundingClientRect() }), 350);
    };
    const out = (e: MouseEvent) => {
      if (el && !el.contains(e.relatedTarget as Node)) hide();
    };
    document.addEventListener("mouseover", over);
    document.addEventListener("mouseout", out);
    document.addEventListener("mousedown", hide);
    document.addEventListener("wheel", hide, { passive: true });
    window.addEventListener("blur", hide);
    return () => {
      document.removeEventListener("mouseover", over);
      document.removeEventListener("mouseout", out);
      document.removeEventListener("mousedown", hide);
      document.removeEventListener("wheel", hide);
      window.removeEventListener("blur", hide);
    };
  }, []);

  return createPortal(<AnimatePresence>{tip && <Bubble key={tip.text + tip.rect.x} {...tip} />}</AnimatePresence>, document.body);
}

function Bubble({ text, rect }: { text: string; rect: DOMRect }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: rect.left, top: rect.bottom + 8, below: true });
  useLayoutEffect(() => {
    const r = ref.current!.getBoundingClientRect();
    const below = rect.bottom + 8 + r.height < window.innerHeight - 6;
    const left = Math.min(Math.max(6, rect.left + rect.width / 2 - r.width / 2), window.innerWidth - r.width - 6);
    setPos({ left, top: below ? rect.bottom + 8 : rect.top - r.height - 8, below });
  }, [rect]);
  return (
    <motion.div
      ref={ref}
      initial={{ opacity: 0, y: pos.below ? -4 : 4 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, transition: { duration: 0.08 } }}
      transition={{ duration: 0.14 }}
      style={{ left: pos.left, top: pos.top }}
      className="pointer-events-none fixed z-[110] max-w-72 whitespace-pre-line rounded-lg border border-line bg-zinc-900/95 px-2.5 py-1.5 text-xs leading-relaxed text-zinc-200 shadow-xl shadow-black/40 backdrop-blur"
    >
      {text}
    </motion.div>
  );
}

/** Petite icône « i » qui explique un réglage au survol. */
export function Info({ children, className }: { children: string; className?: string }) {
  return (
    <span title={children} className={cx("inline-grid cursor-help place-items-center text-zinc-500 transition hover:text-zinc-200", className)}>
      <InfoIcon size={14} />
    </span>
  );
}

