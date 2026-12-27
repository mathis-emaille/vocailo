import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, motion } from "motion/react";
import { AudioLines, Minus, Square, Copy, X, PictureInPicture2, Moon, Sun, MoonStar, SunDim } from "lucide-react";
import { fmtDuration, RecordStatus } from "../api";
import { cx } from "./ui";
import { useContextMenu } from "./ContextMenu";
import { isMac, isTheme, THEMES, type Theme } from "../theme";
import { useT } from "../i18n";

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
  const [focused, setFocused] = useState(true);

  useEffect(() => {
    if (isMac) document.documentElement.classList.add("mac");
    const w = getCurrentWindow();
    const syncMax = (v: boolean) => {
      setMaximized(v);
      document.documentElement.classList.toggle("maximized", v);
    };
    const syncFocus = (v: boolean) => {
      setFocused(v);
      document.documentElement.classList.toggle("unfocused", !v);
    };
    w.isMaximized().then(syncMax);
    w.isFocused().then(syncFocus);
    const unResize = w.onResized(() => w.isMaximized().then(syncMax));
    const unFocus = w.onFocusChanged(({ payload }) => syncFocus(payload));
    return () => {
      unResize.then((f) => f());
      unFocus.then((f) => f());
    };
  }, []);

  const w = getCurrentWindow();
  const openThemeMenu = (e: React.MouseEvent<HTMLButtonElement>) => {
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
  };

  const recBadge = (
    <AnimatePresence>
    {status && (
      <motion.div
        initial={{ opacity: 0, scale: 0.7, x: isMac ? 0 : -10 }}
        animate={{ opacity: 1, scale: 1, x: 0 }}
        exit={{ opacity: 0, scale: 0.7 }}
        transition={{ type: "spring", stiffness: 400, damping: 28 }}
        data-tauri-drag-region className={cx("pointer-events-none flex items-center gap-2 rounded-full bg-red-500/15 px-2.5 py-0.5 text-xs font-medium text-red-300", !isMac && "ml-4")}>
        <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-red-400" />
        <span className="font-mono tabular-nums">{fmtDuration(status.elapsed)}</span>
      </motion.div>
    )}
    </AnimatePresence>
  );

  if (isMac) {
    const toolBtn = "grid h-7 w-7 place-items-center rounded-md text-zinc-400 transition hover:bg-fg/10 hover:text-zinc-100";
    const dotBase = "grid h-3 w-3 place-items-center rounded-full ring-1 ring-inset transition-colors";
    const idleDot = "bg-fg/15 ring-fg/10";

    return (
      <header
        data-tauri-drag-region
        onDoubleClick={() => w.toggleMaximize()}
        className="relative z-30 flex h-10 shrink-0 items-center border-b border-line bg-panel/80 px-3.5 backdrop-blur"
      >
        <div className="group/lights z-10 flex items-center gap-2">
          <button
            onClick={onClose}
            onDoubleClick={(e) => e.stopPropagation()}
            title={t("title.close")}
            className={cx(dotBase, focused ? "bg-[#FF5F56] ring-black/15" : cx(idleDot, "group-hover/lights:bg-[#FF5F56] group-hover/lights:ring-black/15"))}
          >
            <svg viewBox="0 0 8 8" className="h-2 w-2 text-[#4d0000] opacity-0 transition-opacity group-hover/lights:opacity-100">
              <path d="M1.5 1.5l5 5M6.5 1.5l-5 5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
            </svg>
          </button>
          <button
            onClick={() => w.minimize()}
            onDoubleClick={(e) => e.stopPropagation()}
            title={t("title.minimize")}
            className={cx(dotBase, focused ? "bg-[#FFBD2E] ring-black/15" : cx(idleDot, "group-hover/lights:bg-[#FFBD2E] group-hover/lights:ring-black/15"))}
          >
            <svg viewBox="0 0 8 8" className="h-2 w-2 text-[#6e4400] opacity-0 transition-opacity group-hover/lights:opacity-100">
              <path d="M1.5 4h5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
            </svg>
          </button>
          <button
            onClick={() => w.toggleMaximize()}
            onDoubleClick={(e) => e.stopPropagation()}
            title={maximized ? t("title.restore") : t("title.maximize")}
            className={cx(dotBase, focused ? "bg-[#27C93F] ring-black/15" : cx(idleDot, "group-hover/lights:bg-[#27C93F] group-hover/lights:ring-black/15"))}
          >
            <svg viewBox="0 0 8 8" className="h-2 w-2 text-[#005200] opacity-0 transition-opacity group-hover/lights:opacity-100">
              {maximized ? (
                <path d="M1.2 4.4h2.4v2.4M6.8 3.6H4.4V1.2" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
              ) : (
                <path d="M1.5 3.8V1.5h2.3M6.5 4.2v2.3H4.2" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
              )}
            </svg>
          </button>
        </div>

        <div data-tauri-drag-region className="pointer-events-none absolute inset-x-0 flex items-center justify-center gap-3">
          <div className="flex items-center gap-2">
            <div className="grid h-5 w-5 place-items-center rounded-md bg-gradient-to-br from-accent to-accent-2">
              <AudioLines size={12} className="text-white" />
            </div>
            <span className={cx("text-[13px] font-semibold tracking-tight transition-opacity", !focused && "opacity-60")}>Vocailo</span>
          </div>
          {recBadge}
        </div>

        <div data-tauri-drag-region className="h-full flex-1" />

        <div className="z-10 flex items-center gap-1" onDoubleClick={(e) => e.stopPropagation()}>
          <button onClick={openThemeMenu} title={t("appearance.theme")} className={toolBtn}>
            <ThemeIcon size={15} />
          </button>
          <button onClick={onPip} title={t("title.pip")} className={toolBtn}>
            <PictureInPicture2 size={15} />
          </button>
        </div>
      </header>
    );
  }

  const btn = "grid h-full w-12 place-items-center text-zinc-400 transition hover:bg-fg/10 hover:text-zinc-100";

  return (
    <header data-tauri-drag-region className="relative z-30 flex h-10 shrink-0 items-center border-b border-line bg-panel/80 pl-3 backdrop-blur">
      <div data-tauri-drag-region className="pointer-events-none flex items-center gap-2">
        <div className="grid h-6 w-6 place-items-center rounded-lg bg-gradient-to-br from-accent to-accent-2">
          <AudioLines size={14} className="text-white" />
        </div>
        <span className="text-[13px] font-semibold tracking-tight">Vocailo</span>
      </div>

      {recBadge}

      <div data-tauri-drag-region className="h-full flex-1" />

      <button onClick={openThemeMenu} title={t("appearance.theme")} className={cx(btn, "w-11")}>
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
