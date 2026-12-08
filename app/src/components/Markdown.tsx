import { Fragment, ReactNode } from "react";
import { cx } from "./ui";

/** Inline Markdown: `**bold**`, `*italic*`, `` `code` ``. */
function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`|\*[^*\s][^*]*\*)/g).map((part, i) => {
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) return <strong key={i} className="font-semibold text-fg">{part.slice(2, -2)}</strong>;
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) return <code key={i} className="rounded bg-panel-2 px-1 text-[13px]">{part.slice(1, -1)}</code>;
    if (part.startsWith("*") && part.endsWith("*") && part.length > 2) return <em key={i}>{part.slice(1, -1)}</em>;
    return <Fragment key={i}>{part}</Fragment>;
  });
}

type Block = { kind: "h"; level: number; text: string } | { kind: "p"; text: string } | { kind: "ul" | "ol"; items: string[] };

function parse(md: string): Block[] {
  const blocks: Block[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push({ kind: "p", text: para.join(" ") });
    para = [];
  };
  for (const raw of md.split(/\r?\n/)) {
    const line = raw.trim();
    const h = line.match(/^(#{1,6})\s+(.*)$/);
    const ul = line.match(/^[-*+]\s+(.*)$/);
    const ol = line.match(/^\d+[.)]\s+(.*)$/);
    const last = blocks[blocks.length - 1];
    if (!line || /^(-{3,}|\*{3,})$/.test(line)) flush();
    else if (h) {
      flush();
      blocks.push({ kind: "h", level: h[1].length, text: h[2] });
    } else if (ul || ol) {
      flush();
      const kind = ul ? "ul" : "ol";
      const item = (ul ?? ol)![1];
      if (last?.kind === kind) last.items.push(item);
      else blocks.push({ kind, items: [item] });
    } else if (!para.length && (last?.kind === "ul" || last?.kind === "ol") && /^\s/.test(raw)) {
      last.items[last.items.length - 1] += " " + line;
    } else para.push(line);
  }
  flush();
  return blocks;
}

/** Small Markdown renderer for Claude's summaries: headings, paragraphs, lists, emphasis. */
export function Markdown({ text, className }: { text: string; className?: string }) {
  return (
    <div className={cx("space-y-3 text-[14.5px] leading-relaxed text-fg/90", className)}>
      {parse(text).map((b, i) => {
        if (b.kind === "h") return <h3 key={i} className={cx("font-semibold text-fg", b.level <= 2 ? "pt-2 text-base" : "text-sm")}>{inline(b.text)}</h3>;
        if (b.kind === "p") return <p key={i}>{inline(b.text)}</p>;
        const List = b.kind;
        return (
          <List key={i} className={cx("space-y-1 pl-5", b.kind === "ul" ? "list-disc marker:text-accent" : "list-decimal marker:text-muted")}>
            {b.items.map((it, j) => <li key={j}>{inline(it)}</li>)}
          </List>
        );
      })}
    </div>
  );
}
