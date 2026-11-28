use super::Transcript;
use crate::session::SessionMeta;
use std::collections::HashMap;

pub fn timestamp(t: f64) -> String {
    let t = t.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60)
}

fn duration(s: f64) -> String {
    let m = (s / 60.0).round() as u64;
    if m >= 60 {
        format!("{} h {:02} min", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}

/// Markdown lisible : en-tête, participants, puis tours de parole
/// (segments consécutifs d'un même locuteur fusionnés si la pause < 2 s).
pub fn render(meta: &SessionMeta, tr: &Transcript) -> String {
    let names: HashMap<&str, &str> = tr.speakers.iter().map(|s| (s.id.as_str(), s.name.as_str())).collect();
    let date = chrono::DateTime::parse_from_rfc3339(&meta.created_at)
        .map(|d| d.format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_else(|_| meta.created_at.clone());

    let mut used: Vec<&str> = Vec::new();
    for s in &tr.segments {
        let n = names.get(s.speaker.as_str()).copied().unwrap_or("?");
        if !used.contains(&n) {
            used.push(n);
        }
    }

    let mut md = format!("# {}\n\n", meta.title);
    md += &format!("- **Date :** {date}\n");
    md += &format!("- **Durée :** {}\n", duration(meta.duration_s));
    md += &format!("- **Participants :** {}\n", used.join(", "));
    md += &format!("- **Transcription :** {}\n", tr.engine);
    if let Some(c) = &tr.cost {
        md += &format!("- **Coût :** {:.4} $ ({:.1} min facturées)\n", c.usd, c.billed_minutes);
    }
    md += "\n---\n\n";

    let mut i = 0;
    while i < tr.segments.len() {
        let first = &tr.segments[i];
        let mut text = first.text.trim().to_string();
        let mut end = first.end;
        let mut j = i + 1;
        while j < tr.segments.len() {
            let s = &tr.segments[j];
            if s.speaker != first.speaker || s.start - end > 2.0 {
                break;
            }
            text.push(' ');
            text.push_str(s.text.trim());
            end = end.max(s.end);
            j += 1;
        }
        let name = names.get(first.speaker.as_str()).copied().unwrap_or("?");
        md += &format!("**[{}] {name} :** {text}\n\n", timestamp(first.start));
        i = j;
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{SessionMeta, Status};
    use crate::transcribe::{Segment, Speaker};

    #[test]
    fn merges_turns_and_names_speakers() {
        let meta = SessionMeta {
            id: "x".into(),
            title: "Brainstorm".into(),
            created_at: "2026-11-27T20:00:00+01:00".into(),
            status: Status::Ready,
            duration_s: 3720.0,
            tracks: vec![],
            mix: None,
            transcript: None,
            error: None,
            dir: String::new(),
            interrupted: false,
        };
        let seg = |s: f64, e: f64, sp: &str, t: &str| Segment { start: s, end: e, speaker: sp.into(), text: t.into(), lang: None };
        let tr = Transcript {
            engine: "test".into(),
            cost: None,
            created_at: String::new(),
            speakers: vec![
                Speaker { id: "mic1_me".into(), name: "Moi".into(), track: "mic1".into() },
                Speaker { id: "app2_s1".into(), name: "Alice".into(), track: "app2".into() },
            ],
            segments: vec![
                seg(1.0, 3.0, "mic1_me", "On push le commit ?"),
                seg(3.5, 5.0, "mic1_me", "Sur la branch main."),
                seg(6.0, 8.0, "app2_s1", "Yes, go."),
            ],
        };
        let md = render(&meta, &tr);
        assert!(md.contains("# Brainstorm"));
        assert!(md.contains("1 h 02 min"));
        assert!(md.contains("**[00:00:01] Moi :** On push le commit ? Sur la branch main."));
        assert!(md.contains("**[00:00:06] Alice :** Yes, go."));
        assert!(md.contains("Participants :** Moi, Alice"));
    }
}
