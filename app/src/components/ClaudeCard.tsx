import { useEffect, useState } from "react";
import { api, ClaudeStatus, Settings } from "../api";
import { LANGS } from "../i18n";
import { Select } from "./Select";
import { t, useT } from "../i18n";
import { ClaudeLogo } from "./Icons";
import { Info } from "./Tooltip";
import { Badge, Card, Toggle } from "./ui";

type Toast = (t: string, kind?: "error" | "info") => void;

export async function setDesktopAccess(on: boolean, settings: Settings, updateSettings: (s: Settings) => Promise<boolean>, toast: Toast) {
  if (await updateSettings({ ...settings, claude_desktop_access: on })) toast(t(on ? "claude.accessOn" : "claude.accessOff"), "info");
}

export function ClaudeCard({ settings, updateSettings, toast }: { settings: Settings; updateSettings: (s: Settings) => Promise<boolean>; toast: Toast }) {
  useT();
  const [status, setStatus] = useState<ClaudeStatus | null>(null);
  useEffect(() => {
    api.claudeStatus().then(setStatus).catch(() => setStatus(null));
  }, []);
  if (!status) return null;

  const row = (label: string, found: boolean, hint: string) => (
    <div className="flex items-center gap-2 rounded-xl border border-line bg-bg px-4 py-3 text-sm font-medium">
      {label} <Info>{hint}</Info>
      <span className="ml-auto"><Badge tone={found ? "green" : "zinc"}>{t(found ? "claude.found" : "claude.missing")}</Badge></span>
    </div>
  );

  return (
    <Card title="Claude" icon={<ClaudeLogo size={16} />} actions={!status.cli && !status.desktop ? <Info>{t("claude.noneHint")}</Info> : undefined}>
      <div className="space-y-3">
        {row(t("claude.desktop"), status.desktop, t("claude.desktopHint"))}
        {row(t("claude.code"), !!status.cli, t("claude.codeHint"))}
        {(status.cli || status.desktop) && (
          <div className="flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
            <div className="flex items-center gap-1.5 text-sm font-medium">
              {t("claude.aiLanguage")} <Info>{t("claude.aiLanguageHint")}</Info>
            </div>
            <Select
              className="w-44"
              value={settings.ai_language}
              onChange={(v) => updateSettings({ ...settings, ai_language: v })}
              options={[{ value: "", label: t("claude.sameAsApp") }, ...LANGS.map((l) => ({ value: l.id as string, label: l.label }))]}
            />
          </div>
        )}
        {status.desktop && (
          <div className="flex items-center justify-between gap-4 rounded-xl border border-line bg-bg px-4 py-3">
            <div className="flex items-center gap-1.5 text-sm font-medium">
              {t("claude.access")} <Info>{t("claude.accessHint")}</Info>
            </div>
            <Toggle checked={settings.claude_desktop_access} onChange={(v) => setDesktopAccess(v, settings, updateSettings, toast)} />
          </div>
        )}
      </div>
    </Card>
  );
}
