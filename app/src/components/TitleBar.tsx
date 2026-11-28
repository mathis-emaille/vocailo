import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, motion } from "motion/react";
import { AudioLines, Minus, Square, Copy, X, PictureInPicture2 } from "lucide-react";
import { fmtDuration, RecordStatus } from "../api";
import { cx } from "./ui";

/** Barre de titre personnalisée (la fenêtre n'a pas de décorations Windows). */
export default function TitleBar({ status, onPip, onClose }: { status: RecordStatus | null; onPip: () => void; onClose: () => void }) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const w = getCurrentWindow();
    w.isMaximized().then(setMaximized);
    const un = w.onResized(() => w.isMaximized().then(setMaximized));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const w = getCurrentWindow();
  const btn = "grid h-full w-12 place-items-center text-zinc-400 transition hover:bg-white/10 hover:text-zinc-100";

  return (
    <header data-tauri-drag-region className="relative z-30 flex h-10 shrink-0 items-center border-b border-line bg-panel/80 pl-3 backdrop-blur">
      <div data-tauri-drag-region className="pointer-events-none flex items-center gap-2">
        <div className="grid h-6 w-6 place-items-center rounded-lg bg-gradient-to-br from-accent to-accent-2">
          <AudioLines size={14} className="text-white" />
        </div>
        <span className="text-[13px] font-semibold tracking-tight">Vocailo</span>
      </div>

      <AnimatePresence>
      {status && (
        <motion.div
          initial={{ opacity: 0, scale: 0.7, x: -10 }}
          animate={{ opacity: 1, scale: 1, x: 0 }}
          exit={{ opacity: 0, scale: 0.7 }}
          transition={{ type: "spring", stiffness: 400, damping: 28 }}
          data-tauri-drag-region className="pointer-events-none ml-4 flex items-center gap-2 rounded-full bg-red-500/15 px-2.5 py-0.5 text-xs font-medium text-red-300">
          <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-red-400" />
          <span className="font-mono tabular-nums">{fmtDuration(status.elapsed)}</span>
        </motion.div>
      )}
      </AnimatePresence>

      <div data-tauri-drag-region className="h-full flex-1" />

      <button onClick={onPip} title="Mode PIP — mini-fenêtre flottante au premier plan" className={cx(btn, "w-11")}>
        <PictureInPicture2 size={16} />
      </button>
      <div className="mx-1 h-4 w-px bg-line" />
      <button onClick={() => w.minimize()} title="Réduire" className={btn}>
        <Minus size={16} />
      </button>
      <button onClick={() => w.toggleMaximize()} title={maximized ? "Restaurer" : "Agrandir"} className={btn}>
        {maximized ? <Copy size={13} className="-scale-x-100" /> : <Square size={13} />}
      </button>
      <button onClick={onClose} title="Fermer" className={cx(btn, "hover:!bg-red-600 hover:!text-white")}>
        <X size={17} />
      </button>
    </header>
  );
}
