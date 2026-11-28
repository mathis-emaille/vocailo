//! Test sans interface : liste les sources, enregistre quelques secondes (micro + système,
//! + chaque appli qui joue du son) puis encode en MP3.
//! Usage : cargo run --example probe -- <dossier_sortie> [secondes]
use vocailo_lib::{audio, finalize, recorder::ActiveRecording};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "probe-out".into()));
    let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);

    let apps = audio::list_apps().expect("list_apps");
    println!("Applis avec session audio :");
    for a in &apps {
        println!("  - {} ({}) active={}", a.name, a.exe, a.active);
    }
    let devs = audio::list_input_devices().expect("devices");
    println!("Micros :");
    for d in &devs {
        println!("  - {} default={}", d.name, d.is_default);
    }

    let mut sources = vec![audio::SourceSpec::Mic { device_id: None }, audio::SourceSpec::System];
    // PROBE_APPS=discord.exe,opera.exe force la capture d'applis même silencieuses.
    let forced: Vec<String> = std::env::var("PROBE_APPS").unwrap_or_default().split(',').map(|s| s.trim().to_lowercase()).collect();
    for a in apps.iter().filter(|a| a.active || forced.contains(&a.exe)) {
        sources.push(audio::SourceSpec::App { exe: a.exe.clone(), name: a.name.clone() });
    }
    std::fs::create_dir_all(&out).unwrap();
    let (rec, warnings) = ActiveRecording::start(&out, sources, "probe".into(), "Moi").expect("start");
    for w in warnings {
        println!("AVERTISSEMENT : {w}");
    }
    for _ in 0..secs * 4 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let st = rec.status();
        let lv: Vec<String> = st.tracks.iter().map(|t| format!("{}={:.3}", t.label, t.level)).collect();
        println!("{:5.2}s  {}", st.elapsed, lv.join("  "));
    }
    let dir = rec.dir.clone();
    let meta = rec.stop();
    for t in &meta.tracks {
        let len = std::fs::metadata(dir.join(&t.wav)).map(|m| m.len()).unwrap_or(0);
        println!("piste {} ({}) : {} octets, erreur={:?}", t.id, t.label, len, t.error);
    }
    let meta = finalize::finalize(&dir, meta, 128, true, |_| {}).expect("finalize");
    println!("OK : durée {:.2}s, mix={:?}, dossier {}", meta.duration_s, meta.mix, dir.display());
    for t in &meta.tracks {
        println!("  {} -> {:?}", t.id, t.mp3);
    }
}
