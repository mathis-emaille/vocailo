//! The recordings folder as a Claude workspace. A Claude Code session opens on it (not on one
//! meeting): it sees every meeting, and the root `CLAUDE.md` explains the layout.
//!
//! ```text
//! <recordings>/
//!   CLAUDE.md                 layout and conventions, read by Claude Code at start
//!   meetings.md               index of transcribed meetings: date, title, folder
//!   <YYYY-MM-DD_HH-MM-SS>/    one meeting
//!     transcript.md           source of truth
//!     summary.md              optional, by the Summarize button, Claude Desktop or the MCP server
//!     notes/                  what Claude writes about the meeting
//! ```
//!
//! Both files are rewritten only when their content changes. `CLAUDE.md` starts with a marker
//! line: without it (the user removed it), Vocailo leaves the file alone.

use super::{SUMMARY_FORMAT, SUMMARY_MD};
use crate::session::{self, SessionMeta};
use crate::transcribe::TRANSCRIPT_MD;
use std::path::Path;

pub const CLAUDE_MD: &str = "CLAUDE.md";
pub const INDEX_MD: &str = "meetings.md";
const MARKER: &str = "<!-- Written by Vocailo. Remove this line to keep your own version. -->";

/// Transcribed meetings, most recent first.
pub fn meetings(root: &Path) -> Vec<SessionMeta> {
    session::list(root).into_iter().filter(|m| m.transcript.is_some()).collect()
}

/// `2026-12-03 18:33`, local time of the recording.
pub fn date(meta: &SessionMeta) -> String {
    chrono::DateTime::parse_from_rfc3339(&meta.created_at)
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|_| meta.created_at.clone())
}

/// Writes `CLAUDE.md` and `meetings.md` at the root. `user`: name of the person who records.
pub fn sync(root: &Path, user: &str) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let claude = root.join(CLAUDE_MD);
    let ours = std::fs::read_to_string(&claude).map(|s| s.starts_with(MARKER)).unwrap_or(true);
    if ours {
        write_if_changed(&claude, &guide(user))?;
    }
    write_if_changed(&root.join(INDEX_MD), &index(&meetings(root)))
}

fn write_if_changed(path: &Path, text: &str) -> Result<(), String> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(());
    }
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn guide(user: &str) -> String {
    format!(
        "{MARKER}
# Meetings recorded with Vocailo

Each folder named `YYYY-MM-DD_HH-MM-SS` is one meeting, named after the time it started.
`{INDEX_MD}` lists the transcribed meetings with their titles: read it to find a meeting.

In a meeting folder:

- `{TRANSCRIPT_MD}`: the transcript, the source of truth. Title, date and participants at the
  top, then timestamped speaker turns. It comes from speech recognition: a few words may be
  wrong, and speakers named \"Speaker 1\", \"Speaker 2\"... were not identified.
- `{SUMMARY_MD}`: the summary, when one was made. Check details against the transcript.
- `notes/`: put here what you write about the meeting (follow-ups, emails, plans, answers).
- The audio (`mix.mp3`, one folder per source) and `.vocailo/` belong to the app: never modify
  or move them, and never rename a meeting folder.

{user} is the person who records: in the transcripts, \"{user}\" is them.

When asked to summarize a meeting, write the summary to `<meeting>/{SUMMARY_MD}` (Vocailo shows
that file next to the transcript). Format: {SUMMARY_FORMAT}

Answer in the user's language.
"
    )
}

fn index(list: &[SessionMeta]) -> String {
    let mut s = String::from("# Meetings\n\nMost recent first. Written by Vocailo.\n\n| Date | Title | Folder | Length | Summary |\n|---|---|---|---|---|\n");
    for m in list {
        let dir = Path::new(&m.dir);
        let folder = dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let summary = if dir.join(SUMMARY_MD).exists() { "yes" } else { "" };
        let title = m.title.replace('|', "/");
        s.push_str(&format!("| {} | {title} | `{folder}/` | {} min | {summary} |\n", date(m), (m.duration_s / 60.0).ceil()));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_claude_md_the_user_took_over() {
        let root = std::env::temp_dir().join(format!("vocailo-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        sync(&root, "Me").unwrap();
        let ours = std::fs::read_to_string(root.join(CLAUDE_MD)).unwrap();
        assert!(ours.starts_with(MARKER) && ours.contains("\"Me\" is them"));
        assert!(std::fs::read_to_string(root.join(INDEX_MD)).unwrap().contains("| Date | Title |"));
        std::fs::write(root.join(CLAUDE_MD), "mine").unwrap();
        sync(&root, "Me").unwrap();
        assert_eq!(std::fs::read_to_string(root.join(CLAUDE_MD)).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(&root);
    }
}
