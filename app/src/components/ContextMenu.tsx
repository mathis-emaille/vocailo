import { createContext, ReactNode, useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { Clipboard, ClipboardPaste, Copy, Scissors, TextSelect } from "lucide-react";
import { cx } from "./ui";
import { t as tr } from "../i18n";

export type MenuItem =
  | { label: string; icon?: ReactNode; shortcut?: string; danger?: boolean; disabled?: boolean; onSelect: () => void }
  | "separator";

type Open = (e: { clientX: number; clientY: number; preventDefault: () => void; stopPropagation?: () => void }, items: MenuItem[]) => void;

const Ctx = createContext<Open>(() => {});

/** Ouvre un menu contextuel : `onContextMenu={(e) => menu(e, [...])}`. */
export const useContextMenu = () => useContext(Ctx);

const editable = (el: EventTarget | null): el is HTMLInputElement | HTMLTextAreaElement =>
  el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !["checkbox", "radio", "range", "button"].includes(el.type));

/**
 * Remplace le menu du navigateur dans toute l'application : rien par défaut, un menu
 * d'édition dans les champs de texte et sur une sélection, ou celui fourni par un élément.
 */
export function ContextMenuProvider({ children }: { children: ReactNode }) {
  const [menu, setMenu] = useState<{ x: number; y: number; items: MenuItem[] } | null>(null);

  const open: Open = useCallback((e, items) => {
    e.preventDefault();
    e.stopPropagation?.();
    setMenu({ x: e.clientX, y: e.clientY, items });
  }, []);

  useEffect(() => {
    const onMenu = (e: MouseEvent) => {
      if (e.defaultPrevented) return; // déjà géré par un composant
      e.preventDefault();
      const t = e.target;
      const sel = window.getSelection()?.toString() ?? "";
      if (editable(t)) {
        const ro = t.readOnly || t.disabled;
        const has = t.selectionStart !== t.selectionEnd;
        t.focus();
        setMenu({
          x: e.clientX,
          y: e.clientY,
          items: [
            { label: tr("sessions.ui.cut"), icon: <Scissors size={14} />, shortcut: "Ctrl+X", disabled: ro || !has, onSelect: () => document.execCommand("cut") },
            { label: tr("sessions.ui.copy"), icon: <Copy size={14} />, shortcut: "Ctrl+C", disabled: !has, onSelect: () => document.execCommand("copy") },
            {
              label: tr("sessions.ui.paste"),
              icon: <ClipboardPaste size={14} />,
              shortcut: "Ctrl+V",
              disabled: ro,
              onSelect: async () => {
                const text = await navigator.clipboard.readText().catch(() => "");
                t.focus();
                if (text) document.execCommand("insertText", false, text);
              },
            },
            "separator",
            { label: tr("sessions.ui.selectAll"), icon: <TextSelect size={14} />, shortcut: "Ctrl+A", onSelect: () => t.select() },
          ],
        });
      } else if (sel.trim()) {
        setMenu({
          x: e.clientX,
          y: e.clientY,
          items: [{ label: tr("sessions.ui.copy"), icon: <Clipboard size={14} />, shortcut: "Ctrl+C", onSelect: () => navigator.clipboard.writeText(sel) }],
        });
      } else setMenu(null);
    };
    document.addEventListener("contextmenu", onMenu);
    return () => document.removeEventListener("contextmenu", onMenu);
  }, []);

  return (
    <Ctx.Provider value={open}>
      {children}
      {createPortal(
        <AnimatePresence>{menu && <Menu key={`${menu.x},${menu.y}`} {...menu} onClose={() => setMenu(null)} />}</AnimatePresence>,
        document.body,
      )}
    </Ctx.Provider>
  );
}

function Menu({ x, y, items, onClose }: { x: number; y: number; items: MenuItem[]; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x, top: y, origin: "top left" });
  const [active, setActive] = useState(-1);

  // Reste dans la fenêtre : s'ouvre vers la gauche ou le haut si besoin.
  useLayoutEffect(() => {
    const r = ref.current!.getBoundingClientRect();
    const flipX = x + r.width > window.innerWidth - 6;
    const flipY = y + r.height > window.innerHeight - 6;
    setPos({
      left: Math.max(6, flipX ? x - r.width : x),
      top: Math.max(6, flipY ? y - r.height : y),
      origin: `${flipY ? "bottom" : "top"} ${flipX ? "right" : "left"}`,
    });
  }, [x, y]);

  const choices = items.map((it, i) => (it !== "separator" && !it.disabled ? i : -1)).filter((i) => i >= 0);

  useEffect(() => {
    const close = (e: Event) => {
      if (e instanceof MouseEvent && ref.current?.contains(e.target as Node)) return;
      onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const k = choices.indexOf(active);
        const n = e.key === "ArrowDown" ? (k + 1) % choices.length : (k - 1 + choices.length) % choices.length;
        setActive(choices[n] ?? -1);
      } else if (e.key === "Enter" && active >= 0) {
        e.preventDefault();
        pick(active);
      }
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    window.addEventListener("wheel", close, { passive: true });
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
      window.removeEventListener("wheel", close);
      window.removeEventListener("keydown", key, true);
    };
  });

  const pick = (i: number) => {
    const it = items[i];
    if (it === "separator" || it.disabled) return;
    onClose();
    it.onSelect();
  };

  return (
    <motion.div
      ref={ref}
      role="menu"
      initial={{ opacity: 0, scale: 0.92 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={{ opacity: 0, scale: 0.96, transition: { duration: 0.1 } }}
      transition={{ type: "spring", stiffness: 600, damping: 36 }}
      style={{ left: pos.left, top: pos.top, transformOrigin: pos.origin }}
      className="fixed z-[100] min-w-52 rounded-xl border border-line bg-panel/95 p-1 shadow-2xl shadow-black/50 backdrop-blur-xl"
      onContextMenu={(e) => e.preventDefault()}
    >
      {items.map((it, i) =>
        it === "separator" ? (
          <div key={i} className="mx-2 my-1 h-px bg-line" />
        ) : (
          <button
            key={i}
            role="menuitem"
            disabled={it.disabled}
            onMouseEnter={() => setActive(i)}
            onClick={() => pick(i)}
            className={cx(
              "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-[13px] transition-colors disabled:opacity-35",
              it.danger ? "text-red-300" : "text-zinc-200",
              active === i && !it.disabled && (it.danger ? "bg-red-500/15" : "bg-accent/15 text-fg"),
            )}
          >
            <span className="grid w-4 place-items-center text-muted">{it.icon}</span>
            <span className="flex-1">{it.label}</span>
            {it.shortcut && <span className="text-[11px] text-muted">{it.shortcut}</span>}
          </button>
        ),
      )}
    </motion.div>
  );
}
