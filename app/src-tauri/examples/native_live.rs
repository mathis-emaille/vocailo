//! Compares `native::Live` with one-shot transcription. Audio is replayed in real time (100 ms
//! chunks), so the tail time is the wait after listening ends.
//! Usage: cargo run --release --example native_live -- <models_dir> <dictation_dir> [model]
use std::time::{Duration, Instant};
use vocailo_lib::dictation::history;
use vocailo_lib::settings::Settings;
use vocailo_lib::transcribe::native;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    native::models::init_dirs(a[1].clone().into(), std::path::PathBuf::from("."));
    let mut s = Settings::default();
    if let Some(m) = a.get(3) {
        s.local_model = m.clone();
    }
    let audio = history::read_audio(std::path::Path::new(&a[2]));
    println!("audio : {:.1} s", audio.len() as f64 / 16_000.0);
    native::warm(&s);

    // Uncounted GPU warmup pass. Also checks that two identical passes give the same text,
    // otherwise a difference comes from the engine.
    let (first, _) = native::transcribe_pcm(&s, &audio, false, None, &|_, _| {}).expect("transcription d'un bloc");
    let t = Instant::now();
    let (whole, _) = native::transcribe_pcm(&s, &audio, false, None, &|_, _| {}).expect("transcription d'un bloc");
    let whole_ms = t.elapsed().as_millis();

    let mut live = native::Live::new(&s).expect("Live");
    let step = 1_600;
    let start = Instant::now();
    for (i, c) in audio.chunks(step).enumerate() {
        live.push(c).expect("push");
        let due = Duration::from_millis(((i + 1) * step / 16) as u64);
        if let Some(wait) = due.checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
    }
    let t = Instant::now();
    let (segs, timing) = live.finish().expect("finish");
    let tail_ms = t.elapsed().as_millis();

    let text = |v: &[vocailo_lib::transcribe::RawSeg]| v.iter().map(|r| r.text.trim()).collect::<Vec<_>>().join(" ");
    let (w, l) = (text(&whole), text(&segs));
    println!("d'un bloc : {whole_ms} ms\nau fil de l'eau, attente à la fin : {tail_ms} ms\n{timing:?}");
    println!("deux passes d'un bloc identiques : {}", text(&first) == w);
    println!("identique : {}", w == l);
    if w != l {
        println!("--- d'un bloc\n{w}\n--- au fil de l'eau\n{l}");
    }
}
