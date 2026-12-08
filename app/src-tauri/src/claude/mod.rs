//! Claude integration, active only when Claude is installed. Everything goes through the
//! user's own Claude login: Vocailo never sees a key.

pub mod desktop;
pub mod mcp;
pub mod workspace;

use crate::l10n::Lang;
use crate::session::SessionMeta;
use crate::transcribe::TRANSCRIPT_MD;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SUMMARY_MD: &str = "summary.md";
const SUMMARY_MODEL: &str = "sonnet";
const SUMMARY_EFFORT: &str = "low";
const SUMMARY_TIMEOUT: Duration = Duration::from_secs(600);

/// Shared by the CLI prompt, `CLAUDE.md` and the MCP server, so a summary written from Claude
/// Desktop looks like one made by the button.
pub const SUMMARY_FORMAT: &str = "Markdown, in the language spoken in the meeting. \
A short overview paragraph (3 to 5 sentences) with no heading above it, then level-2 headings \
written in the meeting's language for: key points, decisions, action items (who, what, when if \
stated), open questions. Leave out a section that would be empty. Use the speakers' names as they \
appear. Bullets of one or two lines. Never add anything the transcript does not say.";

/// One summary run at a time per session.
static RUNNING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// `cli`: path of the Claude Code CLI.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Status {
    pub cli: Option<String>,
    pub desktop: bool,
}

impl Status {
    pub fn detect() -> Self {
        Status { cli: find_cli().map(|p| p.to_string_lossy().into_owned()), desktop: desktop_installed() }
    }
    pub fn any(&self) -> bool {
        self.cli.is_some() || self.desktop
    }
}

#[cfg(windows)]
const NAMES: &[&str] = &["claude.exe", "claude.cmd"];
#[cfg(not(windows))]
const NAMES: &[&str] = &["claude"];

/// `PATH` first, then the installers' folders: an app started from the desktop may not see a
/// `PATH` changed after login.
pub fn find_cli() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = dirs::home_dir() {
        dirs.push(h.join(".local").join("bin"));
        dirs.push(h.join(".claude").join("local"));
    }
    #[cfg(windows)]
    if let Some(a) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(a).join("npm"));
    }
    #[cfg(not(windows))]
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs.iter().flat_map(|d| NAMES.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// Claude Desktop registers the `claude://` scheme (also as an MSIX package).
#[cfg(windows)]
fn desktop_installed() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CLASSES_ROOT, KEY_READ};
    let mut key = HKEY::default();
    unsafe {
        let ok = RegOpenKeyExW(HKEY_CLASSES_ROOT, w!("claude"), Some(0), KEY_READ, &mut key).is_ok();
        if ok {
            let _ = RegCloseKey(key);
        }
        ok
    }
}

#[cfg(target_os = "macos")]
fn desktop_installed() -> bool {
    let user = dirs::home_dir().map(|h| h.join("Applications/Claude.app"));
    Path::new("/Applications/Claude.app").exists() || user.is_some_and(|p| p.exists())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn desktop_installed() -> bool {
    false
}

fn not_found() -> String {
    tr!("Claude introuvable sur cet ordinateur.", "Claude was not found on this computer.", "No se encontró Claude en este equipo.", "Claude wurde auf diesem Computer nicht gefunden.")
}

fn no_transcript() -> String {
    tr!("Pas de transcription", "No transcript", "No hay transcripción", "Keine Transkription")
}

pub fn load_summary(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(SUMMARY_MD)).ok().filter(|s| !s.trim().is_empty())
}

pub fn save_summary(dir: &Path, text: &str) -> Result<(), String> {
    std::fs::write(dir.join(SUMMARY_MD), format!("{}\n", text.trim())).map_err(|e| e.to_string())
}

/// `false` if the session is already being summarized.
pub fn begin(id: &str) -> bool {
    RUNNING.lock().unwrap().get_or_insert_with(HashSet::new).insert(id.to_string())
}

