use super::Transcript;
use crate::l10n::{lang, Lang};
use crate::session::SessionMeta;
use std::collections::HashMap;

pub fn timestamp(t: f64) -> String {
    let t = t.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60)
}

fn duration(s: f64) -> String {
    let m = (s / 60.0).round() as u64;
    if m >= 60 {
        let (h, m) = (m / 60, m % 60);
        format!("{h} h {m:02} min")
    } else {
        format!("{m} min")
    }
}

/// Markdown lisible : en-tête, participants, puis tours de parole
/// (segments consécutifs d'un même locuteur fusionnés si la pause < 2 s).
pub fn render(meta: &SessionMeta, tr: &Transcript) -> String {
    let names: HashMap<&str, &str> = tr.speakers.iter().map(|s| (s.id.as_str(), s.name.as_str())).collect();
    let l = lang();
    // Français : espace avant les deux-points.
    let colon = if l == Lang::Fr { " :" } else { ":" };
    let fmt = l.pick(["%d/%m/%Y %H:%M", "%Y-%m-%d %H:%M", "%d/%m/%Y %H:%M", "%d.%m.%Y %H:%M"]);
    let date = chrono::DateTime::parse_from_rfc3339(&meta.created_at)
        .map(|d| d.format(fmt).to_string())
        .unwrap_or_else(|_| meta.created_at.clone());

    let mut used: Vec<&str> = Vec::new();
    for s in &tr.segments {
        let n = names.get(s.speaker.as_str()).copied().unwrap_or("?");
        if !used.contains(&n) {
            used.push(n);
        }
    }

    let mut md = format!("# {}\n\n", meta.title);
    let [date_l, dur_l, part_l, tr_l, cost_l] = l.pick([
        ["Date", "Durée", "Participants", "Transcription", "Coût"],
        ["Date", "Duration", "Participants", "Transcription", "Cost"],
        ["Fecha", "Duración", "Participantes", "Transcripción", "Coste"],
        ["Datum", "Dauer", "Teilnehmer", "Transkription", "Kosten"],
    ]);
    md += &format!("- **{date_l}{colon}** {date}\n");
    md += &format!("- **{dur_l}{colon}** {}\n", duration(meta.duration_s));
    md += &format!("- **{part_l}{colon}** {}\n", used.join(", "));
    md += &format!("- **{tr_l}{colon}** {}\n", tr.engine);
    if let Some(c) = &tr.cost {
        let (usd, min) = (c.usd, c.billed_minutes);
        let billed = tr!("{min:.1} min facturées", "{min:.1} min billed", "{min:.1} min facturados", "{min:.1} Min. abgerechnet");
        md += &format!("- **{cost_l}{colon}** {usd:.4} $ ({billed})\n");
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
        md += &format!("**[{}] {name}{colon}** {text}\n\n", timestamp(first.start));
        i = j;
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{SessionMeta, Status};
    use crate::transcribe::{Segment, Speaker};

    fn meta() -> SessionMeta {
        SessionMeta {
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
        }
    }

    fn transcript() -> Transcript {
        let seg = |s: f64, e: f64, sp: &str, t: &str| Segment { start: s, end: e, speaker: sp.into(), text: t.into(), lang: None };
        Transcript {
            engine: "test".into(),
            cost: None,
            stats: None,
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
        }
    }

    // La langue est globale : un seul test pour éviter les courses entre tests parallèles.
    #[test]
    fn renders_in_each_language() {
        let (meta, tr) = (meta(), transcript());
        crate::l10n::set(Lang::Fr);
        let md = render(&meta, &tr);
        assert!(md.contains("# Brainstorm"));
        assert!(md.contains("1 h 02 min"));
        assert!(md.contains("**[00:00:01] Moi :** On push le commit ? Sur la branch main."));
        assert!(md.contains("**[00:00:06] Alice :** Yes, go."));
        assert!(md.contains("Participants :** Moi, Alice"));

        assert!(md.contains("- **Date :** 27/11/2026 20:00"));
        assert!(md.contains("- **Durée :** 1 h 02 min"));

        crate::l10n::set(Lang::En);
        let md = render(&meta, &tr);
        assert!(md.contains("- **Date:** 2026-11-27 20:00"));
        assert!(md.contains("- **Duration:** 1 h 02 min"));
        assert!(md.contains("- **Participants:** Moi, Alice"));
        assert!(md.contains("- **Transcription:** test"));
        assert!(md.contains("**[00:00:06] Alice:** Yes, go."));

        crate::l10n::set(Lang::Es);
        let md = render(&meta, &tr);
        assert!(md.contains("- **Fecha:** 27/11/2026 20:00"));
        assert!(md.contains("- **Duración:** 1 h 02 min"));
        assert!(md.contains("- **Participantes:** Moi, Alice"));
        assert!(md.contains("- **Transcripción:** test"));

        crate::l10n::set(Lang::De);
        let md = render(&meta, &tr);
        assert!(md.contains("- **Datum:** 27.11.2026 20:00"));
        assert!(md.contains("- **Dauer:** 1 h 02 min"));
        assert!(md.contains("- **Teilnehmer:** Moi, Alice"));
        assert!(md.contains("- **Transkription:** test"));
    }
}
