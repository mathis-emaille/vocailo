//! Test du moteur local sans interface.
//! Usage : cargo run --release --example native_smoke -- <models_dir> <audio.mp3> [diarize]
use vocailo_lib::settings::Settings;
use vocailo_lib::transcribe::native;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    native::models::init_dirs(a[1].clone().into(), std::path::PathBuf::from("."));
    let hw = native::hardware();
    println!("{hw:#?}");
    println!("recommandé : {} ({})", native::models::recommend(hw).id, native::models::reason(hw));
    let s = Settings::default();
    println!("{:?}", native::status(&s));
    let diarize = a.len() > 3;
    if diarize && !native::models::diarization_installed() {
        eprintln!("téléchargement des modèles de diarisation...");
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(native::models::ensure_diarization(|d, tot| {
                if tot > 0 {
                    eprint!("\r  {:.1} / {:.1} Mo", d as f64 / 1e6, tot as f64 / 1e6);
                }
            }))
            .expect("téléchargement diarisation");
        eprintln!();
    }
    let speakers = a.get(4).and_then(|v| v.parse().ok());
    let t = std::time::Instant::now();
    let (segs, timing) = native::transcribe(&s, std::path::Path::new(&a[2]), diarize, speakers, &|p, st| eprintln!("{:>7.1}s {:>3.0}% {st}", t.elapsed().as_secs_f32(), p * 100.0))
        .expect("transcription");
    println!("{:.1}s · {timing:?}", t.elapsed().as_secs_f32());
    for r in segs {
        println!("[{:>6.2}-{:>6.2}] {:?} {:?} {}", r.start, r.end, r.speaker, r.lang, r.text);
    }
}
