import { Loader2, RefreshCw, SquareArrowOutUpRight } from "lucide-react";
import { motion } from "motion/react";
import { ClaudeStatus, Settings } from "../api";
import { t, useT } from "../i18n";
import { setDesktopAccess } from "./ClaudeCard";
import { ClaudeLogo } from "./Icons";
import { Info } from "./Tooltip";
import { cx, Toggle } from "./ui";

interface Props {
  claude: ClaudeStatus;
  settings: Settings;
  updateSettings: (s: Settings) => Promise<boolean>;
  toast: (t: string, kind?: "error" | "info") => void;
  hasSummary: boolean;
  summarizing: boolean;
  onSummarize: () => void;
  onDiscuss: () => void;
}

/** Claude actions on a transcribed session, in Claude's colors. */
export function ClaudePanel({ claude, settings, updateSettings, toast, hasSummary, summarizing, onSummarize, onDiscuss }: Props) {
  useT();
  return (
    <motion.section
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ type: "spring", stiffness: 380, damping: 32 }}
      className="relative mt-5 overflow-hidden rounded-2xl border border-claude/25 bg-panel p-4 sm:p-5"
    >
      <div className="pointer-events-none absolute -left-16 -top-20 h-48 w-48 rounded-full bg-claude/15 blur-3xl" />
      <div className="relative flex flex-wrap items-center gap-3">
        <div className="flex items-center gap-3">
          <span className="grid h-10 w-10 place-items-center rounded-xl bg-claude/15 ring-1 ring-claude/30">
            <ClaudeLogo size={22} />
          </span>
          <span className="text-base font-semibold">Claude</span>
        </div>

        <div className="ml-auto flex flex-wrap items-center gap-2">
          {(claude.cli || (claude.desktop && settings.claude_desktop_access)) && (
            <button
              onClick={onSummarize}
              disabled={summarizing}
              title={claude.cli ? (hasSummary ? t("claude.regenerate") : t("claude.summarizeHint")) : t("claude.summarizeDesktopHint")}
              className="inline-flex items-center gap-2 rounded-xl border border-claude/30 px-3.5 py-2 text-sm font-medium text-fg transition hover:bg-claude/10 disabled:opacity-60"
            >
              {summarizing ? <Loader2 size={15} className="animate-spin text-claude" /> : hasSummary ? <RefreshCw size={15} className="text-claude" /> : null}
              {summarizing ? t("claude.summarizing") : hasSummary ? t("claude.regenerate") : t("claude.summarize")}
            </button>
          )}
          <button
            onClick={onDiscuss}
            title={t(claude.desktop ? "claude.chatDesktopHint" : "claude.chatTerminalHint")}
            className="inline-flex items-center gap-2 rounded-xl bg-claude px-3.5 py-2 text-sm font-medium text-white shadow-lg shadow-claude/25 transition hover:brightness-110"
          >
            {t("claude.chat")} <SquareArrowOutUpRight size={14} className="opacity-80" />
          </button>
        </div>
      </div>

      {claude.desktop && (
        <div className="relative mt-4 flex items-center justify-between gap-3 border-t border-claude/15 pt-3">
          <div className="flex items-center gap-1.5 text-sm text-muted">
            <span className={cx("h-1.5 w-1.5 rounded-full", settings.claude_desktop_access ? "bg-emerald-400" : "bg-zinc-500")} />
            {t("claude.access")} <Info>{t("claude.accessHint")}</Info>
          </div>
          <Toggle checked={settings.claude_desktop_access} onChange={(v) => setDesktopAccess(v, settings, updateSettings, toast)} />
        </div>
      )}
    </motion.section>
  );
}