pub fn end(id: &str) {
    if let Some(set) = RUNNING.lock().unwrap().as_mut() {
        set.remove(id);
    }
}

/// Also writes `summary.md`. Blocking: call it from a thread.
pub fn summarize(dir: &Path) -> Result<String, String> {
    let exe = find_cli().ok_or_else(not_found)?;
    let transcript = std::fs::read_to_string(dir.join(TRANSCRIPT_MD)).map_err(|_| no_transcript())?;
    let mut cmd = Command::new(&exe);
    cmd.args(["-p", "--model", SUMMARY_MODEL, "--effort", SUMMARY_EFFORT, "--output-format", "json", "--no-session-persistence"])
        // No tools and none of the user's MCP servers: their definitions can outweigh the transcript.
        .args(["--tools", "", "--strict-mcp-config", "--system-prompt", "You write faithful, concise meeting summaries."])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| format!("claude: {e}"))?;

    // Writes and reads on their own threads: a long transcript fills the pipes.
    let mut stdin = child.stdin.take().unwrap();
    let input = format!("Summarize the meeting transcript below. Format: {SUMMARY_FORMAT} Output only the summary, with no preamble and no closing remark.\n\nTranscript:\n\n{transcript}");
    std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let drain = |mut r: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = r.read_to_string(&mut s);
            s
        })
    };
    let out = drain(Box::new(child.stdout.take().unwrap()));
    let err = drain(Box::new(child.stderr.take().unwrap()));

    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if start.elapsed() > SUMMARY_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(tr!("Claude n'a pas répondu à temps.", "Claude did not answer in time.", "Claude no respondió a tiempo.", "Claude hat nicht rechtzeitig geantwortet."));
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();

    let summary = parse_result(&out).map_err(|e| {
        let detail = if e.is_empty() { err.trim().lines().last().unwrap_or("").to_string() } else { e };
        if detail.is_empty() { format!("claude: {status}") } else { format!("Claude: {detail}") }
    })?;
    save_summary(dir, &summary)?;
    Ok(summary)
}

/// Text of a `--output-format json` answer. `Err` holds Claude's message ("Not logged in"...),
/// empty when the output is not that JSON at all.
fn parse_result(out: &str) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Answer {
        #[serde(default)]
        is_error: bool,
        #[serde(default)]
        result: String,
    }
    // The JSON is the last line starting with `{` (a warning may come first).
    let line = out.lines().rev().find(|l| l.trim_start().starts_with('{')).unwrap_or("");
    match serde_json::from_str::<Answer>(line) {
        Ok(a) if !a.is_error && !a.result.trim().is_empty() => Ok(a.result),
        Ok(a) => Err(a.result.trim().to_string()),
        Err(_) => Err(out.trim().lines().last().unwrap_or("").to_string()),
    }
}

pub enum Chat {
    /// `claude://` link for Claude Desktop: the caller opens it.
    Link(String),
    Terminal,
}

/// Opens on the recordings folder (`root`), not the meeting. Claude Desktop when installed
/// (message pre-filled, not sent), else the CLI in a terminal.
pub fn open_chat(root: &Path, user: &str, lang: Lang, dir: &Path, meta: &SessionMeta, status: &Status) -> Result<Chat, String> {
    if !dir.join(TRANSCRIPT_MD).exists() {
        return Err(no_transcript());
    }
    workspace::sync(root, user)?;
    let folder = dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let prompt = first_message(lang, &plain(&meta.title), &folder);
    if status.desktop {
        use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
        let enc = |s: &str| utf8_percent_encode(s, NON_ALPHANUMERIC).to_string();
        return Ok(Chat::Link(format!("claude://code/new?folder={}&q={}", enc(&root.to_string_lossy()), enc(&prompt))));
    }
    let exe = find_cli().ok_or_else(not_found)?;
    spawn_terminal(&exe, &[prompt], root)?;
    Ok(Chat::Terminal)
}

