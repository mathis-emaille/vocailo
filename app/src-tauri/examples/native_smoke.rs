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
    let t = std::time::Instant::now();
    let (segs, timing) = native::transcribe(&s, std::path::Path::new(&a[2]), a.len() > 3, None, &|p, st| eprintln!("{:>3.0}% {st}", p * 100.0))
        .expect("transcription");
    println!("{:.1}s · {timing:?}", t.elapsed().as_secs_f32());
    for r in segs {
        println!("[{:>6.2}-{:>6.2}] {:?} {:?} {}", r.start, r.end, r.speaker, r.lang, r.text);
    }
}
