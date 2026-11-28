import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, motion } from "motion/react";
import { AudioLines, Minus, Square, Copy, X, PictureInPicture2, Moon, Sun, MoonStar, SunDim } from "lucide-react";
import { fmtDuration, RecordStatus } from "../api";
import { cx } from "./ui";
import { useContextMenu } from "./ContextMenu";
import { isTheme, THEMES, type Theme } from "../theme";
import { useT } from "../i18n";

/** Barre de titre personnalisée (la fenêtre n'a pas de décorations Windows). */
const THEME_ICON: Record<Theme, typeof Moon> = { dark: Moon, light: Sun, "blur-dark": MoonStar, "blur-light": SunDim };

export default function TitleBar({ status, theme, onTheme, onPip, onClose }: {
  status: RecordStatus | null;
  theme: string;
  onTheme: (t: Theme) => void;
  onPip: () => void;
  onClose: () => void;
}) {
  const menu = useContextMenu();
  const current: Theme = isTheme(theme) ? theme : "dark";
  const ThemeIcon = THEME_ICON[current];
  const t = useT();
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
  const btn = "grid h-full w-12 place-items-center text-zinc-400 transition hover:bg-fg/10 hover:text-zinc-100";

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

      <button
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          menu({ clientX: r.left, clientY: r.bottom + 4, preventDefault: () => {} }, THEMES.map((th) => {
            const Icon = THEME_ICON[th];
            return {
              label: t(`theme.${th}`),
              icon: <Icon size={14} />,
              shortcut: th === current ? "\u2713" : undefined,
              onSelect: () => onTheme(th),
            };
          }));
        }}
        title={t("appearance.theme")}
        className={cx(btn, "w-11")}
      >
        <ThemeIcon size={16} />
      </button>
      <button onClick={onPip} title={t("title.pip")} className={cx(btn, "w-11")}>
        <PictureInPicture2 size={16} />
      </button>
      <div className="mx-1 h-4 w-px bg-line" />
      <button onClick={() => w.minimize()} title={t("title.minimize")} className={btn}>
        <Minus size={16} />
      </button>
      <button onClick={() => w.toggleMaximize()} title={maximized ? t("title.restore") : t("title.maximize")} className={btn}>
        {maximized ? <Copy size={13} className="-scale-x-100" /> : <Square size={13} />}
      </button>
      <button onClick={onClose} title={t("title.close")} className={cx(btn, "hover:!bg-red-600 hover:!text-white")}>
        <X size={17} />
      </button>
    </header>
  );
}