/// `claude://` link to a new Claude Desktop chat that summarizes the meeting through the MCP
/// server and saves it with `save_summary`. Pre-filled, the user sends it.
pub fn summary_link(lang: Lang, dir: &Path, meta: &SessionMeta) -> Result<String, String> {
    if !dir.join(TRANSCRIPT_MD).exists() {
        return Err(no_transcript());
    }
    let id = dir.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let title = plain(&meta.title);
    let q = lang.pick([
        "Résume la réunion Vocailo « {title} » (id {id}) : lis-la avec get_meeting, écris la synthèse, puis enregistre-la avec save_summary.",
        "Summarize the Vocailo meeting \"{title}\" (id {id}): read it with get_meeting, write the summary, then save it with save_summary.",
        "Resume la reunión de Vocailo \"{title}\" (id {id}): léela con get_meeting, escribe el resumen y guárdalo con save_summary.",
        "Fasse das Vocailo-Meeting \"{title}\" (ID {id}) zusammen: lies es mit get_meeting, schreibe die Zusammenfassung und speichere sie mit save_summary.",
    ])
    .replace("{title}", &title)
    .replace("{id}", &id);
    use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
    Ok(format!("claude://claude.ai/new?q={}", utf8_percent_encode(&q, NON_ALPHANUMERIC)))
}

/// Sent as the user's message, in the AI language setting.
fn first_message(lang: Lang, title: &str, folder: &str) -> String {
    lang.pick([
        "Parlons de la réunion « {title} » ({folder}/). Lis summary.md s'il existe et transcript.md, puis aide-moi à y réfléchir.",
        "Let's talk about the meeting \"{title}\" ({folder}/). Read summary.md if it exists and transcript.md, then help me think it over.",
        "Hablemos de la reunión \"{title}\" ({folder}/). Lee summary.md si existe y transcript.md, y ayúdame a reflexionar.",
        "Lass uns über das Meeting \"{title}\" ({folder}/) sprechen. Lies summary.md, falls vorhanden, und transcript.md, dann hilf mir beim Nachdenken.",
    ])
    .replace("{title}", title)
    .replace("{folder}", folder)
}

/// Plain characters only: the text passes through a command line (`claude.cmd` goes through cmd.exe).
fn plain(title: &str) -> String {
    let t: String = title.chars().filter(|c| c.is_alphanumeric() || " -_.,'()".contains(*c)).take(80).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(windows)]
fn spawn_terminal(exe: &Path, args: &[String], dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // Own console, so the system's default terminal opens.
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    Command::new(exe).args(args).current_dir(dir).creation_flags(CREATE_NEW_CONSOLE).spawn().map(|_| ()).map_err(|e| format!("claude: {e}"))
}

#[cfg(target_os = "macos")]
fn spawn_terminal(exe: &Path, args: &[String], dir: &Path) -> Result<(), String> {
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let mut line = format!("cd {} && {}", quote(&dir.to_string_lossy()), quote(&exe.to_string_lossy()));
    for a in args {
        line.push(' ');
        line.push_str(&quote(a));
    }
    let script = format!("tell application \"Terminal\"\nactivate\ndo script \"{}\"\nend tell", line.replace('\\', "\\\\").replace('"', "\\\""));
    Command::new("osascript").args(["-e", &script]).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn spawn_terminal(exe: &Path, args: &[String], dir: &Path) -> Result<(), String> {
    Command::new("x-terminal-emulator").arg("-e").arg(exe).args(args).current_dir(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_cli_answer() {
        let ok = r#"{"type":"result","is_error":false,"result":"Hello"}"#;
        assert_eq!(parse_result(&format!("warning\n{ok}\n")), Ok("Hello".into()));
        let ko = r#"{"type":"result","is_error":true,"result":"Not logged in"}"#;
        assert_eq!(parse_result(ko), Err("Not logged in".into()));
        assert_eq!(parse_result("boom"), Err("boom".into()));
    }

    #[test]
    fn titles_are_made_plain() {
        assert_eq!(plain("Point \"hebdo\" & co;  l'équipe %PATH%"), "Point hebdo co l'équipe PATH");
    }
}
