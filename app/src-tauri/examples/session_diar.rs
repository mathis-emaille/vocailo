//! Diarisation d'une session sans Whisper : voix trouvées par piste, avec ou sans total imposé.
//! Usage : cargo run --release --example session_diar -- <models_dir> <total|auto> <piste.mp3>...
use vocailo_lib::transcribe::native;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    native::models::init_dirs(a[1].clone().into(), std::path::PathBuf::from("."));
    let total = a[2].parse().ok();
    let files: Vec<std::path::PathBuf> = a[3..].iter().map(Into::into).collect();
    let t = std::time::Instant::now();
    for (f, mut p) in files.iter().zip(native::prefetch_session(&files, total)) {
        let turns = p.wait().expect("tours").expect("diarisation");
        let mut time = std::collections::BTreeMap::<String, f64>::new();
        for r in &turns {
            *time.entry(r.speaker.clone()).or_default() += r.end - r.start;
        }
        println!("{:>6.1}s {} : {} voix {:?}", t.elapsed().as_secs_f32(), f.display(), time.len(), time.iter().map(|(k, v)| format!("{k}={v:.0}s")).collect::<Vec<_>>());
    }
}
