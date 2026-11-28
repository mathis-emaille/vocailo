//! Après l'arrêt (ou lors d'une récupération après crash) :
//! réparation des en-têtes WAV, encodage MP3 de chaque piste (pour la transcription)
//! et du mixage final, en streaming pour ne pas charger des heures d'audio en mémoire.

use crate::audio::SAMPLE_RATE;
use crate::session::{SessionMeta, Status};
use mp3lame_encoder::{Bitrate, Builder, Encoder, FlushNoGap, Mode, MonoPcm, Quality};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Corrige les tailles RIFF/data d'un WAV dont l'écriture a été interrompue.
pub fn repair_wav(path: &Path) -> Result<(), String> {
    let mut f = OpenOptions::new().read(true).write(true).open(path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut head = vec![0u8; 4096.min(len as usize)];
    f.read_exact(&mut head).map_err(|e| e.to_string())?;
    if head.len() < 12 || &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return Err(format!("{} n'est pas un WAV valide", path.display()));
    }
    let mut pos = 12usize;
    while pos + 8 <= head.len() {
        let id = &head[pos..pos + 4];
        let size = u32::from_le_bytes(head[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if id == b"data" {
            let data_off = (pos + 8) as u64;
            let mut data_len = len.saturating_sub(data_off);
            if data_len % 2 == 1 {
                data_len -= 1;
                f.set_len(data_off + data_len).map_err(|e| e.to_string())?;
            }
            f.seek(SeekFrom::Start(4)).map_err(|e| e.to_string())?;
            f.write_all(&((data_off + data_len - 8) as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            f.seek(SeekFrom::Start(pos as u64 + 4)).map_err(|e| e.to_string())?;
            f.write_all(&(data_len as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            return Ok(());
        }
        pos += 8 + size + (size & 1);
    }
    Err(format!("Bloc data introuvable dans {}", path.display()))
}

fn bitrate(kbps: u32) -> Bitrate {
    match kbps {
        0..=48 => Bitrate::Kbps48,
        49..=64 => Bitrate::Kbps64,
        65..=96 => Bitrate::Kbps96,
        97..=128 => Bitrate::Kbps128,
        129..=160 => Bitrate::Kbps160,
        161..=192 => Bitrate::Kbps192,
        _ => Bitrate::Kbps256,
    }
}

fn mono_encoder(kbps: u32) -> Result<Encoder, String> {
    mono_encoder_at(kbps, SAMPLE_RATE)
}

fn mono_encoder_at(kbps: u32, rate: u32) -> Result<Encoder, String> {
    let e = |err: mp3lame_encoder::BuildError| tr!("Encodeur MP3 : {err}", "MP3 encoder: {err}", "Codificador MP3: {err}", "MP3-Encoder: {err}");
    let mut b = Builder::new().ok_or_else(|| tr!("Impossible de créer l'encodeur MP3", "Could not create the MP3 encoder", "No se pudo crear el codificador MP3", "MP3-Encoder konnte nicht erstellt werden"))?;
    b.set_num_channels(1).map_err(e)?;
    b.set_sample_rate(rate).map_err(e)?;
    b.set_brate(bitrate(kbps)).map_err(e)?;
    b.set_mode(Mode::Mono).map_err(e)?;
    b.set_quality(Quality::Good).map_err(e)?;
    b.build().map_err(e)
}

struct Mp3Out {
    enc: Encoder,
    out: BufWriter<File>,
    buf: Vec<u8>,
}

impl Mp3Out {
    fn new(path: &Path, kbps: u32) -> Result<Self, String> {
        Ok(Self {
            enc: mono_encoder(kbps)?,
            out: BufWriter::new(File::create(path).map_err(|e| e.to_string())?),
            buf: Vec::new(),
        })
    }
    fn write(&mut self, samples: &[f32]) -> Result<(), String> {
        self.buf.clear();
        self.buf.reserve(mp3lame_encoder::max_required_buffer_size(samples.len()));
        self.enc.encode_to_vec(MonoPcm(samples), &mut self.buf).map_err(|e| e.to_string())?;
        self.out.write_all(&self.buf).map_err(|e| e.to_string())
    }
    fn finish(mut self) -> Result<(), String> {
        self.buf.clear();
        self.buf.reserve(7200);
        self.enc.flush_to_vec::<FlushNoGap>(&mut self.buf).map_err(|e| e.to_string())?;
        self.out.write_all(&self.buf).map_err(|e| e.to_string())?;
        self.out.flush().map_err(|e| e.to_string())
    }
}

/// Encode de l'audio mono en mémoire dans un MP3 (dictée envoyée à un moteur externe).
pub fn write_mp3(path: &Path, samples: &[f32], rate: u32, kbps: u32) -> Result<(), String> {
    let mut out = Mp3Out { enc: mono_encoder_at(kbps, rate)?, out: BufWriter::new(File::create(path).map_err(|e| e.to_string())?), buf: Vec::new() };
    for c in samples.chunks(rate as usize) {
        out.write(c)?;
    }
    out.finish()
}

/// Limiteur doux : linéaire jusqu'à 0.8, compression au-delà, jamais > 1.
fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 {
        x
    } else {
        x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh())
    }
}

/// Bitrate des MP3 par piste (destinés à la transcription : compacts pour l'upload).
const TRACK_KBPS: u32 = 64;

pub fn finalize(
    dir: &Path,
    mut meta: SessionMeta,
    mix_kbps: u32,
    keep_wav: bool,
    mut progress: impl FnMut(f32),
) -> Result<SessionMeta, String> {
    let mut readers = Vec::new();
    let mut outs = Vec::new();
    let mut total: u64 = 0;
    for t in &meta.tracks {
        let wav = dir.join(&t.wav);
        if !wav.exists() {
            readers.push(None);
            outs.push(None);
            continue;
        }
        repair_wav(&wav)?;
        let r = hound::WavReader::open(&wav).map_err(|e| format!("{} : {e}", t.wav))?;
        total = total.max(r.duration() as u64);
        readers.push(Some(r));
        // À côté du WAV : dans le dossier de la source.
        let mp3 = std::path::Path::new(&t.wav).with_extension("mp3").to_string_lossy().replace('\\', "/");
        outs.push(Some((Mp3Out::new(&dir.join(&mp3), TRACK_KBPS)?, mp3)));
    }
    if total == 0 {
        return Err(tr!("Aucun audio enregistré.", "No audio recorded.", "No se grabó ningún audio.", "Kein Audio aufgenommen."));
    }
    let mut mix = Mp3Out::new(&dir.join("mix.mp3"), mix_kbps)?;

    const BLOCK: usize = SAMPLE_RATE as usize; // 1 s
    let mut done: u64 = 0;
    let mut mix_buf = vec![0f32; BLOCK];
    let mut track_buf = Vec::with_capacity(BLOCK);
    while done < total {
        let n = BLOCK.min((total - done) as usize);
        mix_buf[..n].iter_mut().for_each(|s| *s = 0.0);
        for (r, o) in readers.iter_mut().zip(outs.iter_mut()) {
            let (Some(r), Some((o, _))) = (r.as_mut(), o.as_mut()) else { continue };
            track_buf.clear();
            for s in r.samples::<i16>().take(n) {
                track_buf.push(s.map_err(|e| e.to_string())? as f32 / 32768.0);
            }
            if !track_buf.is_empty() {
                o.write(&track_buf)?;
            }
            for (m, s) in mix_buf.iter_mut().zip(&track_buf) {
                *m += *s;
            }
        }
        mix_buf[..n].iter_mut().for_each(|s| *s = soft_clip(*s));
        mix.write(&mix_buf[..n])?;
        done += n as u64;
        progress(done as f32 / total as f32);
    }
    mix.finish()?;
    drop(readers);
    for (t, o) in meta.tracks.iter_mut().zip(outs) {
        if let Some((o, name)) = o {
            o.finish()?;
            t.mp3 = Some(name);
        }
    }
    if !keep_wav {
        for t in &meta.tracks {
            let _ = std::fs::remove_file(dir.join(&t.wav));
        }
    }
    meta.mix = Some("mix.mp3".into());
    meta.duration_s = total as f64 / SAMPLE_RATE as f64;
    meta.status = Status::Ready;
    meta.error = None;
    meta.save(dir)?;
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_wav_header_after_crash() {
        let dir = std::env::temp_dir().join(format!("cs-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&p, spec).unwrap();
        for i in 0..1000 {
            w.write_sample(i as i16).unwrap();
        }
        w.flush().unwrap();
        std::mem::forget(w); // simule un crash : pas de finalize
        // Données écrites après le dernier flush + octet orphelin.
        let mut f = OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(&[0u8; 501]).unwrap();
        drop(f);
        // En-tête corrompu (taille data à 0).
        let mut f = OpenOptions::new().write(true).open(&p).unwrap();
        f.seek(SeekFrom::Start(40)).unwrap();
        f.write_all(&0u32.to_le_bytes()).unwrap();
        drop(f);

        repair_wav(&p).unwrap();
        let r = hound::WavReader::open(&p).unwrap();
        assert_eq!(r.duration(), 1000 + 250);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn soft_clip_is_bounded() {
        for x in [-10.0f32, -1.0, -0.5, 0.0, 0.5, 0.9, 1.5, 10.0] {
            let y = soft_clip(x);
            assert!(y.abs() <= 1.0);
            if x.abs() <= 0.8 {
                assert_eq!(x, y);
            }
        }
    }
}
