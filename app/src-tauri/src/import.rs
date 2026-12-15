//! Turns any audio or video file into a session: decoded to one mono 48 kHz WAV track, then
//! finalized like a recording.

use crate::audio::SAMPLE_RATE;
use crate::session::{SessionMeta, Status, TrackMeta};
use std::path::Path;

/// Creates the session folder and its metadata (status `Finalizing`), without decoding.
pub fn create(root: &Path, src: &Path) -> Result<SessionMeta, String> {
    if !src.is_file() {
        return Err(tr!("Fichier introuvable", "File not found", "Archivo no encontrado", "Datei nicht gefunden"));
    }
    let now = chrono::Local::now();
    let base = now.format("%Y-%m-%d_%H-%M-%S").to_string();
    let mut id = base.clone();
    let mut n = 2;
    while root.join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    let dir = root.join(&id);
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let title = if stem.trim().is_empty() { tr!("Fichier importé", "Imported file", "Archivo importado", "Importierte Datei") } else { stem.trim().to_string() };
    let folder = crate::session::source_dirs([title.as_str()]).remove(0);
    std::fs::create_dir_all(dir.join(&folder)).map_err(|e| tr!("Impossible de créer le dossier : {e}", "Could not create the folder: {e}", "No se pudo crear la carpeta: {e}", "Ordner konnte nicht erstellt werden: {e}"))?;
    let meta = SessionMeta {
        id,
        title: title.clone(),
        created_at: now.to_rfc3339(),
        status: Status::Finalizing,
        duration_s: 0.0,
        tracks: vec![TrackMeta { id: "file1".into(), kind: "file".into(), label: title, exe: None, wav: format!("{folder}/{folder}.wav"), mp3: None, error: None, issues: Vec::new() }],
        mix: None,
        transcript: None,
        error: None,
        dir: dir.to_string_lossy().into_owned(),
        interrupted: false,
    };
    meta.save(&dir)?;
    Ok(meta)
}

/// Decodes `src` into the session's WAV track. `progress` is 0..1 when the length is known.
pub fn decode(src: &Path, dir: &Path, meta: &SessionMeta, mut progress: impl FnMut(f32)) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 1, sample_rate: SAMPLE_RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(dir.join(&meta.tracks[0].wav), spec).map_err(|e| e.to_string())?;
    let mut rs = Resampler::default();
    let mut out = Vec::new();
    let mut read: u64 = 0;
    let mut last = 0f32;
    crate::transcribe::chunks::decode_mono(src, |sr, total, block| {
        out.clear();
        rs.push(block, sr, SAMPLE_RATE, &mut out);
        for s in &out {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).map_err(|e| e.to_string())?;
        }
        read += block.len() as u64;
        if let Some(total) = total.filter(|t| *t > 0) {
            let p = (read as f32 / total as f32).min(1.0);
            if p - last >= 0.01 {
                last = p;
                progress(p);
            }
        }
        Ok(())
    })?;
    let written = w.len();
    w.finalize().map_err(|e| e.to_string())?;
    if written == 0 {
        return Err(tr!("Aucun audio dans ce fichier.", "No audio in this file.", "No hay audio en este archivo.", "Keine Audiodaten in dieser Datei."));
    }
    Ok(())
}

/// Streaming linear interpolation: enough for speech, keeps memory flat on long files.
#[derive(Default)]
struct Resampler {
    /// Position of the next output sample, in input samples relative to `prev`.
    pos: f64,
    prev: Option<f32>,
}

impl Resampler {
    fn push(&mut self, x: &[f32], from: u32, to: u32, out: &mut Vec<f32>) {
        if from == to {
            out.extend_from_slice(x);
            return;
        }
        let step = from as f64 / to as f64;
        // Index -1 is the last sample of the previous block.
        let at = |i: isize| if i < 0 { self.prev.unwrap_or(x[0]) } else { x[i as usize] };
        let Some(&end) = x.last() else { return };
        let n = x.len() as f64;
        while self.pos < n - 1.0 {
            let p = self.pos;
            let i0 = p.floor() as isize;
            let f = (p - i0 as f64) as f32;
            out.push(at(i0) * (1.0 - f) + at(i0 + 1) * f);
            self.pos += step;
        }
        self.pos -= n;
        self.prev = Some(end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_keeps_length_across_blocks() {
        let x: Vec<f32> = (0..44_100).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut rs = Resampler::default();
        let mut out = Vec::new();
        for c in x.chunks(1152) {
            rs.push(c, 44_100, 48_000, &mut out);
        }
        assert!((out.len() as i64 - 48_000).abs() <= 2, "{}", out.len());
        assert!(out.iter().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn imports_a_stereo_wav_as_a_session() {
        let root = std::env::temp_dir().join(format!("vocailo-import-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let src = root.join("Réunion client.wav");
        let spec = hound::WavSpec { channels: 2, sample_rate: 44_100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&src, spec).unwrap();
        for i in 0..44_100 * 2 {
            let v = ((i as f32 * 0.05).sin() * 8000.0) as i16;
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();

        let meta = create(&root, &src).unwrap();
        assert_eq!(meta.title, "Réunion client");
        let dir = std::path::PathBuf::from(&meta.dir);
        decode(&src, &dir, &meta, |_| {}).unwrap();
        let meta = crate::finalize::finalize(&dir, meta, 64, false, |_| {}).unwrap();
        assert!((meta.duration_s - 2.0).abs() < 0.01, "{}", meta.duration_s);
        assert!(dir.join("reunion-client/reunion-client.mp3").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
